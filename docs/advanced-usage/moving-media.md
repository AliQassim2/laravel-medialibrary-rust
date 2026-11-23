---
title: Moving media
weight: 7
---

You can move media from one model to another with `move_media`:

```rust
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn move_file(library: &mut MediaLibrary<'_>, id: i64, another_model: &ModelRef) -> Result<()> {
    let moved = library.move_media(id, another_model, "new-collection", Some("s3"))?;
    Ok(())
}
```

The destination model's conversions will run. The name and custom properties are transferred too.

## Copying media

Use `copy_to(id, another_model, "new-collection", Some("s3"))` to copy the media instead. The original stays with its current model.
