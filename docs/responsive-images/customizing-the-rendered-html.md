---
title: Customizing the rendered HTML
weight: 3
---

Use `img` to render an image with the necessary `src`, `srcset` and `alt` attributes. Pass extra attributes to customize the output:

```rust
# use spatie_medialibrary::{MediaLibrary, Media, Result};
# fn render(library: &MediaLibrary<'_>, media: &Media) -> Result<()> {
let html = library.img(media, "thumb", &[("loading", "lazy"), ("class", "thumbnail")])?;
# Ok(()) }
```

The media name supplies the alt text. Images with a placeholder also have a `data-media-progressive` wrapper and an aria-hidden placeholder image.

For a custom template, use `get_url`, `srcset` and `media.placeholders` to build your own markup. Escape values in your template language. See [attribute restrictions](../../COMPATIBILITY.md#intentional-safety-differences).
