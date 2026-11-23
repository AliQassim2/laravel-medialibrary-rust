---
title: Generating your own tiny placeholder
weight: 4
---

When generating responsive images, the media library creates a tiny blurred version for [progressive image loading](getting-started-with-responsive-images.md#progressive-image-loading).

You can change how that image is generated. For example, you might want a dominant color instead of a blur. Implement `TinyPlaceholderGenerator` and register it with `library.placeholder_generator(...)`.

Its `generate(&[u8]) -> Result<String>` method receives the source image bytes and returns a data URI. The default `BlurredPlaceholder` makes a blurred image no larger than 32 × 32 pixels.
