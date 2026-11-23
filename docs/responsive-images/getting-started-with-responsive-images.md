---
title: Getting started with responsive images
weight: 1
---

When serving images, it's best not to use the same image for all devices. A large image might be fine on a desktop computer, but take a long time to download on a small mobile device.

The media library can generate the files and HTML markup for responsive images. It also supports progressive image loading. [Try the demo](demo.md).

## Are you a visual learner?

Watch [Responsive images](https://www.youtube.com/watch?v=-RPDEHV6Zlw).

### Introducing the srcset attribute

An `img` with only a `src` always downloads the same file. Use `srcset` to give the browser different versions of the image and their widths:

```html
<img src="large.jpg" alt="A mountain"
     srcset="large.jpg 2400w, medium.jpg 1200w, small.jpg 600w">
```

### A pragmatic sizes approach

The `sizes` attribute tells the browser how wide the image will be in the layout. Together with `srcset`, it lets the browser choose a file for the screen size and pixel density.

The media library starts with `sizes="100vw"`. Its browser module measures the rendered image and updates `sizes` to that width in viewport units. Making the browser wider can then load a larger version. Without JavaScript, the browser still loads the image.

### Progressive image loading

A tiny blurred image gives visitors a hint of what will be displayed while the full image downloads. The media library generates this placeholder with the responsive images and includes it as a data URI in the initial HTML.

Serve `resources/responsive.css` and `resources/responsive.js` with your application. Load the stylesheet and the script with `type="module"`. The module hides the placeholder after a successful load and also handles images added to the page later.

Set `library.config.tiny_placeholders = false` to turn off placeholders.

### Generating the necessary images

Use `with_responsive_images` when adding an image, defining a collection, or defining a conversion:

```rust
use spatie_medialibrary::{Collection, Conversion};
let photos = Collection::new("photos").with_responsive_images();
let thumb = Conversion::new("thumb").width(640).with_responsive_images();
assert!(photos.responsive && thumb.responsive);
```

Original variants are queued by default. Run the [worker](../advanced-usage/maintenance.md#run-the-durable-worker), then retrieve the media again. Set `library.config.responsive_images_scheduling` to `Scheduling::Immediate` or `Scheduling::Deferred` to change this. Conversion variants follow their conversion's scheduling.

See [the width calculator](using-your-own-width-calculator.md) to change which variations are generated.

### Displaying responsive images

Use `img` to render the image with its `srcset`, dimensions and placeholder:

```rust
# use spatie_medialibrary::{MediaLibrary, Media, Result};
# fn render(library: &MediaLibrary<'_>, media: &Media) -> Result<()> {
let html = library.img(media, "", &[("class", "photo")])?;
# Ok(()) }
```

To build your own markup, use `library.srcset(media, "")` for the original's variants.

### Generating responsive images for conversions

Use `with_responsive_images` when defining a conversion:

```rust
use spatie_medialibrary::Conversion;

let greyscale = Conversion::new("my-conversion")
    .greyscale().quality(80).with_responsive_images();
```

Pass `"my-conversion"` to `img` or `srcset` to display those variants. The conversion's quality also applies to its responsive images.
