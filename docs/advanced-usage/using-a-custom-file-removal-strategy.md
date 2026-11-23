---
title: Using a custom file removal strategy
weight: 5
---

The default `ExactFileRemover` deletes the original, conversions and responsive images recorded for a media item. It leaves other files in the directory alone.

### Extending file remover functionality

Implement `FileRemover` to remove extra files, such as an application sidecar:

```rust
use spatie_medialibrary::{ExactFileRemover, FileRemover, Media, Result, Storage};

struct SidecarRemover;

impl FileRemover for SidecarRemover {
    fn remove(&self, media: &Media, storage: &mut Storage<'_>) -> Result<()> {
        storage.delete(&media.disk, &format!("{}.metadata", media.original_path))?;
        ExactFileRemover.remove(media, storage)
    }
}
```

Register it with `library.file_remover(SidecarRemover)`.

### Here to help

Use `ExactFileRemover` for shared directories as well as the default per-media directories. You don't need a separate remover to avoid deleting neighboring files. See [cleanup guarantees](../../COMPATIBILITY.md#memory-concurrency-and-failure-guarantees) when implementing retries.
