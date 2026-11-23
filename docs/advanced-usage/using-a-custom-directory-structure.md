---
title: Using a custom directory structure
weight: 5
---

By default, each file is stored in a directory named after its media ID. Converted images go in `conversions`, and responsive images go in `responsive-images`:

```text
1/photo.jpg
1/conversions/photo-thumb.jpg
1/responsive-images/...
2/photo.jpg
```

Separate directories allow different media items to have the same filename.

To change this structure, implement `PathGenerator`:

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

Use `media.owner.kind` inside your generator to choose a directory structure for each model kind.

### Defining a Custom Path Generator Inside a Model or Service Provider

Construct and register the generator when setting up the library. Pass any application dependencies through the generator's fields. To add a shared prefix without a custom generator, use `DefaultPathGenerator { prefix: "media".into() }`.

Changing the generator doesn't move existing files. Their saved paths continue to be used.

## Are you a visual learner?

Watch [Custom paths](https://www.youtube.com/watch?v=hCXtDyGcPSo).
