use image::{AnimationDecoder, Delay, Frame, GenericImageView, ImageFormat, Rgba, RgbaImage};
use spatie_medialibrary::*;
use std::io::Cursor;

fn source() -> Vec<u8> {
    let image = RgbaImage::from_fn(80, 40, |x, y| {
        if x < 30 {
            Rgba([200, y as u8, 10, 255])
        } else {
            Rgba([10, 80, 150, 255])
        }
    });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}
fn render(conversion: Conversion) -> Result<RgbaImage> {
    Ok(image::load_from_memory(&NativeProcessor::default().convert(
        &source(),
        "image/png",
        &conversion.format(OutputFormat::Png),
    )?)?
    .to_rgba8())
}

#[test]
#[ignore = "requires ImageMagick 7"]
fn full_manipulations_keep_geometry_alignment_and_channel_semantics() -> Result<()> {
    let gamma = render(Conversion::new("gamma").gamma(2.))?;
    assert!(gamma.get_pixel(50, 10)[0] > 10 && gamma.get_pixel(50, 10)[2] > 150);
    let bright = render(Conversion::new("bright").brightness(-100))?;
    assert_eq!(*bright.get_pixel(50, 10), Rgba([0, 0, 0, 255]));
    let colored = render(Conversion::new("color").colorize(50., 0., -50.))?;
    assert!(colored.get_pixel(50, 10)[0] > 10 && colored.get_pixel(50, 10)[2] < 150);
    let crop = render(Conversion::new("crop").crop(10, 15, Position::TopRight))?;
    assert_eq!(crop.dimensions(), (10, 15));
    assert_eq!(*crop.get_pixel(0, 0), Rgba([10, 80, 150, 255]));
    let focal = render(Conversion::new("focal").focal_crop(12, 9, 3, 4))?;
    assert_eq!(focal.dimensions(), (12, 9));
    assert_eq!(*focal.get_pixel(0, 0), Rgba([200, 0, 10, 255]));
    let canvas = render(Conversion::new("canvas").resize_canvas(
        100,
        60,
        Position::BottomRight,
        false,
        [5, 15, 25, 255],
    ))?;
    assert_eq!(canvas.dimensions(), (100, 60));
    assert_eq!(*canvas.get_pixel(0, 0), Rgba([5, 15, 25, 255]));
    assert_eq!(*canvas.get_pixel(20, 20), Rgba([200, 0, 10, 255]));
    let smaller = render(Conversion::new("shrink-canvas").resize_canvas(
        -10,
        0,
        Position::TopLeft,
        true,
        [0, 0, 0, 0],
    ))?;
    assert_eq!(smaller.dimensions(), (70, 40));
    assert_eq!(*smaller.get_pixel(0, 0), Rgba([200, 0, 10, 255]));
    for (kind, expected) in [
        (Border::Expand, (86, 46)),
        (Border::Overlay, (80, 40)),
        (Border::Shrink, (80, 40)),
    ] {
        let image = render(Conversion::new("border").border(3, kind, [23, 90, 7, 255]))?;
        assert_eq!(image.dimensions(), expected);
        assert_eq!(*image.get_pixel(0, 0), Rgba([23, 90, 7, 255]));
    }
    for conversion in [
        Conversion::new("sepia").sepia(),
        Conversion::new("blur").blur(4.),
        Conversion::new("contrast").contrast(30.),
        Conversion::new("sharpen").sharpen(20.),
        Conversion::new("pixelate").pixelate(5),
    ] {
        let original = image::load_from_memory(&source())?.to_rgba8();
        let image = render(conversion)?;
        assert_eq!(image.dimensions(), (80, 40));
        assert_ne!(image, original);
    }
    assert_eq!(
        render(Conversion::new("background").background([255, 255, 255, 255]))?.dimensions(),
        (80, 40)
    );
    let mut overlay = Overlay::new(source());
    overlay.width = Some(25);
    overlay.width_unit = Unit::Percent;
    overlay.x = 10;
    overlay.y = 10;
    overlay.padding_unit = Unit::Percent;
    overlay.alpha = 50;
    let watermarked = render(Conversion::new("watermark").watermark(overlay))?;
    assert_eq!(watermarked.dimensions(), (80, 40));
    // Bottom-right placement: the left side stays untouched; red watermark pixels
    // blend into the blue area only inside the padded 20x10 rectangle.
    assert_eq!(*watermarked.get_pixel(0, 0), Rgba([200, 0, 10, 255]));
    assert!(watermarked.get_pixel(53, 27)[0] > 50);
    assert_eq!(*watermarked.get_pixel(79, 39), Rgba([10, 80, 150, 255]));
    let mut cropped_overlay = Overlay::new(source());
    cropped_overlay.width = Some(20);
    cropped_overlay.height = Some(20);
    cropped_overlay.position = Position::TopLeft;
    cropped_overlay.fit = Fit::Crop;
    let cropped_overlay = render(Conversion::new("cropped-overlay").watermark(cropped_overlay))?;
    assert_eq!(*cropped_overlay.get_pixel(15, 19), Rgba([10, 80, 150, 255]));
    Ok(())
}

