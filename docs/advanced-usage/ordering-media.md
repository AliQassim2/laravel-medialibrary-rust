---
title: Ordering media
weight: 6
---

By default, files are returned from oldest to newest using `order_column`. Each new file receives the next order value in its owner's collection.

Reorder media by passing IDs in the desired order:

```rust
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn reorder(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    library.set_new_order(owner, &[11, 2, 26], 1)?;
    Ok(())
}
```

The first ID gets the starting order, the next gets that order plus one, and so on. Media not listed keep their current order.

You can also set `media.order_column = 10` and call `library.save(&mut media)`, or use `set_order(10)` while adding a file.
