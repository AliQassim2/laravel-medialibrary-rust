---
title: Associating files
weight: 2
---

You can associate a file with a model like this:

```rust
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn attach(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    library.add_media(owner, "image.jpg")?
        .to_media_collection("default", None)?;
    Ok(())
}
```

The file will be associated with the model and moved to the configured disk.

If you want to copy the original file rather than move it, call `preserving_original`:

```rust
# use spatie_medialibrary::{MediaLibrary, ModelRef, Result};
# fn attach(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
library.add_media(owner, "image.jpg")?
    .preserving_original()
    .to_media_collection("default", None)?;
# Ok(()) }
```

You can also add a remote file:

```rust
# use spatie_medialibrary::{MediaLibrary, ModelRef, Result};
# fn attach(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
library.add_media_from_url(owner, "https://example.com/mountain.jpg")?
    .to_media_collection("default", None)?;
# Ok(()) }
```

If the file already exists on a registered disk, use `add_media_from_disk`:

```rust
# use spatie_medialibrary::{MediaLibrary, ModelRef, Result};
# fn attach(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
library.add_media_from_disk(owner, "s3", "images/mountain.jpg")?
    .to_media_collection("default", None)?;
# Ok(()) }
```

When accepting uploads, [validate which files a collection accepts](../working-with-media-collections/defining-media-collections.md). For multipart uploads, extract an `Upload` with `http::upload`, then pass it to `add_media_from_upload`.

## Are you a visual learner?

Watch [Associating files](https://www.youtube.com/watch?v=ffcB3Anq634) in the video course.
