---
title: Using your own width calculator
weight: 2
---

When generating images to be used in a `srcset`, the media library will calculate a set of target widths. The type responsible for generating the target widths can be registered with `library.width_calculator(...)`.

### The default calculator

The default width calculator shipped with the media library is named `FileSizeOptimizedWidthCalculator`. This type uses an algorithm which produces widths of which it is predicted that each one results in a file being ±70% of the filesize of the previous variation. The calculator will keep generating variations until the predicted file size is lower than 10 KiB or the target width is less than 20 pixels. So for an image with large dimensions the media library will generate more variations than for an image with smaller dimensions.

### Using your own width calculator

In most cases the default `FileSizeOptimizedWidthCalculator` will generate pretty good results. But if for some reason you need to customize the behaviour you can implement your own `WidthCalculator` and pass it to `library.width_calculator(...)`. Return positive widths no larger than the source image, without duplicates:

```rust
use spatie_medialibrary::WidthCalculator;
struct Breakpoints;
impl WidthCalculator for Breakpoints {
    fn widths(&self, _size: u64, width: u32, _height: u32) -> Vec<u32> {
        [320, 640, 1280].into_iter().filter(|candidate| *candidate <= width).collect()
    }
}
assert_eq!(Breakpoints.widths(100_000, 900, 600), vec![320, 640]);
```
