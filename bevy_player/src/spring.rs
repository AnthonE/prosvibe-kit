//! Springs and smooth noise, from oneshot's camera.

use std::f32::consts::TAU;

/// A spring at rest at 0, moved on by `h` seconds exactly, so that it swings
/// the same at every frame rate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub fn step(&mut self, hz: f32, damp: f32, h: f32) {
        let w = TAU * hz;
        let wd = w * (1.0 - damp * damp).sqrt();
        let e = (-damp * w * h).exp();
        let (sn, cs) = (wd * h).sin_cos();
        let a = self.x;
        let b = (self.v + damp * w * a) / wd;
        let pos = a * cs + b * sn;
        self.x = e * pos;
        self.v = e * (-damp * w * pos + wd * (b * cs - a * sn));
    }

    /// The same toward `to`.
    pub fn step_to(&mut self, to: f32, hz: f32, damp: f32, h: f32) {
        self.x -= to;
        self.step(hz, damp, h);
        self.x += to;
    }

    /// Kick it so that it goes about `far` before it comes back.
    pub fn kick(&mut self, far: f32, hz: f32, damp: f32) {
        let w = TAU * hz;
        let wd = w * (1.0 - damp * damp).sqrt();
        let tp = ((1.0 - damp * damp).sqrt() / damp).atan() / wd;
        let peak = (-damp * w * tp).exp() * (wd * tp).sin() / wd;
        self.v += far / peak;
    }
}

/// How much of the way to go in `h` seconds, at `rate` a second.
pub(crate) fn ease(rate: f32, h: f32) -> f32 {
    1.0 - (-rate * h).exp()
}

/// Smooth noise, −1 to 1.
pub(crate) fn noise(t: f32, seed: u32) -> f32 {
    value(t, seed) * 0.7 + value(t * 2.17 + 13.1, seed ^ 0x5bd1) * 0.3
}

fn value(t: f32, seed: u32) -> f32 {
    let i = t.floor();
    let f = t - i;
    let (a, b) = (hash(i as i32, seed), hash(i as i32 + 1, seed));
    a + (b - a) * (f * f * (3.0 - 2.0 * f))
}

fn hash(i: i32, seed: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x27d4_eb2d) ^ seed.wrapping_mul(0x1656_67b1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^= x >> 16;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kick_goes_as_far_as_asked_at_any_frame_rate() {
        for fps in [24.0, 60.0, 240.0] {
            let mut s = Spring::default();
            s.kick(0.1, 3.2, 0.55);
            let mut top: f32 = 0.0;
            for _ in 0..(fps * 3.0) as usize {
                s.step(3.2, 0.55, 1.0 / fps);
                top = top.max(s.x);
            }
            assert!((0.085..0.101).contains(&top), "{fps}: {top}");
            assert!(s.x.abs() < 1e-3);
        }
    }
}
