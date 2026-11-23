---
title: Downloading multiple files
weight: 2
---

You might want to let users be able to download multiple files at once. Traditionally you'd have to create a zip archive that contains the requested files.

The media library is able to zip stream multiple files on the fly. So you don't need to create a zip archive on your server.

The `zip_response` method allows you to respond with a stream. Files will be zipped on the fly and you can even include files from multiple filesystems.

Here's an example on how it can be used:

```rust
use zip::write::SimpleFileOptions;

let downloads = library.get_media(&your_model, "downloads")?;
let response = library.zip_response(&downloads, "my-files.zip", SimpleFileOptions::default())?;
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
