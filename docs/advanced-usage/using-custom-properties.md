---
title: Using custom properties
weight: 2
---

When adding a file to the media library you can pass a JSON object with custom properties:

```rust
use serde_json::json;
let media_item = library.add_media(&your_model, &path_to_file)?
    .with_custom_properties(json!({"primaryColor": "red"}))
    .to_media_collection("default", None).await?;
```

There are some methods to work with custom properties:

```rust
use serde_json::json;
assert!(media_item.has_custom_property("primaryColor"));
assert_eq!(media_item.get_custom_property("primaryColor"), Some(&json!("red")));

assert!(!media_item.has_custom_property("does not exist"));
assert_eq!(media_item.get_custom_property("does not exist"), None);

media_item.set_custom_property("name", json!("value"))?;
media_item.forget_custom_property("name");
```

It is also possible to filter a collection by a custom property using a callback to allow for more control:

```rust
let filtered_collection = library.get_media_filtered(&your_model, "images", |media| {
    media.get_custom_property("primaryColor") == Some(&json!("red"))
}).await?;

let filtered_collection = library.get_media_filtered(&your_model, "images", |media| {
    media.has_custom_property("primaryColor")
}).await?;
```

If you are setting or removing custom properties outside the process of adding media then you will need to persist/save these changes:

```rust
let mut media_item = library.find(id).await?;
media_item.set_custom_property("name", json!("value"))?;
media_item.forget_custom_property("name");
library.save(&mut media_item).await?;
```

You can also specify a default value when retrieving a custom property.

```rust
let is_public = media_item.get_custom_property("isPublic").cloned().unwrap_or(json!(false));
```

If you're dealing with nested custom properties, you can use dot notation.

```rust
let media_item = library.add_media(&your_model, &path_to_file)?
    .with_custom_properties(json!({"group": {"primaryColor": "red"}}))
    .to_media_collection("default", None).await?;

assert!(media_item.has_custom_property("group.primaryColor"));
assert_eq!(media_item.get_custom_property("group.primaryColor"), Some(&json!("red")));
assert!(!media_item.has_custom_property("nested.does-not-exist"));
assert_eq!(media_item.get_custom_property("nested.does-not-exist"), None);
```

<a id="zip-file-folders"></a>

## ZIP File Folders

The ZIP export stores all media files in the root folder of the ZIP file.

If you want to save media in subfolders, you can do this with the help of the special custom property `zip_filename_prefix`. Each media can be assigned to a subfolder.

```rust
let mut media_item = library.find(id).await?;
media_item.set_custom_property("zip_filename_prefix", json!("folder/subfolder/"))?;
library.save(&mut media_item).await?;
```
