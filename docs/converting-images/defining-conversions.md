---
title: Defining conversions
weight: 1
---

Return `Conversion` definitions from a real [model's HasMedia implementation](../basic-usage/preparing-your-model.md), or register them directly:

```rust
library.register_conversion(&your_model.kind,
    Conversion::new("preview").width(48).non_queued().non_optimized());
let media = library.add_media(&your_model, &path_to_file)?
    .to_media_collection("photos", None).await?;
let url = library.get_url(&media, "preview").await?;
assert!(media.has_generated_conversion("preview"));
```

Conversions default to JPEG and queued execution. Use `format`, `keep_original_image_format`, `quality`, `fit`, `crop`, filters and typed manipulations to change output. [Native tools](../requirements.md) are needed for advanced operations and non-raster generators.

```rust
let thumb = Conversion::new("thumb")
    .perform_on_collections(["photos"])
    .width(160)
    .format(OutputFormat::Webp)
    .quality(80);
```

## Image engine

The default raster processor uses published `spatie-image = 1.0.0` for still-image resizing and encoding. Manipulations run in definition order. Existing pixel-based crops, rotations, flips, sharpening and absolute-coordinate watermarks operate on its compatible `DynamicImage` type. The decoder still enforces the package's image limits and applies EXIF orientation before manipulations.

- `Contain` preserves aspect ratio and allows upscaling within the requested bounds.
- `Max` preserves aspect ratio without upscaling or adding a canvas.
- `Fill` centers the contained image on an exact-size transparent canvas without upscaling.
- `FillMax` centers the contained image on an exact-size transparent canvas, allowing upscaling.
- `Crop` scales to cover the rectangle, then crops the center; it never stretches the subject.
- Extreme-aspect-ratio crops sample only the visible viewport when a full cover resize would exceed image limits. Input and output limits still apply; temporary previews also accept one-pixel-wide or one-pixel-high images.
- `Stretch` resizes to the exact dimensions without preserving aspect ratio.
- Contained dimensions use sequential, rounded axis calculations. Both the raster and native processors use this rule, including narrow images and rounding boundaries.
- Follow a fit with `background([r, g, b, a])` to choose a canvas color. This uses the native processor. `crop` and `manual_crop` cut pixels without a cover resize.
- Regenerate existing `Crop` and `Max` conversions to apply their corrected geometry. Use `Stretch` for the former `Crop` behavior, or `FillMax` for the former `Max` behavior. Exhaustive `Fit` matches must include `FillMax`.

Quality must be 1 through 100. In-process JPEG output now flattens transparency onto white, including tiny placeholders. In-process PNG quality controls lossless compression effort; WebP encoding is lossless. AVIF encoding is enabled, but AVIF decoding still needs the native processor.

Advanced filters, canvas/border/positioned overlay operations, pixel-based focal crops, and GIF/WebP/TIFF/AVIF inputs continue through ImageMagick. This preserves the existing effect semantics and animation frames, delays and loop counts rather than using the image crate's single-frame loaders. Native generators rasterize PDF/SVG/video sources before conversion. Optimization remains a separate storage-stage operation through `spatie-image-optimizer`; in-memory encoding does not run it twice.

## Scheduling

New definitions inherit `queue_conversions_by_default` (initially `true`). Use `queued()` to explicitly request the queue regardless of that default. Jobs use the real framework and run through `queue:work --queue=media`. They carry the resolved definition. Dispatch happens after commit and is discarded on rollback, but has the [native crash window](../storage-and-delivery.md#transactions-and-retries).

`non_queued()` runs after the surrounding transaction commits. `queue_conversions_by_default = false` makes definitions without an explicit scheduling choice run immediately; it does not override `queued()`. Reload the media after an outer transaction or worker finishes. Queue connection and name come from [native configuration](../installation-setup.md); [custom job types](../advanced-usage/maintenance.md#custom-jobs) may select their own queue.

`deferred()` definitions are rejected by this integration. There is no after-response scheduler substitute. Choose native queued work for background processing.

Model-aware definitions receive `Some(&Media)` and can inspect custom properties. Register current owner snapshots in ingestion and maintenance processes. A collection may also contain conversions and select its own derivative disk.
