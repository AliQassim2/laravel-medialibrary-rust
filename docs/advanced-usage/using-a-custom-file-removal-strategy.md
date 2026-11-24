---
title: Using a custom file removal strategy
weight: 5
---

By default, files will be stored inside a directory that uses the `id` of its `Media` object as a name. The default `ExactFileRemover` works by locating the exact path of the image and conversions, and explicitly removing those files only, instead of purging a base directory.

### Extending file remover functionality

You may create your own custom file remover by implementing the `FileRemover` trait. For example, this also removes an application sidecar:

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

Use `ExactFileRemover` for shared directories as well as the default per-media directories. You don't need a separate remover to avoid deleting neighboring files. See [cleanup guarantees](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md#memory-concurrency-and-failure-guarantees) when implementing retries.
