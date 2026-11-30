---
title: Getting started with responsive images
weight: 1
---

Websites are viewed on various devices with widely differing screen sizes and connection speeds. When serving images it's best not to use the same image for all devices. A large image might be fine on a desktop computer with a fast internet connection, but on a small mobile device with limited bandwidth, the download might take a long time.

The media library has support for generating the necessary files and HTML markup for responsive images. In addition the media library also has support for progressive image loading.

[Try a demo of the concept here.](demo.md)

## Are you a visual learner?

Watch [Responsive images](https://www.youtube.com/watch?v=-RPDEHV6Zlw).

### Introducing the srcset attribute

The most common way to display a picture is by using an `img` element with a `src` attribute.

```html
<img src="my-image.jpg" alt="A mountain">
```

Using this markup the browser will always display `my-image.jpg` regardless of screen size.

As described in the [HTML specification](https://html.spec.whatwg.org/multipage/embedded-content.html#attr-img-srcset) you can also use a `srcset` attribute to indicate different versions of your image and their respective width.

```html
<img src="large.jpg" alt="A mountain"
     srcset="large.jpg 2400w, medium.jpg 1200w, small.jpg 600w">
```

### A pragmatic sizes approach

The `srcset` attribute is commonly accompanied by the `sizes` attribute to tell the browser beforehand how a picture will be rendered for different breakpoints.

```html
<img src="large.jpg" alt="A mountain"
     srcset="large.jpg 2400w, medium.jpg 1200w, small.jpg 600w"
     sizes="(min-width: 1200px) 50vw, 100vw">
```

When using `srcset` and `sizes`, the browser will automatically figure out which image is best to use.

Say your browser is 1200 pixels wide, the `sizes` attribute demands an image half the size (50vw = 600px). You'll end up with the `small.jpg` version. But presume you have a retina screen with pixel density 2, the browser knows we'd need the `medium.jpg` to render the image crisply.

The `sizes` attribute requires a lot of work though: you'd need to co-ordinate between your responsive CSS and the output HTML to set the right `sizes` for every image and every layout scenario.

The media library starts with `sizes="100vw"`. Its browser module measures the rendered image and updates `sizes` to that width in viewport units. Making the browser wider can then load a larger version. Without JavaScript, the browser still loads the image.

<a id="progressive-image-loading"></a>

### Progressive image loading

When visiting a [Medium](https://medium.com/) blog you might have noticed (on a slower connection) that before a full image is displayed, a blurred version of the image is shown. The blurred image is replaced by a high res one as soon as that big version has been downloaded. The blurred image is actually a very tiny image that's being sized up.

The advantage of displaying a blurred version is that a visitor has a hint of what is going to be displayed very early on and that your page layout is ready right away.

The media library comes with support for progressive image loading out of the box. The tiny blurred image will automatically be generated whenever you use responsive images. The placeholder is included as a data URI in the initial HTML, so it is available in the initial response right away without an extra network request.

Serve `resources/responsive.css` and `resources/responsive.js` with your application. Load the stylesheet and the script with `type="module"`. The module hides the placeholder after a successful load and also handles images added to the page later.

If you want to use responsive images but don't want the progressive image loading, you can set `library.config.tiny_placeholders` to `false`.

### Generating the necessary images

In the `srcset` attribute of `img` various image files can be specified. The media library can automatically generate those images for you.

When adding an image to the media library simply use the `with_responsive_images` function.

```rust
library.add_media(&your_model, &path_to_file)?
    .with_responsive_images()
    .to_media_collection("default", None).await?;
```

Original variants are queued by default. Run the [native worker](../advanced-usage/maintenance.md#run-the-durable-worker), then retrieve the media again. Set `library.config.responsive_images_scheduling` to `Scheduling::Immediate` to execute after commit. Deferred scheduling is unsupported and returns an error. Conversion variants follow their conversion's scheduling.

Behind the scenes, the media library will generate multiple size variations of your image. To learn which variations are generated and how to customize head over [here](using-your-own-width-calculator.md).

### Displaying responsive images

To display a responsive image simply render a `Media` object with `img` in your view.

```rust
let html = library.img(&media, "", &[("class", "photo")]).await?;
```

To build your own markup, use `library.srcset(media, "")` for the original's variants.

### Generating responsive images for conversions

You can also generate responsive images for any [image conversions](../converting-images/defining-conversions.md) you define. Simply use `with_responsive_images` when defining a conversion.

Here's an example where we define a conversion to make a greyscale version and generate responsive, greyscaled images.

```rust
use spatie_medialibrary::Conversion;

let greyscale = Conversion::new("my-conversion")
    .greyscale().quality(80).with_responsive_images();
```

Pass `"my-conversion"` to async `img` or `srcset` to display those variants. Responsive files use the package's JPEG defaults.
