---
title: Using image generators
weight: 1
---

Image generators create a thumbnail representation of a PDF, SVG or video. Register the generators you need, then define conversions as you would for an image:

```rust
use spatie_medialibrary::{GeneratingProcessor, GeneratorKind, NativeImageGenerator};

let processor = GeneratingProcessor::new()
    .with_generator(NativeImageGenerator::new(GeneratorKind::Pdf))
    .with_generator(NativeImageGenerator::new(GeneratorKind::Svg))
    .with_generator(NativeImageGenerator::new(GeneratorKind::Video));
```

Pass the processor to `library.image_processor(processor)`.

## PDF

Install Poppler's `pdftoppm` program. The PDF generator uses the first page by default. Select another page with `pdf_page`:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb").width(368).height(232).pdf_page(2);
```

## SVG

Install ImageMagick 7. `NativeImageGenerator::new(GeneratorKind::Svg)` uses its `magick` program to render SVGs.

## Video

Install [FFmpeg](https://ffmpeg.org/download.html). Use `extract_video_frame_at_second` to choose the thumbnail's position:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .width(368).height(232)
    .extract_video_frame_at_second(20.)
    .perform_on_collections(["videos"]);
```

Once generated, use `get_url(&media, "thumb")` as a video's poster URL and `get_url(&media, "")` as its source URL.
