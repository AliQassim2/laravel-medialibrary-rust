---
title: Introduction
weight: 1
---

This package can associate all sorts of files with application models. It provides a simple, fluent API to work with.

Here are some quick code examples:

```rust
let your_model = your_models.find(1)?.unwrap().reference()?;
library.add_media(&your_model, &path_to_file)?.to_media_collection("images", None)?;
```

`your_models` is your model repository. `reference()` identifies the model that owns the media. See [preparing your model](basic-usage/preparing-your-model.md) and [installation](installation-setup.md) for the model and library setup.

It can also directly handle your uploads:

```rust
library.add_media_from_upload(&your_model, upload)?.to_media_collection("images", None)?;
```

Pass the upload extracted by your HTTP layer. Want to store some large files on another filesystem? No problem:

```rust
library.add_media(&your_model, &small_file)?.to_media_collection("downloads", Some("local"))?;
library.add_media(&your_model, &big_file)?.to_media_collection("downloads", Some("s3"))?;
```

The storage of the files is handled by registered filesystem adapters, so you can plug in any compatible filesystem.

The package can also generate derived images such as thumbnails for images, videos and PDFs. Once you've [set up your model](basic-usage/preparing-your-model.md), they're easily accessible:

```rust
let media = library.get_first_media(&your_model, "images")?.unwrap();
let url = library.get_url(&media, "thumb")?;
```

## Are you a visual learner?

We've recorded [a video course](https://spatie.be/courses/discovering-laravel-media-library) on how to use this package. The videos use PHP; the concepts apply here too.

## We have badges!

The package is MIT licensed. See [requirements](requirements.md) for supported Rust versions and [compatibility](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md) for integration and safety differences.
