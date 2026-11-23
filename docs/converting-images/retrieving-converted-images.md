---
title: Retrieving converted images
weight: 2
---

You can retrieve the URL or path to a converted image by specifying the conversion name in the `get_url`, `get_temporary_url` and `get_path` functions:

```rust
let media_items = library.get_media(&your_model, "images")?;
let url = library.get_url(&media_items[0], "thumb")?;
let (disk, key) = library.get_path(&media_items[0], "thumb")?;
let temporary_url = library.get_temporary_url(&media_items[0], "thumb", 1_900_000_000)?;
```

Because retrieving a URL for the first media item in a collection is such a common scenario, the `get_first_media_url` convenience method is provided. The arguments are the owner, the name of the collection and the name of a conversion. There's also a `get_first_media_path` variant that returns a disk name and relative key.

```rust
let url_to_first_list_image = library.get_first_media_url(&your_model, "images", "thumb")?;
let path_to_first_list_image = library.get_first_media_path(&your_model, "images", "thumb")?;
```

If a conversion is queued, a file may not exist yet on the generated URL. You can check if the conversion has been created using the `has_generated_conversion` method on a media item.

```rust
let media_items = library.get_media(&your_model, "images")?;
let generated = media_items[0].has_generated_conversion("thumb");
```

If a conversion does not exist, you might want to fall back to another conversion or even the original file. This can be achieved using the `get_available_url` method. It accepts an array of conversion names. It will return the URL of the first conversion that has been generated and is available. If none of the provided conversions have been generated yet, then it will use the URL of the original file.

```rust
let media_items = library.get_media(&your_model, "images")?;
let url = library.get_available_url(&media_items[0], &["small", "medium", "large"])?;
```

Temporary URLs require a disk that supports signing. `get_path` returns a disk name and relative key rather than an absolute local path. Reload the media after a worker has finished to see its new conversion status.
