---
title: Using your own width calculator
weight: 2
---

When generating images for a `srcset`, the media library calculates a set of target widths.

### The default calculator

`FileSizeOptimizedWidthCalculator` predicts widths where each file will be about 70% of the previous file's size. It stops when the predicted file size is below 10 KiB or the width is below 20 pixels. Larger images will have more variations.

### Using your own width calculator

Implement `WidthCalculator` and pass it to `library.width_calculator(...)`. Return positive widths no larger than the source image, without duplicates:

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
