---
title: Using custom properties
weight: 2
---

When adding a file, pass a JSON object with custom properties:

```rust
use serde_json::json;
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn add(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    library.add_media(owner, "image.jpg")?
        .with_custom_properties(json!({"primaryColor": "red"}))
        .to_media_collection("images", None)?;
    Ok(())
}
```

Use these methods to read and change them:

```rust
use serde_json::json;
use spatie_medialibrary::{Media, Result};

fn properties(media: &mut Media) -> Result<()> {
    media.set_custom_property("primaryColor", json!("red"))?;
    assert!(media.has_custom_property("primaryColor"));
    assert_eq!(media.get_custom_property("primaryColor"), Some(&json!("red")));
    media.forget_custom_property("primaryColor");
    Ok(())
}
```

To filter by a custom property, pass a callback to `get_media_filtered`:

```rust
# use serde_json::json;
# use spatie_medialibrary::{MediaLibrary, ModelRef, Result};
# fn filtered(library: &MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
let red_images = library.get_media_filtered(owner, "images", |media| {
    media.get_custom_property("primaryColor") == Some(&json!("red"))
})?;
# Ok(()) }
```

After changing properties on an existing record, call `library.save(&mut media)` to persist them. Use `Option::unwrap_or` to supply a default when a property is missing.

For nested properties, use dot notation: `media.get_custom_property("group.primaryColor")`.

## ZIP File Folders

ZIP downloads put files in the archive's root by default. Set `zip_filename_prefix` to put a file in a subfolder:

```rust
# use serde_json::json;
# use spatie_medialibrary::{Media, Result};
# fn folder(media: &mut Media) -> Result<()> {
media.set_custom_property("zip_filename_prefix", json!("folder/subfolder/"))?;
# Ok(()) }
```

Save the record before downloading the archive.
