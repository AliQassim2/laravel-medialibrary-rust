---
title: Defining media collections
weight: 2
---

A media collection can be more than [just a name to group files](simple-media-collections.md). By defining a media collection in your model you can add certain behaviour to collections.

To get started with media collections add a method called `media_collections` to [your prepared model](../basic-usage/preparing-your-model.md). Return a `Vec<Collection>` from that method, or register collections directly on the library:

```rust
use spatie_medialibrary::Collection;

let collection = Collection::new("images").use_disk("public");
library.register_collection("your_models", collection);
```

## Are you a visual learner?

Watch the [video course](https://spatie.be/courses/discovering-laravel-media-library) for examples of media collections.

## Getting registered media collections

To retrieve all registered media collections on your model you can use the `registered_collections` method.

```rust
let media_collections = library.registered_collections(&your_model);
```

This returns a vector of references to `Collection` objects.

## Defining a fallback URL or path

If your media collection does not contain any items, calling `get_first_media_url` or `get_first_media_path` will return `None`. You can change this by setting a fallback URL and/or path using `use_fallback_url` and `use_fallback_path`.

```rust
use spatie_medialibrary::Collection;

let avatars = Collection::new("avatars")
    .use_fallback_url("", "/images/anonymous-user.jpg")
    .use_fallback_path("", "images/anonymous-user.jpg")
    .use_fallback_url("thumb", "/images/anonymous-thumb.jpg");
```

When you use a fallback URL/path, [conversions](../converting-images/defining-conversions.md) will use the default fallback URL/path if the media does not exist. Pass a conversion name as the first argument to use fallbacks per conversion. Use `""` for the original.

## Only allow certain files in a collection

You can pass a callback to `accepts_file` that will check if a file is allowed into the collection. In this example we only accept `jpeg` files.

```rust
use spatie_medialibrary::Collection;

let jpegs = Collection::new("only-jpegs-please")
    .accepts_file(|file| file.mime_type == "image/jpeg");
```

Adding a file that doesn't pass the callback returns `Error::Rejected`.

## Only allow certain mimetypes in a collection

You can define an array of accepted MIME types using `accepts_mime_types` that will check if a file with a certain MIME type is allowed into the collection. In this example we only accept `image/jpeg` files.

```rust
use spatie_medialibrary::Collection;

let jpegs = Collection::new("only-jpegs-please")
    .accepts_mime_types(["image/jpeg"]);
```

## Using a specific disk

You can ensure that files added to a collection are automatically added to a certain disk.

```rust
library.register_collection("your_models", Collection::new("big-files").use_disk("s3"));
library.add_media(&your_model, &path_to_file)?.to_media_collection("big-files", None)?;
```

When adding a file to `big-files` it will be stored on the `s3` disk. You can still specify the disk name manually when adding media.

## Single file collections

If you want a collection to hold only one file you can use `single_file` on the collection. A good use case for this would be an avatar collection on a `User` model. In most cases you'd want to have a user to only have one `avatar`.

```rust
library.register_collection("your_models", Collection::new("avatar").single_file());
```

The first time you add a file to the collection it will be stored as usual. When adding another file to a single file collection the first one will be deleted.

```rust
library.register_collection("your_models", Collection::new("avatar").single_file());
library.add_media(&your_model, &path_to_image)?.to_media_collection("avatar", None)?;
assert_eq!(library.get_media(&your_model, "avatar")?.len(), 1);
library.add_media(&your_model, &path_to_another_image)?.to_media_collection("avatar", None)?;
assert_eq!(library.get_media(&your_model, "avatar")?.len(), 1);
```

## Limited file collections

Whenever you want to limit the amount of files inside a collection you can use the `only_keep_latest(n)` method. Whenever you add a file to a collection and exceed the given limit, Media Library will delete the oldest file(s) and keep the collection size at `n`.

```rust
use spatie_medialibrary::Collection;
use std::num::NonZeroUsize;

let recent = Collection::new("recent")
    .only_keep_latest(NonZeroUsize::new(3).unwrap());
```

For the first 3 files, nothing strange happens. The files get added to the collection and the collection now holds all 3 files. Whenever you decide to add a 4th file, Media Library deletes the first file and keeps the latest 3.

## Registering media conversions

It's recommended that you first read the section on [converting images](../converting-images/defining-conversions.md) before reading the following paragraphs.

Normally image conversions are registered inside the `media_conversions` method on your model. However, image conversions can also be registered inside media collections.

```rust
use spatie_medialibrary::{Collection, Conversion};

let images = Collection::new("images")
    .conversion(Conversion::new("thumb").width(100).height(100));
```

When adding an image to `images` a thumbnail that fits inside 100×100 will be created after its conversion runs. Take a look at the [defining conversions section](../converting-images/defining-conversions.md) to learn all the functions you can tack on to `Conversion::new`.

## Generating responsive images

If you want to also generate responsive images for any media added to a collection you defined, you can simply use `with_responsive_images` while defining it.

```rust
let images = Collection::new("images").with_responsive_images();
```