#[test]
#[ignore = "requires ImageMagick 7"]
fn animation_keeps_distinct_frames_delays_and_loop_count() -> Result<()> {
    let mut input = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut input);
        encoder.set_repeat(image::codecs::gif::Repeat::Finite(3))?;
        encoder.encode_frame(Frame::from_parts(
            RgbaImage::from_pixel(20, 10, Rgba([240, 0, 0, 255])),
            0,
            0,
            Delay::from_numer_denom_ms(70, 1),
        ))?;
        encoder.encode_frame(Frame::from_parts(
            RgbaImage::from_pixel(20, 10, Rgba([0, 0, 230, 255])),
            0,
            0,
            Delay::from_numer_denom_ms(130, 1),
        ))?;
    }
    let output = RasterProcessor.convert(
        &input,
        "image/gif",
        &Conversion::new("animated")
            .width(8)
            .format(OutputFormat::Gif),
    )?;
    let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(&output))?;
    let frames = decoder.into_frames().collect_frames()?;
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].buffer().dimensions(), (8, 4));
    assert!(frames[0].buffer().get_pixel(0, 0)[0] > 200);
    assert!(frames[1].buffer().get_pixel(0, 0)[2] > 200);
    assert_eq!(frames[0].delay().numer_denom_ms(), (70, 1));
    assert_eq!(frames[1].delay().numer_denom_ms(), (130, 1));
    let webp = RasterProcessor.convert(
        &input,
        "image/gif",
        &Conversion::new("animated-webp")
            .width(8)
            .format(OutputFormat::Webp),
    )?;
    let frames = image::codecs::webp::WebPDecoder::new(Cursor::new(&webp))?
        .into_frames()
        .collect_frames()?;
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].buffer().dimensions(), (8, 4));
    assert!(frames[0].buffer().get_pixel(0, 0)[0] > 200);
    assert!(frames[1].buffer().get_pixel(0, 0)[2] > 200);
    assert_eq!(frames[0].delay().numer_denom_ms(), (70, 1));
    assert_eq!(frames[1].delay().numer_denom_ms(), (130, 1));
    let marker = b"NETSCAPE2.0";
    let offset = output
        .windows(marker.len())
        .position(|part| part == marker)
        .unwrap()
        + marker.len();
    assert_eq!(&output[offset..offset + 5], &[3, 1, 3, 0, 0]);
    let still = NativeProcessor::default().convert(
        &input,
        "image/gif",
        &Conversion::new("still").width(6).format(OutputFormat::Png),
    )?;
    assert_eq!(image::load_from_memory(&still)?.dimensions(), (6, 3));
    let cropped = NativeProcessor::default().convert(
        &input,
        "image/gif",
        &Conversion::new("cropped-frames")
            .fit(Fit::Stretch, 1, 2400)
            .fit(Fit::Crop, 300, 300)
            .width(70)
            .format(OutputFormat::Gif),
    )?;
    let frames = image::codecs::gif::GifDecoder::new(Cursor::new(cropped))?
        .into_frames()
        .collect_frames()?;
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].buffer().dimensions(), (70, 70));
    assert_eq!(frames[1].buffer().dimensions(), (70, 70));
    assert!(frames[0].buffer().get_pixel(0, 0)[0] > 200);
    assert!(frames[1].buffer().get_pixel(0, 0)[2] > 200);
    assert_eq!(frames[0].delay().numer_denom_ms(), (70, 1));
    assert_eq!(frames[1].delay().numer_denom_ms(), (130, 1));
    Ok(())
}

