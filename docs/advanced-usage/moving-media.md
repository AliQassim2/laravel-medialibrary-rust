---
title: Moving media
weight: 7
---

You can move media from one model to another with the `move_media` method.

```rust
let media_item = library.get_first_media(&your_model, "images").await?.unwrap();
let moved_media_item = library.move_media(media_item.id, &another_model, "new-collection", Some("conversions")).await?;
```

Any conversions defined on `another_model` will be performed. The `name` and the `custom_properties` will be transferred as well.

## Copying media

You can also copy media from one model with the `copy_to` method.

```rust
let media_item = library.get_first_media(&your_model, "images").await?.unwrap();
let copied_media_item = library.copy_to(media_item.id, &another_model, "new-collection", Some("conversions")).await?;
```
