---
title: Rendering media
weight: 5
---

If your `media` instance concerns an image, you can render it in a view.

```rust
let html = library.img(&media, "", &[])?;
```

This will output an `img` tag with a `src` attribute that contains a URL to the media.

You can also render an `img` for a conversion.

```rust
let html = library.img(&media, "thumb", &[])?;
```

You can add extra attributes with the final argument.

```rust
let html = library.img(&media, "", &[("class", "my-class"), ("loading", "lazy")])?;
```

Build conditional class names in your view before passing them. Use CSS classes rather than inline styles.

## Customizing the views

To use your own template, combine `get_url`, `srcset` and the placeholder in `media.placeholders`. See [customizing the rendered HTML](../responsive-images/customizing-the-rendered-html.md).
