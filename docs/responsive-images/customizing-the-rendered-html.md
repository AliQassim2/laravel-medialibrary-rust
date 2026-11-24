---
title: Customizing the rendered HTML
weight: 3
---

Whenever you use a `media` instance as output with `img`, the media library will generate an `img` tag with the necessary `src`, `srcset` and `alt` attributes. You can customize the rendered output by passing extra attributes:

```rust
let html = library.img(&media, "thumb", &[("loading", "lazy"), ("class", "thumbnail")])?;
```

The media name supplies the alt text. Images with a placeholder also have a `data-media-progressive` wrapper and an aria-hidden placeholder image.

For a custom template, use `get_url`, `srcset` and `media.placeholders` to build your own markup. Escape values in your template language. See [attribute restrictions](https://github.com/spatie/laravel-medialibrary-rust/blob/main/COMPATIBILITY.md#intentional-safety-differences).
