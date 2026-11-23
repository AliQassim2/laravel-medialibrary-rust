---
title: Defining conversions
weight: 1
---

When adding files, the media library can create derived versions such as thumbnails and banners. Conversions are saved as JPEGs by default. Use `format` or `keep_original_image_format` to change this.

For PDFs, SVGs and videos, first [register an image generator](../converting-other-file-types/using-image-generators.md).

## Are you a visual learner?

Watch [Working with conversions](https://www.youtube.com/watch?v=1i-HTyyEmvM).

## A single conversion

Return conversions from `HasMedia::media_conversions`, or register one directly on the library:

```rust
use spatie_medialibrary::{Conversion, MediaLibrary};

fn conversions(library: &mut MediaLibrary<'_>) {
    library.register_conversion("Article", Conversion::new("thumb")
        .width(368)
        .height(232)
        .sharpen(10.));
}
```

Add an image as usual. Once the conversion has run, use `get_url(&media, "thumb")` or `get_path(&media, "thumb")` to retrieve it.

## Using multiple conversions

You can register as many conversions as you want:

```rust
use spatie_medialibrary::{Border, Conversion, Position};

let thumb = Conversion::new("thumb").width(368).height(232).sharpen(10.);
let old_picture = Conversion::new("old-picture")
    .sepia().border(10, Border::Overlay, [0, 0, 0, 255]);
let cropped = Conversion::new("thumb-cropped").crop(400, 400, Position::Center);
```

Use each conversion's name when retrieving its URL.

## Performing conversions on specific collections

By default, a conversion runs on every collection. Limit it with `perform_on_collections`:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .perform_on_collections(["images", "downloads"])
    .width(368).height(232);
```

## Using a specific disk

Choose where a collection stores its originals and conversions:

```rust
use spatie_medialibrary::Collection;

let files = Collection::new("big-files")
    .use_disk("s3")
    .store_conversions_on_disk("public");
```

## Queuing conversions

Conversions are queued by default. To create an image directly, use `non_queued`:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb").width(368).height(232).non_queued();
```

Run the [media worker](../advanced-usage/maintenance.md#run-the-durable-worker) to process queued conversions. Jobs become available after the database transaction commits.

Set `library.config.queue_conversions_by_default = false` to run queued definitions inline instead. This setting also applies to definitions built with `queued()`.

## Deferred conversions

Use `deferred` when a conversion should run after the HTTP response:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb").width(368).height(232).deferred();
```

Call `library.run_deferred()` after sending the response, or let the media worker process the deferred jobs. Prefer queued work for slow conversions.

## Using model properties in a conversion

Register a model instance to use its fields when defining conversions:

```rust
use spatie_medialibrary::{Conversion, HasMedia, Media, ModelRef};

struct Article { id: i64, width: u32, height: u32 }

impl HasMedia for Article {
    fn media_owner(&self) -> ModelRef { ModelRef::new("Article", self.id) }

    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        vec![Conversion::new("thumb").width(self.width).height(self.height)]
    }
}
```

Pass the current instance to `library.register_model(article)` in processes that add or regenerate media. Queued jobs carry the conversion definition and don't need to load the model again.
