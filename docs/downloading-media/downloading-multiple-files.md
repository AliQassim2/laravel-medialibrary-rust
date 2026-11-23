---
title: Downloading multiple files
weight: 2
---

The media library can zip files on the fly, so you don't need to create an archive on your server first. Files can come from different disks.

```rust
use spatie_laravel_contracts::http::Response;
use spatie_medialibrary::{MediaLibrary, ModelRef, Result};
use zip::write::SimpleFileOptions;

fn download(library: &MediaLibrary<'_>, owner: &ModelRef) -> Result<Response> {
    let downloads = library.get_media(owner, "downloads")?;
    library.zip_response(&downloads, "my-files.zip", SimpleFileOptions::default())
}
```

Pass custom [`SimpleFileOptions`](https://docs.rs/zip/latest/zip/write/type.SimpleFileOptions.html) to choose compression and other ZIP options:

```rust
use zip::{CompressionMethod, write::SimpleFileOptions};

let options = SimpleFileOptions::default()
    .compression_method(CompressionMethod::Deflated);
```

Use `download_zip(&items, writer)` to write an archive directly to any `Write` destination. For custom options, use `download_zip_with_options`.

To put files in folders inside the archive, set the [ZIP folder custom property](../advanced-usage/using-custom-properties.md#zip-file-folders).

## Are you a visual learner?

Watch [Downloading files](https://www.youtube.com/watch?v=cVcN03MWTb4).
