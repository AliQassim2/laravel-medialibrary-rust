---
title: Retrieving media
weight: 3
---

Get ordered media from one collection, or use `*` for every collection:

```rust
let images = library.get_media(&your_model, "images").await?;
let all = library.get_media(&your_model, "*").await?;
let first = library.get_first_media(&your_model, "images").await?;
let last = library.get_last_media(&your_model, "images").await?;
```

```rust
let url = library.get_url(&media, "").await?;
let (disk, key) = library.get_path(&media, "")?;
let thumb_url = library.get_available_url(&media, &["thumb", "preview"]).await?;
```

`get_path` returns a native disk name and relative key. `get_temporary_url(...).await` needs a disk with signing support; the final argument is a Unix expiry timestamp. Unsupported capabilities return an error.

```rust
media.name = "New name".into();
library.save(&mut media).await?;
let renamed = library.rename_media(media.id, "new-name.png").await?;
assert_eq!(renamed.file_name, "new-name.png");
```

`save` rejects stale revisions and direct storage/owner changes. Use `move_media` for another owner/collection/disk. Rename changes the original filename; existing derivatives retain their persisted keys until regeneration.

```rust
library.delete_media(media.id).await?;
assert!(library.find(media.id).await.is_err());
```

Deletion queues exact-key file cleanup; run the native `queue:work --queue=media` worker. Owner deletion needs the explicit native hook described in [preparing your model](preparing-your-model.md). Framework 0.1.0 does not provide soft deletes.

```rust
let first = library.get_first_media(&your_model, "images").await?.unwrap();
library.clear_media_collection_except(&your_model, "images", &[first.id]).await?;
library.clear_media_collection(&your_model, "images").await?;
```
