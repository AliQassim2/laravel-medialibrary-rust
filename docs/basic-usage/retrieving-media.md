---
title: Retrieving media
weight: 3
---

To retrieve files, use `get_media`:

```rust
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn retrieve(library: &MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    let media_items = library.get_media(owner, "default")?;
    let all_media = library.get_media(owner, "*")?;
    Ok(())
}
```

The method returns a `Vec<Media>`. Pass `"*"` to retrieve files from all collections.

Retrieve the URL or disk path for a file with `get_url` and `get_path`:

```rust
# use spatie_medialibrary::{MediaLibrary, Media, Result};
# fn retrieve(library: &MediaLibrary<'_>, media: &Media) -> Result<()> {
let url = library.get_url(media, "")?;
let (disk, key) = library.get_path(media, "")?;
let temporary_url = library.get_temporary_url(media, "", 1_900_000_000)?;
# Ok(()) }
```

`get_path` returns a disk name and a key relative to its root. Temporary URLs require a disk that supports signing; the expiry is a Unix timestamp in seconds.

To add a cache-busting version to URLs, set `library.config.version_urls = true`.

Use `get_first_media`, `get_first_media_url` or `get_last_media` when you only need one item:

```rust
# use spatie_medialibrary::{MediaLibrary, ModelRef, Result};
# fn retrieve(library: &MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
let first = library.get_first_media(owner, "images")?;
let first_url = library.get_first_media_url(owner, "images", "")?;
let last = library.get_last_media(owner, "images")?;
# Ok(()) }
```

Each `Media` has a name. Change it and save the record:

```rust
# use spatie_medialibrary::{MediaLibrary, Media, Result};
# fn rename(library: &mut MediaLibrary<'_>, media: &mut Media) -> Result<()> {
media.name = "New name".into();
library.save(media)?;
# Ok(()) }
```

Use `using_name` to set it while adding a file. To rename the file on disk, call `rename_media(media.id, "new-name.jpg")`. Use `using_file_name` to choose a filename during upload.

The `size` field contains bytes; `human_readable_size()` formats them for display. The `mime_type` field contains the detected MIME type.

Remove a file with `delete_media(media.id)`. Its original, conversions and responsive images will be removed too. Deleting an owner through the registered `MediaObserver` removes its media; soft deletes preserve it. Use `Deletion::preserve_related` when hard-deleting an owner whose media should remain.

To clear a collection, call `clear_media_collection(owner, "images")`. To keep selected files, pass their IDs to `clear_media_collection_except(owner, "images", &[id])`.

## Are you a visual learner?

Watch the videos on [adding files](https://www.youtube.com/watch?v=ffcB3Anq634), [retrieving media](https://www.youtube.com/watch?v=9bP5FCFLfSo) and [removing media](https://www.youtube.com/watch?v=0liOx4T8RmY).
