//! The blades, drawn when the app starts: six tufts of grass in greys, for a
//! meadow's colour to paint, and two stands of flowers in their own colours.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

pub const COLS: u32 = 4;
pub const ROWS: u32 = 2;
/// Cells of grass; the rest are flowers.
pub const TUFTS: u32 = 6;
pub const FLOWERS: u32 = COLS * ROWS - TUFTS;
/// One cell, texels: twice as wide as tall, as a card is.
const W: usize = 256;
const H: usize = 128;
const MIPS: u32 = 6;

/// A hash of two words in `[0, 1)`.
pub fn hash01(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2545_f491);
    h ^= h >> 13;
    h = h.wrapping_mul(0x9e37_79b1);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

/// One cell as it is drawn: colour and cover, top row first.
struct Cell {
    px: Vec<[f32; 4]>,
}

impl Cell {
    fn lay(&mut self, x: usize, y: usize, c: [f32; 3], a: f32) {
        let p = &mut self.px[y * W + x];
        for i in 0..3 {
            p[i] += (c[i] - p[i]) * a;
        }
        p[3] += (1.0 - p[3]) * a;
    }

    /// A blade from `x0` along the foot, `tall` texels high, leaning `lean`
    /// and curling `curl` texels by its tip, `wide` at its foot.
    fn blade(&mut self, x0: f32, tall: f32, lean: f32, curl: f32, wide: f32, c: [f32; 3]) {
        for row in 0..(tall as usize).min(H) {
            let t = row as f32 / tall;
            let cx = x0 + lean * t + curl * t * t * t;
            // How much wider it is cut across its lean.
            let slant = ((lean + 3.0 * curl * t * t) / tall).hypot(1.0);
            let half = wide * 0.5 * (1.0 - t.powf(1.8)) * slant + 0.35;
            let y = H - 1 - row;
            let from = (cx - half - 1.0).floor().max(1.0) as usize;
            for x in from..((cx + half + 2.0) as usize).min(W - 1) {
                let d = x as f32 + 0.5 - cx;
                let a = (half - d.abs() + 0.5).clamp(0.0, 1.0);
                if a > 0.0 {
                    // Dark at the foot, where its neighbours shade it, and a
                    // lit edge down one side.
                    let lit = 0.42 + 0.58 * t.powf(0.7) + 0.10 * (d / half).clamp(-1.0, 1.0);
                    self.lay(x, y, c.map(|v| (v * lit).min(1.0)), a);
                }
            }
        }
    }

    /// A flower of `petals`, `r` texels across its radius.
    fn head(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        petals: f32,
        turn: f32,
        c: [f32; 3],
        eye: [f32; 3],
    ) {
        for y in (cy - r - 1.0).max(0.0) as usize..((cy + r + 2.0) as usize).min(H) {
            for x in (cx - r - 1.0).max(1.0) as usize..((cx + r + 2.0) as usize).min(W - 1) {
                let (dx, dy) = (x as f32 + 0.5 - cx, (y as f32 + 0.5 - cy) * 1.25);
                let d = dx.hypot(dy);
                let lobe = 0.72 + 0.28 * (dy.atan2(dx) * petals + turn).cos();
                let a = (r * lobe - d + 0.5).clamp(0.0, 1.0);
                if a > 0.0 {
                    let shade = 0.78 + 0.22 * (d / r);
                    self.lay(x, y, c.map(|v| v * shade), a);
                }
                self.lay(x, y, eye, (r * 0.3 - d + 0.5).clamp(0.0, 1.0));
            }
        }
    }
}

