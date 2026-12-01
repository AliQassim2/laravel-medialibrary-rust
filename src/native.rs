use crate::{
    Border, Conversion, Error, Fit, ImageProcessor, Manipulation, OutputFormat, Result, Unit,
};
use std::{path::PathBuf, process::Command, time::Duration};

/// Full ImageMagick manipulation engine. Requires a trusted ImageMagick 7 executable.
/// Animated GIF/WebP and multi-page TIFF preserve frames, delays and loop metadata.
pub struct NativeProcessor {
    pub binary: PathBuf,
    pub timeout: Duration,
}
impl Default for NativeProcessor {
    fn default() -> Self {
        Self {
            binary: "magick".into(),
            timeout: Duration::from_secs(60),
        }
    }
}
impl ImageProcessor for NativeProcessor {
    fn supports(&self, mime: &str) -> bool {
        matches!(
            mime,
            "image/jpeg"
                | "image/png"
                | "image/gif"
                | "image/webp"
                | "image/avif"
                | "image/bmp"
                | "image/tiff"
        )
    }
    fn convert(&self, input: &[u8], mime: &str, conversion: &Conversion) -> Result<Vec<u8>> {
        conversion.validate()?;
        if !self.supports(mime) {
            return Err(Error::Invalid("unsupported native raster format".into()));
        }
        let directory = tempfile::tempdir()?;
        let source = directory.path().join("source");
        let output = directory
            .path()
            .join(format!("output.{}", conversion.format.extension()));
        std::fs::write(&source, input)?;
        let coder = match mime {
            "image/jpeg" => "JPEG",
            "image/png" => "PNG",
            "image/gif" => "GIF",
            "image/webp" => "WEBP",
            "image/avif" => "AVIF",
            "image/bmp" => "BMP",
            "image/tiff" => "TIFF",
            _ => unreachable!(),
        };
        let animated = matches!(
            conversion.format,
            OutputFormat::Gif | OutputFormat::Webp | OutputFormat::Tiff
        );
        let mut command = Command::new(&self.binary);
        command
            .args([
                "-limit",
                "memory",
                "256MiB",
                "-limit",
                "map",
                "512MiB",
                "-limit",
                "disk",
                "1GiB",
                "-limit",
                "thread",
                "1",
                "-limit",
                "width",
                "32768",
                "-limit",
                "height",
                "32768",
                "-limit",
                "list-length",
                "256",
            ])
            .arg(format!(
                "{coder}:{}{}",
                source.display(),
                if animated { "" } else { "[0]" }
            ))
            .args(["-coalesce", "-auto-orient", "-background", "none"]);
        for (index, operation) in conversion.manipulations.iter().enumerate() {
            match operation {
                Manipulation::ConstrainedResize {
                    width,
                    height,
                    preserve_aspect_ratio,
                    do_not_upsize,
                } => {
                    crate::conversion::dimensions(*width, *height)?;
                    let geometry = if *preserve_aspect_ratio {
                        format!("{width}x{height}{}", if *do_not_upsize { ">" } else { "" })
                    } else if *do_not_upsize {
                        format!("%[fx:min(w,{width})]x%[fx:min(h,{height})]!")
                    } else {
                        format!("{width}x{height}!")
                    };
                    command.args(["-resize", &geometry]);
                }
                Manipulation::Resize { width, height, fit } => {
                    crate::conversion::dimensions(*width, *height)?;
                    if *fit == Fit::Crop {
                        self.crop(
                            &mut command,
                            *width,
                            *height,
                            &directory.path().join(format!("size-{index}")),
                        )?;
                    } else {
                        resize(&mut command, &width.to_string(), &height.to_string(), *fit);
                    }
                }
                Manipulation::Width(width) => {
                    crate::conversion::dimensions(*width, 1)?;
                    command.args(["-resize", &width.to_string()]);
                }
                Manipulation::Height(height) => {
                    crate::conversion::dimensions(1, *height)?;
                    command.args(["-resize", &format!("x{height}")]);
                }
                Manipulation::Crop {
                    x,
                    y,
                    width,
                    height,
                } => {
                    crate::conversion::dimensions(*width, *height)?;
                    command.args(["-crop", &format!("{width}x{height}+{x}+{y}"), "+repage"]);
                }
                Manipulation::AlignedCrop {
                    width,
                    height,
                    position,
                } => {
                    crate::conversion::dimensions(*width, *height)?;
                    command.args([
                        "-gravity",
                        position.gravity(),
                        "-crop",
                        &format!("{width}x{height}+0+0"),
                        "+repage",
                        "-gravity",
                        "NorthWest",
                    ]);
                }
                Manipulation::FocalCrop {
                    width,
                    height,
                    x,
                    y,
                } => {
                    crate::conversion::dimensions(*width, *height)?;
                    command.args(["-gravity","NorthWest","-crop",&format!("%[fx:min(w,{width})]x%[fx:min(h,{height})]+%[fx:max(0,min(w-{width},{x}-{width}/2))]+%[fx:max(0,min(h-{height},{y}-{height}/2))]"),"+repage"]);
                }
                Manipulation::Rotate90 => {
                    command.args(["-rotate", "90"]);
                }
                Manipulation::Rotate180 => {
                    command.args(["-rotate", "180"]);
                }
                Manipulation::Rotate270 => {
                    command.args(["-rotate", "270"]);
                }
                Manipulation::FlipHorizontal => {
                    command.arg("-flop");
                }
                Manipulation::FlipVertical => {
                    command.arg("-flip");
                }
                Manipulation::Grayscale => {
                    command.args(["-colorspace", "Gray", "-colorspace", "sRGB"]);
                }
                Manipulation::Brightness(value) => {
                    range(*value as f32, -100., 100.)?;
                    command.args(["-modulate", &(100 + value).to_string()]);
                }
                Manipulation::Contrast(value) => {
                    range(*value, -100., 100.)?;
                    command.args(["-brightness-contrast", &format!("1x{value}")]);
                }
                Manipulation::Blur(value) => {
                    range(*value, 0., 100.)?;
                    command.args(["-blur", &format!("{}x{}", 0.5 * value, 0.1 * value)]);
                }
                Manipulation::Gamma(value) => {
                    range(*value, 0.1, 9.99)?;
                    command.args(["-gamma", &value.to_string()]);
                }
                Manipulation::Colorize { red, green, blue } => {
                    for (channel, value) in [("R", red), ("G", green), ("B", blue)] {
                        range(*value, -100., 100.)?;
                        let gamma = if *value > 0. {
                            *value / 5.
                        } else {
                            (*value + 100.) / 100.
                        };
                        command.args([
                            "-channel",
                            channel,
                            "-gamma",
                            &gamma.to_string(),
                            "+channel",
                        ]);
                    }
                }
                Manipulation::Sepia => {
                    command.args([
                        "-colorspace",
                        "Gray",
                        "-colorspace",
                        "sRGB",
                        "-modulate",
                        "60",
                        "-brightness-contrast",
                        "1x20",
                        "-channel",
                        "R",
                        "-gamma",
                        "10",
                        "-channel",
                        "G",
                        "-gamma",
                        "7",
                        "-channel",
                        "B",
                        "-gamma",
                        "4",
                        "+channel",
                        "-modulate",
                        "90",
                        "-brightness-contrast",
                        "1x10",
                    ]);
                }
                Manipulation::SharpenAmount(value) => {
                    range(*value, 0., 100.)?;
                    command.args(["-unsharp", &format!("1x1+{}+0", value / 6.25)]);
                }
                Manipulation::Sharpen { sigma, threshold } => {
                    range(*sigma, 0., 100.)?;
                    command.args(["-unsharp", &format!("1x{sigma}+1+{threshold}")]);
                }
                Manipulation::Pixelate(size) => {
                    if *size == 0 {
                        return Err(Error::Invalid("pixel size must be positive".into()));
                    }
                    command.args([
                        "-set",
                        "option:media_w",
                        "%w",
                        "-set",
                        "option:media_h",
                        "%h",
                        "-scale",
                        &format!("%[fx:max(1,w/{size})]x%[fx:max(1,h/{size})]!"),
                        "-scale",
                        "%[media_w]x%[media_h]!",
                    ]);
                }
                Manipulation::Background(color) => {
                    command.args([
                        "-background",
                        &rgba(*color),
                        "-alpha",
                        "remove",
                        "-alpha",
                        "off",
                    ]);
                }
                Manipulation::Canvas {
                    width,
                    height,
                    position,
                    relative,
                    color,
                } => {
                    if width.unsigned_abs() > 32768 || height.unsigned_abs() > 32768 {
                        return Err(Error::Invalid("canvas dimensions exceed limits".into()));
                    }
                    let axis = |value: i32, original: &str| {
                        if *relative {
                            format!(
                                "%[fx:({original}{value:+})<=0?2*{original}{value:+}:{original}{value:+}]"
                            )
                        } else if value <= 0 {
                            format!("%[fx:{original}{value:+}]")
                        } else {
                            value.to_string()
                        }
                    };
                    let geometry = format!("{}x{}", axis(*width, "w"), axis(*height, "h"));
                    command.args([
                        "-background",
                        &rgba(*color),
                        "-gravity",
                        position.gravity(),
                        "-extent",
                        &geometry,
                        "-gravity",
                        "NorthWest",
                    ]);
                }
                Manipulation::Border { width, kind, color } => {
                    crate::conversion::dimensions(*width, 1)?;
                    match kind {
                        Border::Expand => {
                            command.args([
                                "-bordercolor",
                                &rgba(*color),
                                "-border",
                                &format!("{width}x{width}"),
                            ]);
                        }
                        Border::Overlay => {
                            command.args([
                                "-shave",
                                &format!("{width}x{width}"),
                                "-bordercolor",
                                &rgba(*color),
                                "-border",
                                &format!("{width}x{width}"),
                            ]);
                        }
                        Border::Shrink => {
                            command.args([
                                "-set",
                                "option:media_w",
                                "%w",
                                "-set",
                                "option:media_h",
                                "%h",
                                "-resize",
                                &format!("%[fx:w-2*{width}]x%[fx:h-2*{width}]"),
                                "-background",
                                &rgba(*color),
                                "-gravity",
                                "Center",
                                "-extent",
                                "%[media_w]x%[media_h]",
                                "-gravity",
                                "NorthWest",
                            ]);
                        }
                    }
                }
                Manipulation::Watermark { bytes, x, y } => {
                    let path = directory.path().join(format!("overlay-{index}"));
                    std::fs::write(&path, bytes)?;
                    command.arg("null:").arg("(").arg(path).arg(")").args([
                        "-gravity",
                        "NorthWest",
                        "-geometry",
                        &format!("{x:+}{y:+}"),
                        "-compose",
                        "over",
                        "-layers",
                        "composite",
                    ]);
                }
                Manipulation::Insert(overlay) => {
                    if overlay.alpha > 100 {
                        return Err(Error::Invalid("watermark alpha exceeds 100".into()));
                    }
                    for (value, unit) in [
                        (Some(overlay.x), overlay.padding_unit),
                        (Some(overlay.y), overlay.padding_unit),
                        (overlay.width, overlay.width_unit),
                        (overlay.height, overlay.height_unit),
                    ] {
                        if value.is_some_and(|value| unit == Unit::Percent && value > 100) {
                            return Err(Error::Invalid("watermark percentage exceeds 100".into()));
                        }
                    }
                    let path = directory.path().join(format!("overlay-{index}"));
                    std::fs::write(&path, &overlay.bytes)?;
                    command.args([
                        "-set",
                        "option:media_w",
                        "%w",
                        "-set",
                        "option:media_h",
                        "%h",
                    ]);
                    command.arg("null:").arg("(").arg(path);
                    let width = measure(overlay.width, overlay.width_unit, "w");
                    let height = measure(overlay.height, overlay.height_unit, "h");
                    if !width.is_empty() || !height.is_empty() {
                        resize(&mut command, &width, &height, overlay.fit);
                    }
                    command
                        .args([
                            "-alpha",
                            "on",
                            "-channel",
                            "A",
                            "-evaluate",
                            "multiply",
                            &(f64::from(overlay.alpha) / 100.).to_string(),
                            "+channel",
                        ])
                        .arg(")");
                    let x = measure(Some(overlay.x), overlay.padding_unit, "w");
                    let y = measure(Some(overlay.y), overlay.padding_unit, "h");
                    command.args([
                        "-gravity",
                        overlay.position.gravity(),
                        "-geometry",
                        &format!("+{x}+{y}"),
                        "-compose",
                        "over",
                        "-layers",
                        "composite",
                        "-gravity",
                        "NorthWest",
                    ]);
                }
            }
        }
        command
            .args(["-quality", &conversion.quality.to_string()])
            .arg(&output);
        spatie_image_optimizer::run_command(
            &mut command,
            self.timeout,
            &spatie_image_optimizer::DummyLogger,
        )?;
        crate::conversion::read_encoded(output)
    }
}

