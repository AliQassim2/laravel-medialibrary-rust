---
title: Creating a custom image generator
weight: 2
---

If you want to generate a conversion for a file type that is not covered out of the box you can easily create your own media generator.

Generators can only be used to generate images, intended to be used as a thumbnail representation of files. Converting to any other file format other than images is unsupported.

In the following example we'll create a custom generator that can convert a PowerPoint to an image.

## Creating a custom image generator

Implement `ImageGenerator`. `supports` selects the MIME types to handle; `generate` returns an encoded image.

```rust
use spatie_medialibrary::{Conversion, ImageGenerator, Result};

struct PowerPoint {
    render: fn(&[u8]) -> Result<Vec<u8>>,
}

impl ImageGenerator for PowerPoint {
    fn supports(&self, mime: &str) -> bool {
        matches!(mime, "application/vnd.ms-powerpoint"
            | "application/vnd.openxmlformats-officedocument.presentationml.presentation")
    }

    fn generate(&self, bytes: &[u8], _mime: &str, _conversion: &Conversion) -> Result<Vec<u8>> {
        (self.render)(bytes)
    }
}
```

Supply your presentation renderer as `render`. Return PNG bytes so the processor can apply the requested conversion to the result.

## Registering the custom generator

Add it to `GeneratingProcessor::new().with_generator(generator)`, then pass the processor to `library.image_processor(processor)`. The first matching generator is used.

## Passing configuration to a custom image generator

Store configuration in your generator's fields and pass it when constructing the generator. This can include a renderer, executable path or rendering options.

## Only using a custom image generator a specific model

Configure the processor on the library instance handling that model. Other library instances can keep their own processors. Register the same processor in maintenance processes that regenerate those files.