fn cell(n: u32) -> Cell {
    let mut cell = Cell {
        px: vec![[0.0; 4]; W * H],
    };
    let mut k = 0;
    let mut roll = || {
        k += 1;
        hash01(n * 7919 + 13, k)
    };
    let flowers = n >= TUFTS;
    let blades = if flowers { 16 } else { 58 };
    for i in 0..blades {
        // The back ones first, and darker.
        let near = i as f32 / blades as f32;
        let side = roll() * 2.0 - 1.0;
        let x0 = W as f32 * (0.5 + side * 0.34);
        // Tallest in the middle, and it falls outward.
        let tall = H as f32 * (0.42 + 0.56 * roll()) * (1.0 - 0.45 * side.abs().powf(1.5));
        let lean = (side * 0.5 + (roll() - 0.5) * 0.8) * tall * 0.5;
        let curl = (side + (roll() - 0.5) * 1.4) * tall * 0.28;
        let v = 0.62 + 0.3 * near + 0.16 * (roll() - 0.5);
        let c = if flowers {
            [v * 0.50, v * 0.66, v * 0.24]
        } else {
            [v; 3]
        };
        let low = if flowers { 0.6 } else { 1.0 };
        cell.blade(x0, tall * low, lean, curl, 3.0 + 2.6 * roll(), c);
    }
    if flowers {
        let daisy = n == TUFTS;
        for _ in 0..7 {
            let x0 = W as f32 * (0.5 + (roll() - 0.5) * 0.62);
            let tall = H as f32 * (0.55 + 0.32 * roll());
            let lean = (roll() - 0.5) * 30.0;
            cell.blade(x0, tall, lean, 0.0, 1.8, [0.36, 0.5, 0.18]);
            let (r, petals, c, eye) = if daisy {
                (
                    8.0 + 2.5 * roll(),
                    9.0,
                    [0.97, 0.96, 0.92],
                    [0.93, 0.70, 0.12],
                )
            } else {
                (
                    6.5 + 2.5 * roll(),
                    6.0,
                    [0.50, 0.36, 0.86],
                    [0.26, 0.14, 0.42],
                )
            };
            cell.head(x0 + lean, H as f32 - tall, r, petals, roll() * 6.0, c, eye);
        }
    }
    cell
}

/// The whole sheet with its smaller copies, each keeping as much of itself
/// over the cut as the first: a plain average thins far grass to nothing.
pub fn image() -> Image {
    let (w, h) = (W * COLS as usize, H * ROWS as usize);
    let mut level = vec![[0.0f32; 4]; w * h];
    for n in 0..COLS * ROWS {
        let c = cell(n);
        // What shows where a texel is half covered is the cell's own mean.
        let (mut sum, mut cover) = ([0.0f32; 3], 0.0f32);
        for p in &c.px {
            for i in 0..3 {
                sum[i] += p[i] * p[3];
            }
            cover += p[3];
        }
        let mean = sum.map(|s| s / cover.max(1.0));
        let (ox, oy) = ((n % COLS) as usize * W, (n / COLS) as usize * H);
        for y in 0..H {
            for x in 0..W {
                let p = c.px[y * W + x];
                // `lay` mixed from black: take that out again.
                let rgb = if p[3] > 0.01 {
                    [p[0] / p[3], p[1] / p[3], p[2] / p[3]].map(|v| v.min(1.0))
                } else {
                    mean
                };
                level[(oy + y) * w + ox + x] = [rgb[0], rgb[1], rgb[2], p[3]];
            }
        }
    }
    let over = |px: &[[f32; 4]], k: f32| {
        px.iter().filter(|p| p[3] * k > 0.5).count() as f32 / px.len() as f32
    };
    let want = over(&level, 1.0);
    let mut data = Vec::new();
    let (mut lw, mut lh) = (w, h);
    for m in 0..MIPS {
        let mut k = 1.0;
        if m > 0 {
            let (nw, nh) = (lw / 2, lh / 2);
            let mut next = vec![[0.0f32; 4]; nw * nh];
            for y in 0..nh {
                for x in 0..nw {
                    let four = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .map(|(dx, dy)| level[(2 * y + dy) * lw + 2 * x + dx]);
                    let a: f32 = four.iter().map(|p| p[3]).sum();
                    let o = &mut next[y * nw + x];
                    for i in 0..3 {
                        // By cover, so the empty texels' colour stays out.
                        o[i] = four.iter().map(|p| p[i] * (p[3] + 1e-3)).sum::<f32>() / (a + 4e-3);
                    }
                    o[3] = a * 0.25;
                }
            }
            (level, lw, lh) = (next, nw, nh);
            let (mut lo, mut hi) = (1.0f32, 6.0f32);
            for _ in 0..12 {
                k = (lo + hi) * 0.5;
                if over(&level, k) < want {
                    lo = k;
                } else {
                    hi = k;
                }
            }
        }
        for p in &level {
            let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            data.extend_from_slice(&[b(p[0]), b(p[1]), b(p[2]), b(p[3] * k)]);
        }
    }
    let mut img = Image::new_uninit(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_descriptor.mip_level_count = MIPS;
    img.data = Some(data);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    img
}