impl NativeProcessor {
    fn crop(
        &self,
        command: &mut Command,
        width: u32,
        height: u32,
        size: &std::path::Path,
    ) -> Result<()> {
        // Measure the current coalesced canvas, including preceding manipulations.
        let mut probe = Command::new(command.get_program());
        probe
            .args(command.get_args())
            .args(["-format", "[%w,%h]\n"])
            .arg(format!("info:{}", size.display()));
        spatie_image_optimizer::run_command(
            &mut probe,
            self.timeout,
            &spatie_image_optimizer::DummyLogger,
        )?;
        let sizes = std::fs::read_to_string(size)?;
        let frame = sizes
            .lines()
            .next()
            .ok_or_else(|| Error::Invalid("missing image dimensions".into()))?;
        let [sw, sh]: [u32; 2] = serde_json::from_str(frame)?;
        for (rw, rh) in crate::conversion::crop::stages(sw, sh, width, height) {
            if crate::conversion::dimensions(rw, rh).is_err() {
                // The viewport stays bounded even when the virtual cover is enormous.
                command.args([
                    "-virtual-pixel",
                    "edge",
                    "-filter",
                    "Lanczos",
                    "-set",
                    "option:distort:viewport",
                    &format!(
                        "{width}x{height}+{}+{}",
                        rw / 2 - width / 2,
                        rh / 2 - height / 2
                    ),
                    "-distort",
                    "AffineProjection",
                    &format!("%[fx:{rw}/w],0,0,%[fx:{rh}/h],0,0"),
                    "+repage",
                    "+set",
                    "option:distort:viewport",
                    "+filter",
                    "-virtual-pixel",
                    "undefined",
                ]);
                return Ok(());
            }
            command.args(["-resize", &format!("{rw}x{rh}!")]);
        }
        command.args([
            "-gravity", "NorthWest", "-extent",
            &format!("{width}x{height}+%[fx:floor(w/2)-floor({width}/2)]+%[fx:floor(h/2)-floor({height}/2)]"),
        ]);
        Ok(())
    }
}

