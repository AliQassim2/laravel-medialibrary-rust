---
title: Defining media collections
weight: 2
---

Define a media collection to choose its disk, accepted files and conversions. Register it for a model kind with `library.register_collection("Article", collection)`, or return it from `HasMedia::media_collections`.

```rust
use spatie_medialibrary::Collection;

let collection = Collection::new("images").use_disk("public");
```

## Are you a visual learner?

Watch the [video course](https://spatie.be/courses/discovering-laravel-media-library) for examples of media collections.

## Getting registered media collections

Call `library.registered_collections(owner)` to get the collection definitions for a model.

## Defining a fallback URL or path

Use a fallback when a collection has no media. Pass `""` for the original, or a conversion name:

```rust
use spatie_medialibrary::Collection;

let avatars = Collection::new("avatars")
    .use_fallback_url("", "/images/anonymous-user.jpg")
    .use_fallback_path("", "images/anonymous-user.jpg")
    .use_fallback_url("thumb", "/images/anonymous-thumb.jpg");
```

`get_first_media_url` and `get_first_media_path` use these fallbacks. A conversion without its own fallback uses the original's fallback.

## Only allow certain files in a collection

Pass a callback to `accepts_file`:

```rust
use spatie_medialibrary::Collection;

let jpegs = Collection::new("only-jpegs-please")
    .accepts_file(|file| file.mime_type == "image/jpeg");
```

Adding a file that doesn't pass the callback returns `Error::Rejected`.

## Only allow certain mimetypes in a collection

Use `accepts_mime_types` when you only need to check the MIME type:

```rust
use spatie_medialibrary::Collection;

let jpegs = Collection::new("only-jpegs-please")
    .accepts_mime_types(["image/jpeg"]);
```

## Using a specific disk

Call `Collection::new("big-files").use_disk("s3")` to store files on S3. An explicit disk passed to `to_media_collection` overrides the collection's disk.

## Single file collections

Use `Collection::new("avatar").single_file()` for a collection that should hold one file. Adding a second file removes the first.

## Limited file collections

Use `only_keep_latest` to limit the number of files:

```rust
use spatie_medialibrary::Collection;
use std::num::NonZeroUsize;

let recent = Collection::new("recent")
    .only_keep_latest(NonZeroUsize::new(3).unwrap());
```

The first three files are kept. Adding a fourth removes the oldest file and leaves the latest three.

## Registering media conversions

Conversions can be registered on a collection as well as on a model:

```rust
use spatie_medialibrary::{Collection, Conversion};

let images = Collection::new("images")
    .conversion(Conversion::new("thumb").width(100).height(100));
```

See [defining conversions](../converting-images/defining-conversions.md) for the available methods.

## Generating responsive images

Call `Collection::new("images").with_responsive_images()` to generate responsive images for every image added to the collection.
