---
title: Associating files
weight: 2
---

You can associate a file with a model like this:

```rust
let your_model = your_models.find(1)?.unwrap().reference()?;
library.add_media(&your_model, &path_to_file)?
    .to_media_collection("default", None)?;
```

The file will now be associated with the `YourModel` instance and will be moved to the disk you've configured.

If you want to copy the original file rather than move it, call `preserving_original`:

```rust
library.add_media(&your_model, &path_to_file)?
    .preserving_original()
    .to_media_collection("default", None)?;
```

You can also add a remote file to the media library:

```rust
let url = "https://medialibrary.spatie.be/assets/images/mountain.jpg";
library.add_media_from_url(&your_model, url)?
    .to_media_collection("default", None)?;
```

If a file already exists on a storage disk, you can also add it to the media library:

```rust
library.add_media_from_disk(&your_model, "s3", "images/mountain.jpg")?
    .to_media_collection("default", None)?;
```

The media library does not restrict what kinds of files may be uploaded or associated with models. If you are accepting file uploads from users, you should take steps to validate those uploads, to ensure you don't introduce security vulnerabilities into your project. You can [validate which files a collection accepts](../working-with-media-collections/defining-media-collections.md). For multipart uploads, extract an `Upload` with `http::upload`, then pass it to `add_media_from_upload`.

## Are you a visual learner?

Watch [Associating files](https://www.youtube.com/watch?v=ffcB3Anq634) in the video course.