fn resize(command: &mut Command, width: &str, height: &str, fit: Fit) {
    if fit == Fit::Crop && !width.is_empty() && !height.is_empty() {
        command.args([
            "-set", "option:fit_cover_height", &format!("%[fx:w/h>({width})/({height})]"),
            "-set", "option:fit_up_width", &format!("%[fx:(w<({width})||h<({height}))?(({width})<({height})?max(1,round(({height})*w/h)):({width})):w]"),
            "-set", "option:fit_up_height", &format!("%[fx:(w<({width})||h<({height}))?(({width})<({height})?({height}):max(1,round(({width})/(w/h)))):h]"),
        ]);
        resize(command, "%[fit_up_width]", "%[fit_up_height]", Fit::Contain);
        command.args([
            "-set",
            "option:fit_crop_width",
            &format!("%[fx:%[fit_cover_height]?max(1,round(({height})*w/h)):({width})]"),
            "-set",
            "option:fit_crop_height",
            &format!("%[fx:%[fit_cover_height]?({height}):max(1,round(({width})/(w/h)))]"),
        ]);
        resize(
            command,
            "%[fit_crop_width]",
            "%[fit_crop_height]",
            Fit::Contain,
        );
    } else if matches!(fit, Fit::Crop | Fit::Stretch) || width.is_empty() || height.is_empty() {
        let suffix = if fit == Fit::Crop {
            "^"
        } else if fit == Fit::Stretch {
            "!"
        } else {
            ""
        };
        command.args(["-resize", &format!("{width}x{height}{suffix}")]);
    } else {
        let no_upsize = matches!(fit, Fit::Max | Fit::Fill);
        let cap = |value: String, original: &str| {
            if no_upsize {
                format!("min({original},{value})")
            } else {
                value
            }
        };
        // Evaluate against the current frame, after any preceding manipulations.
        command.args([
            "-set",
            "option:fit_dw",
            width,
            "-set",
            "option:fit_dh",
            height,
        ]);
        let w1 = cap("%[fit_dw]".into(), "w");
        let h1 = cap(format!("max(1,round(({w1})/(w/h)))"), "h");
        let h2 = cap("%[fit_dh]".into(), "%[fit_h1]");
        let w2 = cap(
            "max(1,round((%[fit_h2])/(%[fit_h1]/%[fit_w1])))".into(),
            "%[fit_w1]",
        );
        let h3 = cap("%[fit_dh]".into(), "h");
        let w3 = cap(format!("max(1,round(({h3})/(h/w)))"), "w");
        let w4 = cap("%[fit_dw]".into(), "%[fit_w3]");
        let h4 = cap(
            "max(1,round((%[fit_w4])/(%[fit_w3]/%[fit_h3])))".into(),
            "%[fit_h3]",
        );
        for (key, value) in [
            ("fit_w1", w1),
            ("fit_h1", h1),
            ("fit_h2", h2),
            ("fit_w2", w2),
            ("fit_h3", h3),
            ("fit_w3", w3),
            ("fit_w4", w4),
            ("fit_h4", h4),
        ] {
            command.args(["-set", &format!("option:{key}"), &format!("%[fx:{value}]")]);
        }
        let fits = "(%[fit_w2]<=%[fit_dw]&&%[fit_h2]<=%[fit_dh])";
        command.args([
            "-resize",
            &format!("%[fx:{fits}?%[fit_w2]:%[fit_w4]]x%[fx:{fits}?%[fit_h2]:%[fit_h4]]!"),
        ]);
    }
    if matches!(fit, Fit::Crop | Fit::Fill | Fit::FillMax)
        && !width.is_empty()
        && !height.is_empty()
    {
        command.args([
            "-gravity",
            "NorthWest",
            "-extent",
            &format!("{width}x{height}+%[fx:floor(w/2)-floor(({width})/2)]+%[fx:floor(h/2)-floor(({height})/2)]"),
            "-gravity",
            "NorthWest",
        ]);
    }
}
fn measure(value: Option<u32>, unit: Unit, axis: &str) -> String {
    value
        .map(|value| {
            if unit == Unit::Percent {
                format!("%[fx:{value}*%[media_{axis}]/100]")
            } else {
                value.to_string()
            }
        })
        .unwrap_or_default()
}
fn rgba(color: [u8; 4]) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        color[0], color[1], color[2], color[3]
    )
}
fn range(value: f32, min: f32, max: f32) -> Result<()> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(Error::Invalid(format!(
            "image parameter must be between {min} and {max}"
        )))
    }
}
