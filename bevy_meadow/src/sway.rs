//! What moves the grass: the wind, a blast, and whatever treads on it. All of
//! it goes to the shader in two small textures, written in place, so no
//! material ever changes.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    Extent3d, TexelCopyBufferLayout, TextureDimension, TextureFormat,
};
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::{eye, sheet, Cams, MeadowSet};

/// Texels a side of the footprints' window, and what one covers, metres.
const N: usize = 128;
const TEXEL_M: f32 = 0.25;
const WINDOW_M: f32 = N as f32 * TEXEL_M;
/// How fast a thing presses what it stands on, whole presses a second.
const PRESS: f32 = 2.5;
/// Seconds the grass takes to follow a change of wind.
const EASE_S: f32 = 2.0;
const SHOCK_S: f32 = 2.5;
/// The shader's clock wraps here, seconds: a sine of a large number is rough.
const WRAP_S: f64 = 4096.0;
const FLOATS: usize = 16;

/// The wind over every meadow.
#[derive(Resource, Clone, Debug)]
pub struct Wind {
    /// The way it blows, over the ground (x and z).
    pub direction: Vec2,
    /// 0 is a still day, 1 a gale.
    pub strength: f32,
    /// How long a trodden trail takes to stand up again, seconds.
    pub recovery: f32,
    /// Its own: see [`blast`](Self::blast). Left to `..default()`.
    #[doc(hidden)]
    pub blast: Option<(Vec2, f32)>,
}

impl Default for Wind {
    fn default() -> Self {
        Self {
            direction: Vec2::new(0.8, 0.6),
            strength: 0.4,
            recovery: 20.0,
            blast: None,
        }
    }
}

impl Wind {
    /// An explosion at `at`: a ring runs out through the grass. 1 is a
    /// grenade. The last one is the one that shows.
    pub fn blast(&mut self, at: Vec3, power: f32) {
        if at.is_finite() && power.is_finite() {
            self.blast = Some((at.xz(), power.max(0.0)));
        }
    }
}

/// Whatever has this flattens the grass it is over: a player, a wheel. Take
/// it off while it is in the air.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct Treads {
    /// Metres.
    pub radius: f32,
}

impl Default for Treads {
    fn default() -> Self {
        Self { radius: 0.5 }
    }
}

#[derive(Resource)]
pub(crate) struct Textures {
    pub state: Handle<Image>,
    pub trodden: Handle<Image>,
    pub blades: Handle<Image>,
}

/// The footprints: how flat each texel is, anchored to the world and wrapping,
/// so the window follows the camera without a texel being copied.
#[derive(Resource)]
struct Trail {
    px: Vec<f32>,
    /// The world column (row) each texel column (row) holds now.
    cols: Vec<i32>,
    rows: Vec<i32>,
    origin: IVec2,
    /// Something in it is pressed.
    lit: bool,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            px: vec![0.0; N * N],
            cols: vec![i32::MIN; N],
            rows: vec![i32::MIN; N],
            origin: IVec2::ZERO,
            lit: false,
        }
    }
}

impl Trail {
    /// Move the window to `centre`, clearing what came into it.
    fn recentre(&mut self, centre: Vec2) {
        let n = N as i32;
        self.origin = (centre / TEXEL_M).floor().as_ivec2() - n / 2;
        for i in 0..N {
            let holds = |o: i32| o + (i as i32 - o).rem_euclid(n);
            let (col, row) = (holds(self.origin.x), holds(self.origin.y));
            if self.cols[i] != col {
                self.cols[i] = col;
                for r in 0..N {
                    self.px[r * N + i] = 0.0;
                }
            }
            if self.rows[i] != row {
                self.rows[i] = row;
                self.px[i * N..(i + 1) * N].fill(0.0);
            }
        }
    }

    fn recover(&mut self, by: f32) {
        if self.lit {
            self.lit = false;
            for v in &mut self.px {
                *v = (*v - by).max(0.0);
                self.lit |= *v > 0.0;
            }
        }
    }

    fn press(&mut self, at: Vec2, r: f32, by: f32) {
        let n = N as i32;
        let lo = ((at - r) / TEXEL_M).floor().as_ivec2().max(self.origin);
        let hi = ((at + r) / TEXEL_M)
            .floor()
            .as_ivec2()
            .min(self.origin + n - 1);
        for z in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let mid = (Vec2::new(x as f32, z as f32) + 0.5) * TEXEL_M;
                let fall = 1.0 - mid.distance(at) / r.max(1e-3);
                if fall > 0.0 {
                    let v = &mut self.px[z.rem_euclid(n) as usize * N + x.rem_euclid(n) as usize];
                    // Pressed flat in the middle, less toward the edge.
                    *v = (*v + by).min((fall * 3.0).min(1.0)).max(*v);
                    self.lit = true;
                }
            }
        }
    }

    fn middle(&self) -> Vec2 {
        (self.origin.as_vec2() + N as f32 * 0.5) * TEXEL_M
    }
}

/// This frame's texels, on their way to the render world.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
struct Upload {
    state: Handle<Image>,
    trodden: Handle<Image>,
    texels: [f32; FLOATS],
    /// `None` when nothing in it changed.
    trail: Option<std::sync::Arc<Vec<u8>>>,
}

