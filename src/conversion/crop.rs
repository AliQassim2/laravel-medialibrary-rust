use super::{center_canvas, dimensions, fit_size};
use crate::Result;
use image::{DynamicImage, Rgba, RgbaImage, imageops::FilterType};

pub(crate) fn stages(sw: u32, sh: u32, width: u32, height: u32) -> [(u32, u32); 2] {
    let axis = |w, h, by_height| {
        let ratio = f64::from(w) / f64::from(h);
        let (dw, dh) = if by_height {
            ((f64::from(height) * ratio).round().max(1.) as u32, height)
        } else {
            (width, (f64::from(width) / ratio).round().max(1.) as u32)
        };
        fit_size(w, h, dw, dh, false)
    };
    let first = if sw < width || sh < height {
        axis(sw, sh, width < height)
    } else {
        (sw, sh)
    };
    let cover_height = f64::from(sw) / f64::from(sh) > f64::from(width) / f64::from(height);
    [first, axis(first.0, first.1, cover_height)]
}

pub(super) fn resize(mut image: DynamicImage, width: u32, height: u32) -> Result<DynamicImage> {
    for (rw, rh) in stages(image.width(), image.height(), width, height) {
        if dimensions(rw, rh).is_err() {
            // An oversized preliminary stage already covers the target; its second resize
            // is a no-op. Sample only the final viewport, keeping both rounding stages.
            return Ok(window(&image, rw, rh, width, height));
        }
        if (rw, rh) != (image.width(), image.height()) {
            image = image.resize_exact(rw, rh, FilterType::Lanczos3);
        }
    }
    Ok(center_canvas(image, width, height))
}

// Separable Lanczos3, as used by image::imageops::resize, evaluated only for the
// visible output. A whole-image cover resize can be billions of pixels wide.
fn weights(source: u32, resized: u32, output: u32) -> Vec<(u32, Vec<f32>)> {
    let ratio = source as f32 / resized as f32;
    let scale = ratio.max(1.);
    let offset = resized / 2 - output / 2;
    (offset..offset + output)
        .map(|position| {
            let center = (position as f32 + 0.5) * ratio;
            let left =
                ((center - 3. * scale).floor() as i64).clamp(0, i64::from(source) - 1) as u32;
            let right = ((center + 3. * scale).ceil() as i64)
                .clamp(i64::from(left) + 1, i64::from(source)) as u32;
            let mut weights: Vec<_> = (left..right)
                .map(|index| {
                    let x = (index as f32 - (center - 0.5)) / scale;
                    let sinc = |x: f32| {
                        if x == 0. {
                            1.
                        } else {
                            let x = x * std::f32::consts::PI;
                            x.sin() / x
                        }
                    };
                    if x.abs() < 3. {
                        sinc(x) * sinc(x / 3.)
                    } else {
                        0.
                    }
                })
                .collect();
            let sum: f32 = weights.iter().sum();
            for weight in &mut weights {
                *weight /= sum;
            }
            (left, weights)
        })
        .collect()
}

fn window(image: &DynamicImage, rw: u32, rh: u32, width: u32, height: u32) -> DynamicImage {
    let xs = weights(image.width(), rw, width);
    let ys = weights(image.height(), rh, height);
    let left = xs[0].0;
    let top = ys[0].0;
    let (right, weights) = &xs[xs.len() - 1];
    let source_width = right + weights.len() as u32 - left;
    let (bottom, weights) = &ys[ys.len() - 1];
    let source_height = bottom + weights.len() as u32 - top;
    let source = image
        .crop_imm(left, top, source_width, source_height)
        .to_rgba32f();
    let mut output = RgbaImage::new(width, height);
    let mut row = vec![[0.; 4]; source_width as usize];
    for (y, (start, weights)) in ys.iter().enumerate() {
        row.fill([0.; 4]);
        for (index, weight) in weights.iter().enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let sample = source.get_pixel(x as u32, start + index as u32 - top);
                for channel in 0..4 {
                    pixel[channel] += sample[channel] * weight;
                }
            }
        }
        for (x, (start, weights)) in xs.iter().enumerate() {
            let mut pixel = [0.; 4];
            for (index, weight) in weights.iter().enumerate() {
                let sample = row[(start - left) as usize + index];
                for channel in 0..4 {
                    pixel[channel] += sample[channel] * weight;
                }
            }
            output.put_pixel(
                x as u32,
                y as u32,
                Rgba(pixel.map(|c| (c.clamp(0., 1.) * 255.).round() as u8)),
            );
        }
    }
    DynamicImage::ImageRgba8(output)
}
