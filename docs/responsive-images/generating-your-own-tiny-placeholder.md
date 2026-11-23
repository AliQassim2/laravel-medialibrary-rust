---
title: Generating your own tiny placeholder
weight: 4
---

When generating responsive images, the media library will generate a tiny version of your image which will be used for [progressive image loading](getting-started-with-responsive-images.md#progressive-image-loading). By default, this tiny version will be a blurred version of the original.

You can customize how the tiny version of the image should be generated. Maybe you want to just use the dominant color instead of blur. Implement `TinyPlaceholderGenerator` and register it with `library.placeholder_generator(...)`.

Its `generate(&[u8]) -> Result<String>` method receives the source image bytes and returns a data URI. The default `BlurredPlaceholder` makes a blurred image no larger than 32 × 32 pixels.
