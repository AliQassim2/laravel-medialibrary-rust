---
title: Simple media collections
weight: 1
---

If you have different types of files, put them in their own collection:

```rust
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn add_files(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    library.add_media(owner, "photo.jpg")?.to_media_collection("images", None)?;
    library.add_media(owner, "report.pdf")?.to_media_collection("downloads", None)?;
    let images = library.get_media(owner, "images")?;
    let downloads = library.get_media(owner, "downloads")?;
    Ok(())
}
```

A collection can have any name you want. Use `"default"` for files that don't need a separate collection. You don't have to register a collection before adding files.

Clear a collection with `clear_media_collection(owner, "images")`. To remove everything except selected items, use `clear_media_collection_except(owner, "images", &[id])`.

## Are you a visual learner?

Watch [Working with collections](https://www.youtube.com/watch?v=H23EGsik7xE).
