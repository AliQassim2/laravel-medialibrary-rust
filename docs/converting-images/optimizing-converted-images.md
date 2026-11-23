---
title: Optimizing converted images
weight: 3
---

The media library runs converted images through a chain of image optimization tools to reduce their size. Your original files are not modified.

To skip optimization for a conversion, use `non_optimized`:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .width(368).height(232).sharpen(10.)
    .non_optimized();
assert!(!thumb.optimize);
```

The package uses JpegOptim, Pngquant, Optipng, SVGO, Gifsicle, Cwebp and Avifenc when available. See [installation](../installation-setup.md#setting-up-optimization-tools) for the required programs.

## Are you a visual learner?

Watch the [video course](https://spatie.be/courses/discovering-laravel-media-library) for an introduction to image optimization.

## Which tools will do what?

### JPGs

JpegOptim limits quality to 85%, strips metadata and makes JPEGs progressive.

### PNGs

Pngquant reduces the palette. Optipng then applies lossless compression with optimization level 2 and non-interlaced output.

### SVGs

SVGO removes unnecessary SVG data. Check optimized SVGs before using them; changes can affect how an image renders.

### GIFs

Gifsicle uses `-O3` for its highest optimization level. WebP and AVIF files use Cwebp and Avifenc respectively.