#[test]
fn fit_modes_follow_reference_size_and_canvas_rules() -> Result<()> {
    check_fit_modes(&RasterProcessor)
}

#[test]
fn bounded_crops_preserve_lanczos_samples_and_odd_center_offsets() -> Result<()> {
    for (sw, sh, width, height, rw, rh) in [(32768, 1, 2, 3, 98304, 3), (1, 32768, 2, 2, 2, 65536)]
    {
        let source = RgbaImage::from_fn(sw, sh, |x, y| {
            let i = x + y;
            Rgba([
                (i * 37 % 251) as u8,
                (i * 13 % 241) as u8,
                190,
                (i * 23 % 256) as u8,
            ])
        });
        let mut bytes = Cursor::new(Vec::new());
        source.write_to(&mut bytes, ImageFormat::Png)?;
        let actual = RasterProcessor.convert(
            bytes.get_ref(),
            "image/png",
            &Conversion::new("bounded")
                .fit(Fit::Crop, width, height)
                .format(OutputFormat::Png),
        )?;
        let actual = image::load_from_memory(&actual)?.to_rgba8();
        // These virtual canvases exceed the axis limit but have few enough pixels to
        // evaluate the original full-resize algorithm independently as a reference.
        let expected = image::DynamicImage::ImageRgba8(source)
            .resize_exact(rw, rh, image::imageops::FilterType::Lanczos3)
            .crop_imm(rw / 2 - width / 2, rh / 2 - height / 2, width, height)
            .to_rgba8();
        assert_eq!(actual.dimensions(), expected.dimensions());
        assert!(
            actual
                .as_raw()
                .iter()
                .zip(expected.as_raw())
                .all(|(a, b)| a.abs_diff(*b) <= 1),
            "{sw}x{sh}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires ImageMagick 7"]
fn native_fit_modes_follow_reference_size_and_canvas_rules() -> Result<()> {
    check_fit_modes(&NativeProcessor::default())
}

fn check_fit_modes(processor: &dyn ImageProcessor) -> Result<()> {
    let input = source();
    for (width, height) in [(2400, 1), (1, 2400), (2400, 600)] {
        let input = RgbaImage::from_fn(width, height, |x, y| {
            let position = if width > height { x } else { y };
            if position < 1200 {
                Rgba([220, 30, 10, 255])
            } else {
                Rgba([10, 60, 230, 255])
            }
        });
        let mut bytes = Cursor::new(Vec::new());
        input.write_to(&mut bytes, ImageFormat::Png)?;
        let output = processor.convert(
            bytes.get_ref(),
            "image/png",
            &Conversion::new("thin-preview")
                .fit(Fit::Crop, 300, 300)
                .format(OutputFormat::Png),
        )?;
        let output = image::load_from_memory(&output)?.to_rgba8();
        assert_eq!(output.dimensions(), (300, 300), "{width}x{height}");
        assert!(output.get_pixel(0, 0)[0] > 150, "left/top crop half");
        assert!(
            output.get_pixel(299, 299)[2] > 150,
            "right/bottom crop half"
        );
        assert!(output.pixels().all(|pixel| pixel[3] == 255));
    }
    let odd_crop = processor.convert(
        &input,
        "image/png",
        &Conversion::new("odd")
            .fit(Fit::Crop, 31, 40)
            .format(OutputFormat::Png),
    )?;
    let odd_crop = image::load_from_memory(&odd_crop)?.to_rgba8();
    assert_eq!(*odd_crop.get_pixel(4, 0), Rgba([200, 0, 10, 255]));
    assert_eq!(*odd_crop.get_pixel(5, 0), Rgba([10, 80, 150, 255]));
    for fit in [
        Fit::Contain,
        Fit::Max,
        Fit::Fill,
        Fit::FillMax,
        Fit::Crop,
        Fit::Stretch,
    ] {
        let output = processor.convert(
            &input,
            "image/png",
            &Conversion::new("fit")
                .fit(fit, 160, 120)
                .format(OutputFormat::Png),
        )?;
        let image = image::load_from_memory(&output)?.to_rgba8();
        assert_eq!(
            image.dimensions(),
            match fit {
                Fit::Contain => (160, 80),
                Fit::Max => (80, 40),
                _ => (160, 120),
            }
        );
        if matches!(fit, Fit::Fill | Fit::FillMax) {
            assert_eq!(image.get_pixel(0, 0)[3], 0);
        }
        if fit == Fit::Fill {
            assert_eq!(*image.get_pixel(40, 40), Rgba([200, 0, 10, 255]));
        }
        let smaller = processor.convert(
            &input,
            "image/png",
            &Conversion::new("smaller")
                .fit(fit, 40, 40)
                .format(OutputFormat::Png),
        )?;
        let smaller = image::load_from_memory(&smaller)?.to_rgba8();
        assert_eq!(
            smaller.dimensions(),
            if matches!(fit, Fit::Contain | Fit::Max) {
                (40, 20)
            } else {
                (40, 40)
            }
        );
        if fit == Fit::Stretch {
            assert!(smaller.get_pixel(10, 15)[0] > 150);
            assert!(smaller.get_pixel(30, 15)[2] > 100);
        }
        if fit == Fit::Crop {
            assert!(smaller.get_pixel(5, 15)[0] > 150);
            assert!(smaller.get_pixel(15, 15)[2] > 100);
        }
    }
    // Ported from spatie/image tests/Manipulations/FitTest.php, using its 340x280 input.
    for (fit, width, height, expected) in [
        (Fit::Contain, 100, 60, (73, 60)),
        (Fit::Contain, 60, 100, (60, 50)),
        (Fit::Contain, 200, 200, (200, 165)),
        (Fit::Max, 100, 100, (100, 82)),
        (Fit::Max, 250, 200, (243, 200)),
        (Fit::Max, 500, 500, (340, 280)),
        (Fit::Fill, 500, 500, (500, 500)),
        (Fit::Fill, 250, 300, (250, 300)),
        (Fit::Fill, 100, 100, (100, 100)),
        (Fit::FillMax, 800, 400, (800, 400)),
        (Fit::Crop, 500, 500, (500, 500)),
        (Fit::Crop, 250, 300, (250, 300)),
        (Fit::Crop, 100, 100, (100, 100)),
        (Fit::Stretch, 100, 500, (100, 500)),
    ] {
        let bytes = processor.convert(
            include_bytes!("fixtures/fit.jpg"),
            "image/jpeg",
            &Conversion::new("fit")
                .fit(fit, width, height)
                .format(OutputFormat::Png),
        )?;
        assert_eq!(
            image::load_from_memory(&bytes)?.dimensions(),
            expected,
            "{fit:?} {width}x{height}"
        );
    }
    Ok(())
}

#[test]
fn raster_pipeline_applies_manipulations_in_definition_order() -> Result<()> {
    let bytes = RasterProcessor.convert(
        &source(),
        "image/png",
        &Conversion::new("ordered")
            .manual_crop(40, 20, 20, 10)
            .manipulation(Manipulation::Rotate90)
            .width(10)
            .format(OutputFormat::Png),
    )?;
    let image = image::load_from_memory(&bytes)?.to_rgba8();
    assert_eq!(image.dimensions(), (10, 20));
    assert!(image.get_pixel(5, 1)[0] > 150);
    assert_eq!(*image.get_pixel(5, 15), Rgba([10, 80, 150, 255]));
    Ok(())
}

#[test]
fn raster_encoding_flattens_jpeg_transparency_and_validates_quality() -> Result<()> {
    let image = RgbaImage::from_pixel(24, 16, Rgba([200, 10, 20, 0]));
    let mut input = Cursor::new(Vec::new());
    image.write_to(&mut input, ImageFormat::Png)?;
    for quality in [1, 100] {
        let bytes = RasterProcessor.convert(
            input.get_ref(),
            "image/png",
            &Conversion::new("jpeg").quality(quality),
        )?;
        assert_eq!(image::guess_format(&bytes)?, ImageFormat::Jpeg);
        let image = image::load_from_memory(&bytes)?.to_rgb8();
        assert_eq!(image.dimensions(), (24, 16));
        assert!(
            image
                .get_pixel(12, 8)
                .0
                .iter()
                .all(|channel| *channel > 245)
        );
    }
    for quality in [0, 101] {
        assert!(
            RasterProcessor
                .convert(
                    input.get_ref(),
                    "image/png",
                    &Conversion::new("invalid").quality(quality),
                )
                .is_err()
        );
    }
    Ok(())
}
