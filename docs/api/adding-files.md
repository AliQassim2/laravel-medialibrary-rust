---
title: Adding files
weight: 1
---

Pick a starting method, optionally add middle methods, and finish with a finishing method. For example:

```rust
use serde_json::json;
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn add(library: &mut MediaLibrary<'_>, owner: &ModelRef) -> Result<()> {
    library.add_media(owner, "image.jpg")?
        .with_custom_properties(json!({"primaryColor": "red"}))
        .preserving_original()
        .to_media_collection("images", None)?;
    Ok(())
}
```

The headings below use the PHP method names for reference. Rust calls use snake_case and take an explicit owner.

## Starting methods

### addMedia

`library.add_media(owner, path)?` adds a local file. The source is removed after the original has been stored. Use `preserving_original` to keep it.

### addMediaFromUrl

`library.add_media_from_url(owner, url)?` downloads an HTTP(S) URL. For authentication, register a [custom downloader](../advanced-usage/using-a-custom-media-downloader.md). Read the [URL security requirements](../../COMPATIBILITY.md#intentional-safety-differences) before accepting user-supplied URLs.

### addMediaFromDisk

`library.add_media_from_disk(owner, "s3", "incoming/photo.jpg")?` adds a file from a registered disk. Use `preserving_original` to leave the source on that disk.

### addMediaFromRequest

Extract an upload with `http::upload(request, field, maximum)` from the HTTP adapter, then call `library.add_media_from_upload(owner, upload)?`. The upload parser consumes the request body.

### addMultipleMediaFromRequest

For multiple uploads, loop over the upload values supplied by your HTTP layer. Finish one adder before starting the next:

```rust
use spatie_laravel_contracts::http::Upload;
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};

fn add(library: &mut MediaLibrary<'_>, owner: &ModelRef, uploads: Vec<Upload>) -> Result<()> {
    for upload in uploads {
        library.add_media_from_upload(owner, upload)?
            .to_media_collection("images", None)?;
    }
    Ok(())
}
```

### addAllMediaFromRequest

Use the same loop with all uploads extracted by your HTTP layer. There is no global current-request accessor.

### addMediaFromBase64

`library.add_media_from_base64(owner, "image.png", encoded)?` accepts base64 text or a base64 data URI. Configure accepted MIME types on the destination collection.

### addMediaFromString

`library.add_media_from_string(owner, "my string")` uses `text.txt` as its filename. Change it with `using_file_name`.

### addMediaFromStream

`library.add_media_from_stream(owner, "file.txt", reader)?` reads from any `Read` implementation. Supply the filename explicitly.

For bytes already in memory, use `library.add_media_from_bytes(owner, "file.txt", bytes)`.

### copyMedia

`library.copy_media(owner, path)?` adds a local file without removing its source.

## Middle methods

### preserveOriginal

`adder.preserving_original()` keeps the source file after adding it.

### usingName

`adder.using_name("My photo")` sets the media name.

### setName

Use `using_name`; Rust has no separate alias.

### usingFileName

`adder.using_file_name("photo.jpg")` sets the filename stored on disk.

### setFileName

Use `using_file_name`; Rust has no separate alias.

### withCustomProperties

`adder.with_custom_properties(json!({"primaryColor": "red"}))` stores custom metadata. See [using custom properties](../advanced-usage/using-custom-properties.md).

You can also add custom headers, media-specific manipulations, a conversions disk, responsive images and an order with `add_custom_headers`, `with_manipulations`, `storing_conversions_on_disk`, `with_responsive_images` and `set_order`.

## Finishing methods

### toMediaCollection

`adder.to_media_collection("default", None)?` stores the file and returns a `Media`. Pass a disk as the second argument to override the collection's disk.

### toMediaCollectionOnCloudDisk

Pass the registered cloud disk explicitly: `adder.to_media_collection("default", Some("s3"))?`.
