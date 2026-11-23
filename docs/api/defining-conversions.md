---
title: Defining conversions
weight: 2
---

Return conversions from `HasMedia::media_conversions`, or register them with `library.register_conversion`. Start with `Conversion::new` and chain the methods you need.

See [defining conversions](../converting-images/defining-conversions.md) for examples. The headings below use the PHP names; Rust calls are shown beneath them.

## General methods

### addMediaConversion

`Conversion::new("thumb")` creates a conversion definition.

### performOnCollections

`conversion.perform_on_collections(["images", "downloads"])` limits it to those collections. Without this setting, it runs on every collection.

### queued

`conversion.queued()` schedules it for a worker. This is the default. The library-wide `queue_conversions_by_default = false` setting runs queued definitions inline instead.

### nonQueued

`conversion.non_queued()` runs it immediately. Use `conversion.deferred()` for work after the response.

### useLoadingAttributeValue

Pass the loading attribute when rendering: `library.img(media, "thumb", &[("loading", "lazy")])?`. Use `eager` for eager loading, or omit the attribute to leave the choice to the browser.

## Image manipulations

Chain image operations on the conversion:

```rust
use spatie_medialibrary::{Conversion, Fit, OutputFormat};

let thumb = Conversion::new("thumb")
    .fit(Fit::Crop, 368, 232)
    .greyscale()
    .format(OutputFormat::Webp)
    .quality(80);
```

Use typed `Manipulation` values for operations that need more options. Run `cargo doc --open` for the complete operation and argument list.
