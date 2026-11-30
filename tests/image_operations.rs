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
    Ok(())
}

#[test]
fn fit_modes_follow_reference_size_and_canvas_rules() -> Result<()> {
    let input = source();
    for fit in [Fit::Contain, Fit::Max, Fit::Fill, Fit::Crop, Fit::Stretch] {
        let output = RasterProcessor.convert(
            &input,
            "image/png",
            &Conversion::new("fit")
                .fit(fit, 160, 120)
                .format(OutputFormat::Png),
        )?;
        let image = image::load_from_memory(&output)?.to_rgba8();
        assert_eq!(
            image.dimensions(),
            if fit == Fit::Contain {
                (160, 80)
            } else {
                (160, 120)
            }
        );
        if matches!(fit, Fit::Fill | Fit::Max) {
            assert_eq!(image.get_pixel(0, 0)[3], 0);
        }
        if fit == Fit::Fill {
            assert_eq!(*image.get_pixel(40, 40), Rgba([200, 0, 10, 255]));
        }
        let smaller = RasterProcessor.convert(
            &input,
            "image/png",
            &Conversion::new("smaller")
                .fit(fit, 40, 40)
                .format(OutputFormat::Png),
        )?;
        let smaller = image::load_from_memory(&smaller)?.to_rgba8();
        assert_eq!(
            smaller.dimensions(),
            if fit == Fit::Contain {
                (40, 20)
            } else {
                (40, 40)
            }
        );
        if matches!(fit, Fit::Crop | Fit::Stretch) {
            assert!(smaller.get_pixel(10, 15)[0] > 150);
            assert!(smaller.get_pixel(30, 15)[2] > 100);
        }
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
