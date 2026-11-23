---
title: Defining conversions
weight: 1
---

When adding files to the media library it can automatically create derived versions such as thumbnails and banners.

By default, the conversions will be saved as `jpg` files. This can be overwritten using the `format()` or `keep_original_image_format()` methods.

Please check [the image generator docs](../converting-other-file-types/using-image-generators.md) for additional installation requirements when working with PDF, SVG or video formats.

## Are you a visual learner?

Watch [Working with conversions](https://www.youtube.com/watch?v=1i-HTyyEmvM).

## A single conversion

You should add a method called `media_conversions` to your model. In that model you can define the media conversion. Here's an example:

```rust
use spatie_medialibrary::{Conversion, HasMedia, Media, ModelRef};

struct YourModel { id: i64 }

impl HasMedia for YourModel {
    fn media_owner(&self) -> ModelRef { ModelRef::new("your_models", self.id) }

    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        vec![Conversion::new("thumb").width(368).height(232).sharpen(10.)]
    }
}
```

Register the model with `library.register_model(your_model)` before adding files. You can also register a conversion directly with `library.register_conversion("your_models", conversion)`.

Let's add an image to the media library.

```rust
let your_model = your_models.find(1)?.unwrap().reference()?;
let media = library.add_media(&your_model, &path_to_file)?
    .to_media_collection("default", None)?;
```

Besides storing the original item, the media library also creates a derived image. Once the conversion has run, you can retrieve it like this:

```rust
let original_path = library.get_path(&media, "")?;
let thumb_path = library.get_path(&media, "thumb")?;
let original_url = library.get_url(&media, "")?;
let thumb_url = library.get_url(&media, "thumb")?;
```

## Using multiple conversions

You can register as many media conversions as you want:

```rust
use spatie_medialibrary::{Border, Conversion, Position};

let thumb = Conversion::new("thumb").width(368).height(232).sharpen(10.);
let old_picture = Conversion::new("old-picture")
    .sepia().border(10, Border::Overlay, [0, 0, 0, 255]);
let cropped = Conversion::new("thumb-cropped").crop(400, 400, Position::Center);
```

Use the conversions like this:

```rust
let thumb_url = library.get_url(&media, "thumb")?;
```

## Performing conversions on specific collections

By default a conversion will be performed on all files regardless of which [collection](../working-with-media-collections/simple-media-collections.md) is used. Conversions can also be performed on specific collections by adding a call to `perform_on_collections`.

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .perform_on_collections(["images", "downloads"])
    .width(368).height(232);
```

## Using a specific disk

You can ensure that conversions added to a collection are automatically added to a certain disk.

```rust
use spatie_medialibrary::Collection;

let files = Collection::new("big-files")
    .use_disk("s3")
    .store_conversions_on_disk("public");
```

## Queuing conversions

By default, a conversion will be added to the queue that you've [specified in the configuration](../installation-setup.md). If you want your image to be created directly (and not on a queue) use `non_queued` on a conversion.

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb").width(368).height(232).non_queued();
```

The default behaviour is that queued conversions will run **after all database transactions have been committed**. This prevents unexpected behaviour where the model does not yet exist in the database and the conversion is disregarded. Run the [media worker](../advanced-usage/maintenance.md#run-the-durable-worker) to process queued conversions.

Set `library.config.queue_conversions_by_default = false` to run queued definitions inline instead. This setting also applies to definitions built with `queued()`.

## Deferred conversions

Instead of processing a conversion synchronously or dispatching it to a queue, you can use `deferred()` to schedule the conversion to run after the HTTP response has been sent to the browser.

Deferred conversions are useful when you need a conversion to happen promptly after upload without blocking the upload request itself. A common case is generating an avatar thumbnail that should be available quickly, but doesn't need to delay the response.

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb").width(368).height(232).deferred();
```

Call `library.run_deferred()` after sending the response, or let the media worker process the deferred jobs. Prefer queued work for slow conversions.

## Using model properties in a conversion

If you want to use a property of your model as input for defining a conversion, register a model instance with the library:

```rust
use spatie_medialibrary::{Conversion, HasMedia, Media, ModelRef};

struct YourModel { id: i64, width: u32, height: u32 }

impl HasMedia for YourModel {
    fn media_owner(&self) -> ModelRef { ModelRef::new("your_models", self.id) }

    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        vec![Conversion::new("thumb").width(self.width).height(self.height)]
    }
}
```

Pass the current instance to `library.register_model(your_model)` in processes that add or regenerate media. Queued jobs carry the conversion definition and don't need to load the model again.
