//! Add one component to your ground and grass grows on it.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_meadow::{Meadow, MeadowPlugin, Treads};
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, MeadowPlugin))
//!         .add_systems(Startup, field)
//!         .run();
//! }
//!
//! fn field(
//!     mut commands: Commands,
//!     mut meshes: ResMut<Assets<Mesh>>,
//!     mut materials: ResMut<Assets<StandardMaterial>>,
//! ) {
//!     commands.spawn((
//!         Mesh3d(meshes.add(Plane3d::default().mesh().size(200.0, 200.0))),
//!         MeshMaterial3d(materials.add(Color::srgb(0.22, 0.25, 0.11))),
//!         Meadow::default(),
//!     ));
//!     // Whatever walks leaves a trail.
//!     commands.spawn((Transform::default(), Treads::default()));
//! }
//! ```
//!
//! The grass is cards in blocks around the camera, a mesh a block, grown as
//! it comes near and let go behind it. It sways in the vertex shader. There
//! is no compute shader and no texture to ship: the blades are drawn when the
//! app starts.
//!
//! From the grass the arena game oneshot grows on its maps.

mod field;
mod sheet;
mod sway;

use std::collections::HashMap;
use std::sync::Arc;

use bevy::asset::{embedded_asset, AssetEventSystems};
use bevy::camera::visibility::VisibilitySystems;
use bevy::light::NotShadowCaster;
use bevy::material::OpaqueRendererMethod;
use bevy::math::Affine3A;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use field::{block_of, Bare, Ground, Lot, BLOCK_M};
pub use sway::{Treads, Wind};

/// Adds [`Meadow`], [`NoGrass`], [`Treads`] and [`Wind`]. After
/// `DefaultPlugins`.
pub struct MeadowPlugin;

/// The set the grass grows and sways in, in `PostUpdate` after transforms.
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct MeadowSet;

impl Plugin for MeadowPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "meadow.wesl");
        app.add_plugins(MaterialPlugin::<MeadowMaterial>::default())
            .add_systems(
                PostUpdate,
                (read, clear, grow)
                    .chain()
                    .in_set(MeadowSet)
                    .after(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate)
                    .before(AssetEventSystems),
            );
        sway::plugin(app);
    }
}

/// Grass on the ground this is on: any mesh, flat or hilly. It grows on the
/// triangles that face up.
///
/// Change it while the game runs and the grass is grown again.
#[derive(Component, Clone)]
#[require(Transform, Visibility)]
pub struct Meadow {
    /// Tufts a square metre. Each is three cards.
    pub density: f32,
    /// A tuft's height, metres, give or take.
    pub height: f32,
    pub color: Color,
    /// The share of tufts that are dead, 0–1, and their colour.
    pub dry: f32,
    pub dry_color: Color,
    /// The share of tufts in flower, 0–1. They come in drifts.
    pub flowers: f32,
    /// How bare the thin patches are: 0 is a lawn, 1 has gaps in it.
    pub patchy: f32,
    /// The steepest ground it grows on, degrees.
    pub slope: f32,
    /// How far off it is drawn, metres. It thins out over the last third.
    pub distance: f32,
    /// Another number is another meadow.
    pub seed: u32,
    /// How thick it grows at a place, 0–1, from the place and the way the
    /// ground faces there: for paths, a shore, a snow line.
    /// [`Meadow::only_where`] sets it.
    pub only_where: Option<OnlyWhere>,
}

/// See [`Meadow::only_where`].
pub type OnlyWhere = Arc<dyn Fn(Vec3, Vec3) -> f32 + Send + Sync>;

impl Default for Meadow {
    fn default() -> Self {
        Self {
            density: 7.0,
            height: 0.4,
            color: Color::srgb(0.47, 0.59, 0.22),
            dry: 0.06,
            dry_color: Color::srgb(0.75, 0.66, 0.40),
            flowers: 0.05,
            patchy: 0.4,
            slope: 38.0,
            distance: 48.0,
            seed: 1,
            only_where: None,
        }
    }
}

