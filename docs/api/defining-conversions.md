---
title: Defining conversions
weight: 2
---

A media conversion can be added to your model in the `HasMedia::media_conversions` method. It should start with a call to `Conversion::new`. From there on you can use any of the methods available in the API. They are all chainable.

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

The loading attribute is a standardised attribute that controls lazy loading behaviour of the browser. Pass its value when rendering: `library.img(&media, "thumb", &[("loading", "lazy")])?`. Use `eager` for eager loading, or omit the attribute to leave the choice to the browser.

You can learn more on native lazy loading [in this post on css-tricks](https://css-tricks.com/native-lazy-loading/).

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
