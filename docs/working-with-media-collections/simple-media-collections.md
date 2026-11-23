---
title: Simple media collections
weight: 1
---

If you have different types of files that you want to associate, you can put them in their own collection.

```rust
let your_model = your_models.find(1)?.unwrap().reference()?;
library.add_media(&your_model, &path_to_image)?.to_media_collection("images", None)?;
library.add_media(&your_model, &path_to_another_image)?.to_media_collection("images", None)?;
library.add_media(&your_model, &path_to_pdf_file)?.to_media_collection("downloads", None)?;
library.add_media(&your_model, &path_to_an_excel_file)?.to_media_collection("downloads", None)?;
```

All media in a specific collection can be retrieved like this:

```rust
let images = library.get_media(&your_model, "images")?;
let downloads = library.get_media(&your_model, "downloads")?;
```

A collection can have any name you want. Pass `"default"` for the default collection. You don't have to register a collection before adding files.

You can clear out a specific collection by passing the name to `clear_media_collection`:

```rust
library.clear_media_collection(&your_model, "images")?;
```

Also, there is a `clear_media_collection_except` method which can be useful if you want to remove only a few or some selected media in a collection. It accepts the owner, collection name and the IDs of media which should not be removed:

```rust
let first = library.get_first_media(&your_model, "images")?.unwrap();
library.clear_media_collection_except(&your_model, "images", &[first.id])?;
```

## Are you a visual learner?

Watch [Working with collections](https://www.youtube.com/watch?v=H23EGsik7xE).
