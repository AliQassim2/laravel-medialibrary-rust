---
title: Downloading multiple files
weight: 2
---

`zip_response` returns a real native `Streamed` response. Sources spool from real disks before output; the archive itself is produced through bounded channels. Allow temporary disk capacity for all selected source files.

```rust
let downloads = library.get_media(&your_model, "images").await?;
let response = library.zip_response(&downloads, "my-files.zip", zip::write::SimpleFileOptions::default()).await?;
```

```rust
let mut bytes = Vec::new();
library.download_zip(&[media.clone(), media.clone()], &mut bytes).await?;
let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
assert_eq!(archive.len(), 2);
```

`download_zip_with_options` accepts custom ZIP options. Entry names are unique, even for duplicate source names. The `zip_filename_prefix` [custom property](../advanced-usage/using-custom-properties.md#zip-file-folders) chooses a folder inside the archive. Unsafe prefixes fail rather than being sanitized.
