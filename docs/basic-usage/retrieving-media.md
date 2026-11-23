---
title: Retrieving media
weight: 3
---

To retrieve files you can use the `get_media` method:

```rust
let media_items = library.get_media(&your_model, "default")?;
```

To retrieve files from all collections you can use the `get_media` method with `*`:

```rust
let media_items = library.get_media(&your_model, "*")?;
```

The method returns a vector of `Media` objects.

You can retrieve the URL and path to the file associated with the `Media` object using `get_url`, `get_temporary_url` and `get_path`:

```rust
let media_items = library.get_media(&your_model, "images")?;
let public_url = library.get_url(&media_items[0], "")?;
let (disk, key) = library.get_path(&media_items[0], "")?;
let temporary_url = library.get_temporary_url(&media_items[0], "", 1_900_000_000)?;
```

`get_path` returns a disk name and a key relative to its root. Temporary URLs require a disk that supports signing; the expiry is a Unix timestamp in seconds.

If you want to retrieve versioned media URLs, for example when needing cache busting, you can enable versioning by setting `library.config.version_urls` to `true`. The `get_url()` function will return the URL with a version string based on the `updated_at` column of the media model.

Since retrieving the first media and the URL for the first media for an object is such a common scenario, the `get_first_media` and `get_first_media_url` convenience methods are also provided:

```rust
let first = library.get_first_media(&your_model, "images")?;
let first_url = library.get_first_media_url(&your_model, "images", "")?;
```

You can also retrieve the last media by using a similar convenience method:

```rust
let last = library.get_last_media(&your_model, "images")?;
```

An instance of `Media` also has a name, by default its filename:

```rust
println!("{}", media.name);
media.name = "new name".into();
library.save(&mut media)?;
```

The name of a `Media` instance can be changed when it's added to the media library:

```rust
library.add_media(&your_model, &path_to_file)?
    .using_name("new name")
    .to_media_collection("default", None)?;
```

The name of the uploaded file can be changed via `rename_media`. This also renames the file on the filesystem.

```rust
library.rename_media(media.id, "newFileName.jpg")?;
```

The name of the uploaded file can also be changed when it gets added to the media library:

```rust
library.add_media(&your_model, &path_to_file)?
    .using_file_name("otherFileName.txt")
    .to_media_collection("default", None)?;
```

You can also retrieve the size of the file via `size` and `human_readable_size`:

```rust
let size_in_bytes = media.size;
let readable_size = media.human_readable_size();
```

An instance of `Media` also contains the MIME type of the file.

```rust
let mime_type = &media.mime_type;
```

You can remove something from the library by calling `delete_media`:

```rust
library.delete_media(media.id)?;
```

When a `Media` instance gets deleted all related files will be removed from the filesystem.

Deleting a model with associated media will also delete all associated files when its `MediaObserver` is registered. If you use soft deletes, the associated files won't be deleted. Use `Deletion::preserve_related` when hard-deleting an owner whose media should remain.

If you want to remove all associated media in a specific collection you can use the `clear_media_collection` method:

```rust
library.clear_media_collection(&your_model, "default")?;
library.clear_media_collection(&your_model, "images")?;
```

Also, there is a `clear_media_collection_except` method which can be useful if you want to remove only a few or some selected media in a collection. Pass the owner, collection name and IDs to keep:

```rust
let first = library.get_first_media(&your_model, "images")?.unwrap();
library.clear_media_collection_except(&your_model, "images", &[first.id])?;
```

## Are you a visual learner?

Watch the videos on [adding files](https://www.youtube.com/watch?v=ffcB3Anq634), [retrieving media](https://www.youtube.com/watch?v=9bP5FCFLfSo) and [removing media](https://www.youtube.com/watch?v=0liOx4T8RmY).
