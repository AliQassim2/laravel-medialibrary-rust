---
title: Using a custom directory structure
weight: 5
---

By default, files will be stored inside a directory that uses the `id` of its `Media` object as a name. Converted images will be stored inside a directory named `conversions`. Responsive images go in `responsive-images`:

```text
1/{uuid}/photo.jpg
1/conversions/{attempt-uuid}/photo-thumb.jpg
1/responsive-images/{uuid}-320x200.jpg
2/{uuid}/photo.jpg
```

Putting files inside their own folders guarantees that files with the same name can be added without any problems.

To override this default folder structure, implement the `PathGenerator` trait:

```rust
use spatie_medialibrary::{Media, PathGenerator};

struct UuidPaths;

impl PathGenerator for UuidPaths {
    fn directory(&self, media: &Media) -> String {
        format!("media/{}", media.uuid)
    }
}
```

Register it with `library.path_generator(UuidPaths)`. Override `conversions_directory` and `responsive_directory` if they shouldn't be subdirectories of the original directory. Return relative paths unique to each media item.

### Model-specific Custom Path Generators

You can use `media.owner.kind` inside your generator to choose a directory structure for each model kind. This allows you to customize the directory structure on a per-model basis.

### Defining a Custom Path Generator Inside a Model or Service Provider

Construct and register the generator when setting up the library. Pass any application dependencies through the generator's fields. To add a shared prefix without a custom generator, use `DefaultPathGenerator { prefix: "media".into() }`.

Changing the generator doesn't move existing files. Their saved paths continue to be used.

## Are you a visual learner?

Watch [Custom paths](https://www.youtube.com/watch?v=hCXtDyGcPSo).
