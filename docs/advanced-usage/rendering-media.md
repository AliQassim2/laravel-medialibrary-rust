---
title: Rendering media
weight: 5
---

If your media is an image, use `img` to render it:

```rust
use spatie_medialibrary::{MediaLibrary, Media, Result};

fn render(library: &MediaLibrary<'_>, media: &Media) -> Result<String> {
    library.img(media, "", &[])
}
```

This returns an `img` tag whose `src` points to the original file. Pass `"thumb"` instead of `""` to render a conversion.

Add extra attributes with the final argument:

```rust
# use spatie_medialibrary::{MediaLibrary, Media, Result};
# fn render(library: &MediaLibrary<'_>, media: &Media) -> Result<String> {
library.img(media, "thumb", &[("class", "thumbnail"), ("loading", "lazy")])
# }
```

Build conditional class names in your view before passing them. Use CSS classes rather than inline styles.

## Customizing the views

To use your own template, combine `get_url`, `srcset` and the placeholder in `media.placeholders`. See [customizing the rendered HTML](../responsive-images/customizing-the-rendered-html.md).
