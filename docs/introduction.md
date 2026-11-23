---
title: Introduction
weight: 1
---

This package can associate all sorts of files with application models. It provides a fluent API to work with.

Here are some quick code examples:

```rust
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn add(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    library.add_media(owner, "image.jpg")?.to_media_collection("images", None)?;
    Ok(())
}
```

It can also handle your uploads. Pass the upload from your HTTP layer to `add_media_from_upload`.

Want to store large files on another filesystem? Pass a disk name to `to_media_collection`:

```rust
# use spatie_medialibrary::{MediaLibrary, ModelRef, Result};
# fn add(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
library.add_media(owner, "small.pdf")?.to_media_collection("downloads", Some("local"))?;
library.add_media(owner, "big.pdf")?.to_media_collection("downloads", Some("s3"))?;
# Ok(()) }
```

The package uses registered filesystem adapters, so you can plug in local or cloud storage.

It can also generate thumbnails for images, videos and PDFs. Once you've [set up your model](basic-usage/preparing-your-model.md), retrieve a thumbnail with `library.get_url(&media, "thumb")`.

## Are you a visual learner?

We've recorded a [video course](https://spatie.be/courses/discovering-laravel-media-library) on using Media Library. The videos use PHP; the concepts apply here too.

## We have badges!

The package is MIT licensed. See [requirements](requirements.md) for supported Rust versions and [compatibility](../COMPATIBILITY.md) for integration and safety differences.
