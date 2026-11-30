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

## Scheduling

`queued()` is the default. Jobs use the real framework and run through `queue:work --queue=media`. They carry the resolved definition. Dispatch happens after commit and is discarded on rollback, but has the [native crash window](../storage-and-delivery.md#transactions-and-retries).

`non_queued()` runs after the surrounding transaction commits. `queue_conversions_by_default = false` also maps queued definitions to immediate execution. Reload the media after an outer transaction or worker finishes.

`deferred()` definitions are rejected by this integration. There is no after-response scheduler substitute. Choose native queued work for background processing.

Model-aware definitions receive `Some(&Media)` and can inspect custom properties. Register current owner snapshots in ingestion and maintenance processes. A collection may also contain conversions and select its own derivative disk.
