---
title: Working with multiple filesystems
weight: 1
---

By default, files are stored on the disk named in `library.config.disk`. Register disks in `Storage`, then pass a disk name to `to_media_collection`:

```rust
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn add(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    library.add_media(owner, "image.jpg")?
        .to_media_collection("images", Some("s3"))?;
    Ok(())
}
```

The supplied cloud adapter supports S3-compatible storage, Azure Blob and Google Cloud Storage. Configure its credentials through the provider's credential chain.

## Storing conversions on a separate disk

Use `storing_conversions_on_disk` to separate originals and generated images:

```rust
# use spatie_medialibrary::{MediaLibrary, ModelRef, Result};
# fn add(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
library.add_media(owner, "image.jpg")?
    .storing_conversions_on_disk("s3")
    .to_media_collection("images", Some("local"))?;
# Ok(()) }
```

### Configuring a default conversions disk

Set `library.config.conversions_disk = Some("public".into())` to store all conversions on that disk. Explicit adder or collection settings take precedence. With `None`, conversions stay on the original's disk.

## Are you a visual learner?

Watch [Working with multiple filesystems](https://www.youtube.com/watch?v=kUXKhjKvmsY).
