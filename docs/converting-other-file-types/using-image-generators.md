---
title: Using image generators
weight: 1
---

The media library has built-in support to convert images. To generate conversions of other media types, most notably PDFs and videos, the media library uses image generators to create a derived image file of the media.

Conversions of specific file types are defined in the exact same way as images. Register the generators you need:

```rust
use spatie_medialibrary::{GeneratingProcessor, GeneratorKind, NativeImageGenerator};

let processor = GeneratingProcessor::new()
    .with_generator(NativeImageGenerator::new(GeneratorKind::Pdf))
    .with_generator(NativeImageGenerator::new(GeneratorKind::Svg))
    .with_generator(NativeImageGenerator::new(GeneratorKind::Video));
```

Pass the processor to `library.image_processor(processor)`.

## PDF

The PDF generator requires Poppler's `pdftoppm` program.

The PDF image generator allows you to choose at which page of the PDF the thumbnail should be created using `pdf_page` on the conversion. If `pdf_page` is not set on the conversion, the default value will be the first page of the PDF.

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb").width(368).height(232).pdf_page(2);
```

## SVG

Install ImageMagick 7. `NativeImageGenerator::new(GeneratorKind::Svg)` uses its `magick` program to render SVGs.

## Video

You'll need to follow `FFmpeg` installation instructions on their [official website](https://ffmpeg.org/download.html).

The video image generator allows you to choose at which time of the video the derived file should be created using `extract_video_frame_at_second` on the conversion.

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .width(368).height(232)
    .extract_video_frame_at_second(20.)
    .perform_on_collections(["videos"]);
```

Once the conversion is created you can easily use the thumbnail in an HTML `video` tag for example. Use `get_url(&media, "thumb")` as its poster URL and `get_url(&media, "")` as its source URL.