impl Meadow {
    /// Short, thick and even, and nothing else in it.
    pub fn lawn() -> Self {
        Self {
            density: 16.0,
            height: 0.13,
            dry: 0.0,
            flowers: 0.0,
            patchy: 0.0,
            distance: 30.0,
            ..default()
        }
    }

    /// Tall, pale and mostly dead.
    pub fn savanna() -> Self {
        Self {
            density: 5.0,
            height: 0.75,
            color: Color::srgb(0.62, 0.58, 0.27),
            dry: 0.6,
            flowers: 0.0,
            patchy: 0.5,
            distance: 60.0,
            ..default()
        }
    }

    pub fn height(mut self, metres: f32) -> Self {
        self.height = metres;
        self
    }

    pub fn density(mut self, per_square_metre: f32) -> Self {
        self.density = per_square_metre;
        self
    }

    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = color.into();
        self
    }

    pub fn flowers(mut self, share: f32) -> Self {
        self.flowers = share;
        self
    }

    /// Grow it only where `f` says: 0 none, 1 in full, from a place in the
    /// world and the ground's normal there.
    ///
    /// ```
    /// # use bevy_meadow::Meadow;
    /// // None on a path two metres wide.
    /// Meadow::default().only_where(|at, _| if at.x.abs() < 1.0 { 0.0 } else { 1.0 });
    /// ```
    pub fn only_where(mut self, f: impl Fn(Vec3, Vec3) -> f32 + Send + Sync + 'static) -> Self {
        self.only_where = Some(Arc::new(f));
        self
    }
}

/// No grass grows here: put it on a house, a rock, a campfire. It clears the
/// ground round where the thing first stands, and gives it back when it goes.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct NoGrass {
    half: Vec2,
    round: bool,
}

impl NoGrass {
    /// Within `radius` metres.
    pub fn circle(radius: f32) -> Self {
        Self {
            half: Vec2::splat(radius),
            round: true,
        }
    }

    /// A box `x` by `z` metres, turned as the thing is.
    pub fn rect(x: f32, z: f32) -> Self {
        Self {
            half: Vec2::new(x, z) * 0.5,
            round: false,
        }
    }
}

/// Put this on the camera the grass is grown round. Without it that is the
/// first active [`Camera3d`].
#[derive(Component, Default, Clone, Copy, Debug)]
pub struct MeadowCamera;

/// The cameras, to find the one the grass is grown round.
type Cams<'w, 's> =
    Query<'w, 's, (&'static Camera, &'static GlobalTransform, Has<MeadowCamera>), With<Camera3d>>;

fn eye(cams: &Cams) -> Option<Vec3> {
    let active = || cams.iter().filter(|(c, _, _)| c.is_active);
    active()
        .find(|(_, _, marked)| *marked)
        .or_else(|| active().next())
        .map(|(_, at, _)| at.translation())
}

/// The material the grass wears.
pub type MeadowMaterial = ExtendedMaterial<StandardMaterial, MeadowExtension>;

/// The shader's half of [`MeadowMaterial`].
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct MeadowExtension {
    #[uniform(100)]
    params: Params,
    #[texture(101, sample_type = "float", filterable = false)]
    state: Handle<Image>,
    #[texture(102)]
    #[sampler(103)]
    trodden: Handle<Image>,
    #[texture(104)]
    #[sampler(105)]
    blades: Handle<Image>,
}

#[derive(ShaderType, Clone, Copy, Debug)]
struct Params {
    sway: Vec4,
    fade: Vec4,
}

const SHADER: &str = "embedded://bevy_meadow/meadow.wesl";

impl MaterialExtension for MeadowExtension {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn enable_oit() -> bool {
        false
    }
}

/// How much light comes through a blade from behind.
const THROUGH: f32 = 0.3;