pub(crate) fn plugin(app: &mut App) {
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let size = |w: usize, h: usize| Extent3d {
        width: w as u32,
        height: h as u32,
        depth_or_array_layers: 1,
    };
    let state = images.add(Image::new_fill(
        size(4, 1),
        TextureDimension::D2,
        &[0; 16],
        TextureFormat::Rgba32Float,
        RenderAssetUsages::RENDER_WORLD,
    ));
    let mut trodden = Image::new_fill(
        size(N, N),
        TextureDimension::D2,
        &[0],
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    trodden.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    let trodden = images.add(trodden);
    let blades = images.add(sheet::image());
    app.insert_resource(Upload {
        state: state.clone(),
        trodden: trodden.clone(),
        texels: [0.0; FLOATS],
        trail: None,
    })
    .insert_resource(Textures {
        state,
        trodden,
        blades,
    })
    .init_resource::<Wind>()
    .init_resource::<Trail>()
    .add_plugins(ExtractResourcePlugin::<Upload>::default())
    .add_systems(
        PostUpdate,
        blow.in_set(MeadowSet).after(TransformSystems::Propagate),
    );
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(Render, write.in_set(RenderSystems::PrepareResources));
    }
}

fn blow(
    time: Res<Time>,
    cams: Cams,
    treads: Query<(&Treads, &GlobalTransform)>,
    mut wind: ResMut<Wind>,
    mut trail: ResMut<Trail>,
    mut up: ResMut<Upload>,
    mut felt: Local<Option<(Vec2, f32)>>,
    mut shock: Local<Option<(Vec2, f32, f64)>>,
) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs_f64();
    // Eased, so a change of wind is not a jump.
    let want = (
        wind.direction.normalize_or(Vec2::X),
        wind.strength.clamp(0.0, 1.5),
    );
    let (way, strength) = felt.get_or_insert(want);
    let k = (dt / EASE_S).min(1.0);
    *way = (*way + (want.0 - *way) * k).normalize_or(want.0);
    *strength += (want.1 - *strength) * k;
    if let Some((at, power)) = wind.bypass_change_detection().blast.take() {
        *shock = Some((at, power, now));
    }

    if let Some(eye) = eye(&cams).filter(|e| e.is_finite()) {
        trail.recentre(eye.xz());
    }
    let was = trail.lit;
    trail.recover(dt / wind.recovery.max(0.01));
    for (t, at) in &treads {
        let at = at.translation().xz();
        if at.is_finite() && t.radius > 0.0 {
            trail.press(at, t.radius.min(WINDOW_M * 0.5), PRESS * 4.0 * dt);
        }
    }

    let middle = trail.middle();
    let blast = match *shock {
        Some((at, power, then)) if now - then < f64::from(SHOCK_S) => {
            [at.x, at.y, power * 4.0, (now - then) as f32]
        }
        _ => [0.0; 4],
    };
    let texels = [
        [way.x, way.y, 0.15 + 0.85 * *strength, (now % WRAP_S) as f32],
        [middle.x, middle.y, WINDOW_M, dt],
        blast,
        [0.0; 4],
    ];
    up.texels.copy_from_slice(texels.as_flattened());
    up.trail = (was || trail.lit).then(|| {
        let px = trail.px.iter().map(|v| (v * 255.0 + 0.5) as u8).collect();
        std::sync::Arc::new(px)
    });
}

/// Into the textures the materials already hold. Changing the `Image` assets
/// would make new ones, and the materials would go on reading the old.
fn write(up: Option<Res<Upload>>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>) {
    let Some(up) = up else { return };
    let put = |image: &Handle<Image>, bytes: &[u8], w: usize, h: usize| {
        if let Some(img) = images.get(image) {
            queue.write_texture(
                img.texture.as_image_copy(),
                bytes,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((bytes.len() / h) as u32),
                    rows_per_image: None,
                },
                Extent3d {
                    width: w as u32,
                    height: h as u32,
                    depth_or_array_layers: 1,
                },
            );
        }
    };
    let bytes: Vec<u8> = up.texels.iter().flat_map(|f| f.to_le_bytes()).collect();
    put(&up.state, &bytes, 4, 1);
    if let Some(px) = &up.trail {
        put(&up.trodden, px, N, N);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: &Trail, p: Vec2) -> f32 {
        let c = (p / TEXEL_M).floor().as_ivec2();
        t.px[c.y.rem_euclid(N as i32) as usize * N + c.x.rem_euclid(N as i32) as usize]
    }

    #[test]
    fn a_trail_stays_put_as_the_camera_moves_and_is_gone_when_it_comes_back() {
        let mut t = Trail::default();
        t.recentre(Vec2::ZERO);
        let p = Vec2::new(-3.0, 2.0);
        t.press(p, 0.5, 1.0);
        assert!(at(&t, p) > 0.9);
        t.recentre(Vec2::new(5.3, -4.1));
        assert!(at(&t, p) > 0.9);
        t.recentre(Vec2::new(500.0, 0.0));
        t.recentre(Vec2::ZERO);
        assert_eq!(at(&t, p), 0.0);
    }

    #[test]
    fn it_stands_up_again_and_then_nothing_is_sent() {
        let mut t = Trail::default();
        t.recentre(Vec2::ZERO);
        t.press(Vec2::ZERO, 1.0, 1.0);
        t.recover(0.5);
        assert!(t.lit);
        t.recover(0.6);
        assert!(!t.lit);
    }

    #[test]
    fn a_press_half_out_of_the_window_is_cut_there() {
        let mut t = Trail::default();
        t.recentre(Vec2::ZERO);
        t.press(Vec2::new(WINDOW_M * 0.5, 0.0), 2.0, 1.0);
        t.press(Vec2::new(WINDOW_M * 3.0, 0.0), 2.0, 1.0);
        // Nothing wrapped round to the other side.
        assert_eq!(at(&t, Vec2::new(-WINDOW_M * 0.5 + 0.5, 0.0)), 0.0);
    }
}
