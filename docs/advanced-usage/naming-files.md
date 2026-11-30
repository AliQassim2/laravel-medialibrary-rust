---
title: Naming generated files
weight: 11
---

### Naming original and conversion files

By default, all original files will retain the original name.

All converted files will be named in this format:

```text
{original-stem}-{conversion}.{extension}
```

Use `using_file_name` to choose another name when adding a file, or async `rename_media` to rename an existing original. Regenerate derivatives to adopt a new basename.

If you want to use a different formatting to name your converted files, you can implement your own `FileNamer` and register it with `library.file_namer(...)`:

```rust
use spatie_medialibrary::{FileNamer, Media};

struct ConversionNames;

impl FileNamer for ConversionNames {
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String {
        format!("{}-{conversion}.{extension}", media.uuid)
    }
}
```

Override `original_file_name(&self, name: &str)` to apply a naming policy to new originals, and `download_file_name` to choose names inside ZIP downloads. Return a filename, not a directory. All generated names are validated before writing.

### Naming responsive image files

By default, all responsive image files will be named in this format:

```text
{original-stem}-{conversion}-{width}x{height}.jpg
```

Override `responsive_file_name(&self, media: &Media, conversion: &str, width: u32, height: u32)` to change these basenames. `conversion` is empty for original responsive images. Use a [path generator](using-a-custom-directory-structure.md) to change their directory.