fn material(m: &Meadow, lot: Lot, t: &sway::Textures) -> MeadowMaterial {
    // What goes through is taken from the lit side: give it back.
    let k = 1.0 / (1.0 - THROUGH);
    let (from, to) = lot.reach();
    let distance = m.distance.max(1.0);
    MeadowMaterial {
        base: StandardMaterial {
            base_color: LinearRgba::new(k, k, k, 1.0).into(),
            diffuse_transmission: THROUGH,
            perceptual_roughness: 0.9,
            reflectance: 0.2,
            alpha_mode: AlphaMode::AlphaToCoverage,
            double_sided: true,
            cull_mode: None,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        extension: MeadowExtension {
            params: Params {
                sway: Vec4::new(
                    0.15 * m.height,
                    m.height.max(0.01),
                    2.6 * (0.4 / m.height.max(0.05)).sqrt().clamp(0.5, 1.6),
                    0.03 * m.height,
                ),
                fade: Vec4::new(distance * from, distance * to, 0.0, 0.0),
            },
            state: t.state.clone(),
            trodden: t.trodden.clone(),
            blades: t.blades.clone(),
        },
    }
}

/// A [`Meadow`]'s ground as read, and the blocks grown on it.
#[derive(Component)]
struct Field {
    ground: Ground,
    /// Where the ground stood when it was read.
    at: Affine3A,
    /// One for each [`Lot`], by its number.
    materials: [Handle<MeadowMaterial>; 2],
    /// Grown blocks; `None` where nothing came up.
    blocks: HashMap<(IVec2, Lot), Option<Entity>>,
    /// Nothing has been grown yet: the first lot comes all at once.
    fresh: bool,
}

/// One block of a [`Field`].
#[derive(Component)]
struct Block;

/// Read each ground once its mesh has loaded, and again when it or its
/// [`Meadow`] changes.
fn read(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<Mesh>>,
    meshes: Res<Assets<Mesh>>,
    textures: Res<sway::Textures>,
    mut materials: ResMut<Assets<MeadowMaterial>>,
    grounds: Query<(
        Entity,
        Ref<Meadow>,
        Ref<Mesh3d>,
        &GlobalTransform,
        Option<&Field>,
    )>,
    mut gone: RemovedComponents<Meadow>,
    fields: Query<&Field>,
    mut waiting: Local<Vec<Entity>>,
) {
    let bury = |commands: &mut Commands, f: &Field| {
        for b in f.blocks.values().flatten() {
            commands.entity(*b).try_despawn();
        }
    };
    for e in gone.read() {
        if grounds.contains(e) {
            continue;
        }
        if let Ok(f) = fields.get(e) {
            bury(&mut commands, f);
            commands.entity(e).try_remove::<Field>();
        }
    }
    let edited: Vec<AssetId<Mesh>> = events
        .read()
        .filter_map(|e| match e {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    let mut still = Vec::new();
    for (e, m, mesh, at, old) in &grounds {
        let again = m.is_changed()
            || mesh.is_changed()
            || edited.contains(&mesh.0.id())
            || waiting.contains(&e);
        if !again {
            continue;
        }
        let Some(mesh) = meshes.get(&mesh.0) else {
            still.push(e);
            continue;
        };
        if let Some(old) = old {
            bury(&mut commands, old);
        }
        let at = at.affine();
        match Ground::read(mesh, &at) {
            Some(ground) => {
                commands.entity(e).try_insert(Field {
                    ground,
                    at,
                    materials: Lot::ALL.map(|l| materials.add(material(&m, l, &textures))),
                    blocks: HashMap::new(),
                    fresh: true,
                });
            }
            None => {
                warn!("bevy_meadow: no triangles to grow on in {e}: none face up, or its mesh was loaded for the GPU alone");
                commands.entity(e).try_remove::<Field>();
            }
        }
    }
    *waiting = still;
}

/// Where each [`NoGrass`] stands, and have what grew there grown again.
#[derive(Component, Clone, Copy)]
struct Cleared(Bare);

fn clear(
    mut commands: Commands,
    new: Query<(Entity, &NoGrass, &GlobalTransform, Option<&Cleared>), Changed<NoGrass>>,
    mut gone: RemovedComponents<NoGrass>,
    mut known: Local<HashMap<Entity, Bare>>,
    mut fields: Query<&mut Field>,
) {
    let mut touched: Vec<Bare> = Vec::new();
    for e in gone.read() {
        if !new.contains(e) {
            touched.extend(known.remove(&e));
            commands.entity(e).try_remove::<Cleared>();
        }
    }
    for (e, n, at, _) in &new {
        let way = at.right().xz().normalize_or(Vec2::X);
        let bare = Bare {
            at: at.translation().xz(),
            x: way,
            half: n.half,
            round: n.round,
        };
        touched.push(bare);
        touched.extend(known.insert(e, bare));
        commands.entity(e).try_insert(Cleared(bare));
    }
    for bare in touched {
        let (lo, hi) = bare.blocks();
        for mut f in &mut fields {
            f.blocks.retain(|(b, _), e| {
                let hit = b.cmpge(lo).all() && b.cmple(hi).all();
                if let (true, Some(e)) = (hit, *e) {
                    commands.entity(e).try_despawn();
                }
                !hit
            });
        }
    }
}

/// Blocks grown in a frame, once the first lot is up.
const A_FRAME: usize = 3;

/// Grow the blocks near the camera, the nearest first, and let go of those
/// behind it.
fn grow(
    mut commands: Commands,
    cams: Cams,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fields: Query<(Entity, &Meadow, &mut Field, &GlobalTransform)>,
    bare: Query<&Cleared>,
) {
    let Some(eye) = eye(&cams) else { return };
    let mut spots: Option<Vec<Bare>> = None;
    for (e, m, mut f, now) in &mut fields {
        // Where the camera is to the ground as it was read.
        let eye =
            f.at.transform_point3(now.affine().inverse().transform_point3(eye));
        if !eye.is_finite() {
            continue;
        }
        let eye = eye.xz();
        let off = |b: IVec2| {
            let lo = b.as_vec2() * BLOCK_M;
            (eye - eye.clamp(lo, lo + BLOCK_M)).length()
        };
        let far = |l: Lot| m.distance.max(1.0) * l.reach().1;
        let old: Vec<(IVec2, Lot)> = f
            .blocks
            .keys()
            .copied()
            .filter(|(b, l)| off(*b) > far(*l) + BLOCK_M * 0.5)
            .collect();
        for b in old {
            if let Some(Some(b)) = f.blocks.remove(&b) {
                commands.entity(b).try_despawn();
            }
        }
        let mut due: Vec<(f32, (IVec2, Lot))> = Vec::new();
        for l in Lot::ALL {
            let (lo, hi) = (block_of(eye - far(l)), block_of(eye + far(l)));
            for z in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let b = IVec2::new(x, z);
                    if off(b) < far(l) && !f.blocks.contains_key(&(b, l)) && f.ground.covers(b) {
                        due.push((off(b), (b, l)));
                    }
                }
            }
        }
        if due.is_empty() {
            continue;
        }
        due.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        if !f.fresh {
            due.truncate(A_FRAME);
        }
        f.fresh = false;
        let spots = spots.get_or_insert_with(|| bare.iter().map(|c| c.0).collect());
        let back = f.at.inverse();
        for (_, b) in due {
            let block = f.ground.grow(b.0, b.1, m, spots, &back).map(|mesh| {
                commands
                    .spawn((
                        Name::new("meadow"),
                        Block,
                        Mesh3d(meshes.add(mesh)),
                        MeshMaterial3d(f.materials[b.1 as usize].clone()),
                        NotShadowCaster,
                        // Right from its first frame.
                        *now,
                        ChildOf(e),
                    ))
                    .id()
            });
            f.blocks.insert(b, block);
        }
    }
}
