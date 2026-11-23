---
title: Naming generated files
weight: 11
---

### Naming original and conversion files

Original files keep their filename. Use `using_file_name` to choose another name when adding a file, or `rename_media` to rename an existing file and its conversions.

Converted files use this format:

```text
{original-stem}-{conversion}.{extension}
```

To change it, implement `FileNamer` and register it with `library.file_namer(...)`:

```rust
use spatie_medialibrary::{FileNamer, Media};

struct ConversionNames;

impl FileNamer for ConversionNames {
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String {
        format!("{}-{conversion}.{extension}", media.uuid)
    }
}
```

Override `download_file_name` to choose names inside ZIP downloads. Return a filename, not a directory.

### Naming responsive image files

Responsive files use the conversion name, media UUID and dimensions:

```text
{conversion-or-original}-{uuid}-{width}x{height}.jpg
```

Use a [path generator](using-a-custom-directory-structure.md) to change their directory. Responsive basenames aren't customized through `FileNamer`.
