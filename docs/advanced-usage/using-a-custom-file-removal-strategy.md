---
title: Using a custom file removal strategy
weight: 5
---

The default `ExactFileRemover` deletes persisted original/conversion/responsive keys through real native disks. It never recursively deletes a shared directory. File removal runs in the native queue worker after database deletion.

```rust
use futures_util::future::BoxFuture;
use spatie_medialibrary::{ExactFileRemover, FileRemover, Media, Result};

struct SidecarRemover;
impl FileRemover for SidecarRemover {
    fn remove<'a>(&'a self, media: &'a Media) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            laravel::storage::disk(&media.disk)?.delete(&format!("{}.metadata", media.original_path)).await?;
            ExactFileRemover.remove(media).await
        })
    }
}
library.file_remover(SidecarRemover);
```

Register the same strategy in worker processes. Removal must be retry-safe: partial deletion can be attempted again after a disk error.
