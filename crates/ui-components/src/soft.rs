//! Soft layers: a cheap blur for a whole component (`soft = radius` on the component).
//!
//! An SVG `feGaussianBlur` costs in proportion to the pixels and the radius, at full resolution,
//! every time the layer changes: a full-surface background pulsing with the music re-blurs ~1.4
//! million pixels per frame at 2× scale. A soft layer is instead **rasterised small** (so the
//! radius is only [`RADIUS_PX`] pixels there), blurred with a few **Kawase** passes (each pass
//! averages four diagonal 2×2 blocks at a growing distance: the CPU form of the two-tap bilinear
//! trick GPU Kawase uses), and the GPU stretches the small image back up with linear filtering,
//! which smooths it further. Blurred content has no detail to lose, so drawing it small costs
//! nothing visible, and the upload to the GPU shrinks by the same factor.

use resvg::tiny_skia::Pixmap;

/// The blur radius in pixels of the small raster; the raster's scale is chosen to make it so.
pub const RADIUS_PX: f32 = 4.0;
/// Kawase pass distances for a radius of ~[`RADIUS_PX`] (roughly a Gaussian, σ ≈ 3 px).
const PASSES: [usize; 4] = [0, 1, 1, 2];

/// The scale (pixels per logical unit) to rasterise a layer with blur radius `soft` at, never
/// more than the layer's normal `scale`.
pub fn raster_scale(soft: f32, scale: f32) -> f32 {
    (RADIUS_PX / soft.max(0.01)).min(scale)
}

/// Blurs the (premultiplied RGBA) pixmap in place.
pub fn kawase(pm: &mut Pixmap) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    if w < 2 || h < 2 {
        return;
    }
    let mut src: Vec<[u16; 4]> = pm.data().chunks_exact(4).map(|p| [p[0] as u16, p[1] as u16, p[2] as u16, p[3] as u16]).collect();
    let mut dst = vec![[0u16; 4]; w * h];
    for k in PASSES {
        pass(&src, &mut dst, w, h, k);
        std::mem::swap(&mut src, &mut dst);
    }
    for (o, p) in pm.data_mut().chunks_exact_mut(4).zip(&src) {
        // premultiplied stays valid: every channel is the same weighted average
        o.copy_from_slice(&[p[0] as u8, p[1] as u8, p[2] as u8, p[3] as u8]);
    }
}

/// One Kawase pass at distance `k`: each pixel becomes the mean of the four 2×2 blocks whose
/// corners sit k + ½ pixels away diagonally (16 pixels, edges clamped).
fn pass(src: &[[u16; 4]], dst: &mut [[u16; 4]], w: usize, h: usize, k: usize) {
    let at = |x: isize, y: isize| src[(y.clamp(0, h as isize - 1) as usize) * w + x.clamp(0, w as isize - 1) as usize];
    let k = k as isize;
    for y in 0..h as isize {
        for x in 0..w as isize {
            let mut sum = [0u32; 4];
            for (bx, by) in [(x - k - 1, y - k - 1), (x + k, y - k - 1), (x - k - 1, y + k), (x + k, y + k)] {
                for (px, py) in [(bx, by), (bx + 1, by), (bx, by + 1), (bx + 1, by + 1)] {
                    let p = at(px, py);
                    for c in 0..4 {
                        sum[c] += p[c] as u32;
                    }
                }
            }
            dst[y as usize * w + x as usize] = sum.map(|s| ((s + 8) / 16) as u16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::tiny_skia::Color;

    #[test]
    fn a_dot_spreads_and_keeps_its_weight() {
        let mut pm = Pixmap::new(32, 32).unwrap();
        for y in 14..18 {
            for x in 14..18 {
                pm.pixels_mut()[y * 32 + x] = resvg::tiny_skia::PremultipliedColorU8::from_rgba(255, 255, 255, 255).unwrap();
            }
        }
        let before: u32 = pm.data().chunks(4).map(|p| p[3] as u32).sum();
        kawase(&mut pm);
        let after: u32 = pm.data().chunks(4).map(|p| p[3] as u32).sum();
        assert!((after as f32 - before as f32).abs() / (before as f32) < 0.05, "{before} → {after}");
        let alpha = |x: usize, y: usize| pm.data()[(y * 32 + x) * 4 + 3];
        assert!(alpha(16, 16) < 255 && alpha(16, 16) > alpha(16, 21), "centre softened, falls off");
        assert!(alpha(16, 21) > 0, "reaches 5 px out");
        assert_eq!(alpha(0, 0), 0, "not everywhere");
    }

    #[test]
    fn a_flat_colour_stays_flat() {
        let mut pm = Pixmap::new(16, 12).unwrap();
        pm.fill(Color::from_rgba8(40, 120, 200, 255));
        let before = pm.data().to_vec();
        kawase(&mut pm);
        assert_eq!(pm.data(), &before[..]);
    }

    #[test]
    fn the_raster_is_small_for_big_radii() {
        assert_eq!(raster_scale(40.0, 2.0), 0.1);
        assert_eq!(raster_scale(1.0, 2.0), 2.0, "never above the normal scale");
    }
}
