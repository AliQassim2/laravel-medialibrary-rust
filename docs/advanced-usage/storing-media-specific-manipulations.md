---
title: Storing media specific manipulations
weight: 3
---

Sometimes one image needs a rotation that shouldn't apply to every image on a model. Use `with_manipulations` when adding that file:

```rust
use spatie_medialibrary::{Manipulation, MediaLibrary, ModelRef, Result};

fn rotate(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    library.add_media(owner, "image.jpg")?
        .with_manipulations("thumb", vec![Manipulation::Rotate90])
        .to_media_collection("images", None)?;
    Ok(())
}
```

The rotation runs before the manipulations defined on the `thumb` conversion.

You can also change manipulations on an existing media record:

```rust
use spatie_medialibrary::{Manipulation, MediaLibrary, Media, Result};

fn rotate(library: &mut MediaLibrary<'_>, media: &mut Media) -> Result<()> {
    media.manipulations.insert("thumb".into(), vec![Manipulation::Rotate90]);
    library.save(media)
}
```

Saving schedules the registered conversions again. Register the model's current conversion definitions in the process making the change.

Chain `with_manipulations` calls to change several conversions. Use `"*"` to apply a manipulation to every conversion of that media item. Wildcard manipulations run first, followed by named media manipulations and then the conversion's own manipulations.
