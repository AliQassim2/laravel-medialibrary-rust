---
title: Naming generated files
weight: 11
---

### Naming original and conversion files

- Originals retain their input filename. Conversions use this format:

```text
{original-stem}-{conversion}.{extension}
```

- With `keep_original_image_format`, `jpg`, `jpeg`, `pjpg`, `png`, `gif`, `webp` and `avif` originals keep their extension and format, as in PHP. Other originals, such as BMP, TIFF or SVG, use the conversion's format, `jpg` by default.
- Use `using_file_name` when adding a file, or `rename_media` to rename an existing original. Regenerate derivatives to adopt a new basename.
- Implement `FileNamer` and register it with `library.file_namer(...)` to change naming policies:

```rust
use spatie_medialibrary::{FileNamer, Media};

struct ConversionNames;

impl FileNamer for ConversionNames {
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String {
        format!("{}-{conversion}.{extension}", media.uuid)
    }
}
```

- Override `original_file_name` for new originals and `download_file_name` for ZIP entries. Return a filename, not a directory. Generated names are validated before writing.
- Filenames may contain `:`, which PHP's default sanitizer keeps. Windows rejects it, because there it selects a drive or an alternate data stream.

### Naming responsive image files

- Responsive files use this format:

```text
{original-stem}-{conversion}-{width}x{height}.jpg
```

- Override `responsive_file_name(&self, media: &Media, conversion: &str, width: u32, height: u32)` to change these basenames. `conversion` is empty for original responsive images.
- Use a [path generator](using-a-custom-directory-structure.md) to change their directory.
- PHP-table models use `{stem}___{conversion}_{width}_{height}.{extension}`, with `media_library_original` for an empty conversion, retaining the base image's format. Override `php_responsive_file_name` to mirror a custom PHP namer, retaining the `___{conversion}_{width}_{height}` suffix PHP parses. PHP-layout `rename_media` renames originals and conversions together; responsive filenames remain in their stored metadata.
