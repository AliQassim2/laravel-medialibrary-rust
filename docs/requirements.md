---
title: Requirements
weight: 5
---

Media Library requires **Rust 1.99+** and the real `laravel-rust = 0.1.0`. The crate uses edition 2024. Building SQLite also requires a C compiler.

Still-image resizing and encoding use the published `spatie-image = 1.0.0` crate with AVIF encoding enabled. The limited decoder keeps EXIF orientation, a 32,768-pixel axis limit, 64-million-pixel limit and 256 MiB decoding allocation limit.

Install ImageMagick 7's `magick` for advanced filters, animated images, TIFF/WebP/AVIF inputs and SVG generation. Basic JPEG/PNG transforms run in process. Optional generators use `pdftoppm` for PDFs and `ffmpeg` for video frames. Optimization uses the published `spatie-image-optimizer = 1.0.2` crate and its separately installed native tools. Programs must be sandboxed for untrusted input.

Supported raster inputs and outputs are JPEG, PNG, GIF, WebP, BMP, TIFF and AVIF. GIF/WebP animations and multi-page TIFF retain frames for animated output; still output selects the first frame. Exact codec support depends on the installed native build. The optional progressive renderer uses a browser module and stylesheet; image delivery still works without JavaScript.

## Older versions

There is no release for Rust versions below 1.99. Use a supported toolchain to build the package.
