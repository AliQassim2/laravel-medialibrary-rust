---
title: Retrieving converted images
weight: 2
---

Pass the conversion name when retrieving a URL or path:

```rust
use spatie_medialibrary::{MediaLibrary, Media, Result};

fn retrieve(library: &MediaLibrary<'_>, media: &Media) -> Result<()> {
    let url = library.get_url(media, "thumb")?;
    let (disk, key) = library.get_path(media, "thumb")?;
    let temporary_url = library.get_temporary_url(media, "thumb", 1_900_000_000)?;
    Ok(())
}
```

To retrieve the first image in a collection, use `get_first_media_url(owner, "images", "thumb")`. There is also a `get_first_media_path` method.

Queued conversions may not be available yet. Check `media.has_generated_conversion("thumb")`, then re-query the media after the worker has finished.

To fall back to another conversion or the original file, pass an ordered list to `get_available_url(&media, &["small", "medium", "large"])`. It returns the first generated conversion's URL, or the original URL if none has been generated.
