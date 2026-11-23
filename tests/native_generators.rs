use image::GenericImageView;
use spatie_medialibrary::*;

#[test]
#[ignore = "requires pdftoppm, ffmpeg and ImageMagick"]
fn native_generators_rasterize_real_pdf_svg_video_and_avif_sources() -> Result<()> {
    let cases = [
        (
            GeneratorKind::Pdf,
            "application/pdf",
            include_bytes!("fixtures/test.pdf").as_slice(),
            (40, 57),
        ),
        (
            GeneratorKind::Svg,
            "image/svg+xml",
            include_bytes!("fixtures/test.svg").as_slice(),
            (40, 40),
        ),
        (
            GeneratorKind::Video,
            "video/mp4",
            include_bytes!("fixtures/test.mp4").as_slice(),
            (40, 23),
        ),
        (
            GeneratorKind::Avif,
            "image/avif",
            include_bytes!("fixtures/test.avif").as_slice(),
            (40, 30),
        ),
    ];
    for (kind, mime, input, expected) in &cases {
        let processor = GeneratingProcessor::new().with_generator(NativeImageGenerator::new(*kind));
        let output = processor.convert(
            input,
            mime,
            &Conversion::new("preview")
                .width(40)
                .format(OutputFormat::Png),
        )?;
        let image = image::load_from_memory(&output)?;
        assert_eq!(image.dimensions(), *expected, "{kind:?}");
    }
    Ok(())
}

#[test]
fn unknown_formats_are_not_claimed_and_invalid_native_options_fail_before_spawning() {
    let processor = GeneratingProcessor::new();
    assert!(!processor.supports("application/pdf"));
    assert!(processor.supports("image/png"));
    let generator = NativeImageGenerator::new(GeneratorKind::Pdf);
    assert!(
        generator
            .generate(
                b"not needed",
                "application/pdf",
                &Conversion::new("invalid").pdf_page(0)
            )
            .is_err()
    );
}
