//! Add one component and a plain box looks like it has stood outside.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_weathered::{Weathered, WeatheredPlugin};
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, WeatheredPlugin))
//!         .add_systems(Startup, wall)
//!         .run();
//! }
//!
//! fn wall(
//!     mut commands: Commands,
//!     mut meshes: ResMut<Assets<Mesh>>,
//!     mut materials: ResMut<Assets<StandardMaterial>>,
//! ) {
//!     commands.spawn((
//!         Mesh3d(meshes.add(Cuboid::new(4.0, 2.5, 0.4))),
//!         MeshMaterial3d(materials.add(Color::srgb(0.55, 0.54, 0.51))),
//!         Transform::from_xyz(0.0, 1.25, 0.0),
//!         Weathered::concrete(),
//!     ));
//! }
//! ```
//!
//! It is `StandardMaterial` with a fragment shader on top: the colour, the
//! textures, the lights and the shadows are the ones you already have. It
//! binds one uniform and no texture, so WebGL2 draws what the desktop does.
//!
//! From the shader the arena game oneshot wears on its walls.

use std::collections::HashMap;

use bevy::asset::{embedded_asset, AssetEventSystems};
use bevy::mesh::{MeshTag, VertexAttributeValues};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

/// Adds [`Weathered`] and [`WeatheredScene`]. After `DefaultPlugins`.
pub struct WeatheredPlugin;

impl Plugin for WeatheredPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "weathered.wesl");
        app.add_plugins(MaterialPlugin::<WeatheredMaterial>::default())
            .init_resource::<Made>()
            .add_systems(
                PostUpdate,
                (inherit, undress, dress, follow_base)
                    .chain()
                    .before(AssetEventSystems),
            );
    }
}

/// The material a weathered thing wears. [`Weathered`] makes it for you.
pub type WeatheredMaterial = ExtendedMaterial<StandardMaterial, WeatherExtension>;

/// What a thing is made of in pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Courses {
    /// One block, board or panel, metres.
    pub length: f32,
    pub height: f32,
    /// The joint between two, metres across.
    pub joint: f32,
    /// What a joint multiplies the colour by.
    pub joint_tint: [f32; 3],
    /// How far each row is shifted on the last, as a share of a length: 0.5
    /// for bricks, 0 for panels.
    pub shift: f32,
    /// How far one piece's brightness strays from the next's, 0–1.
    pub stray: f32,
    /// The four holes a concrete panel's formwork leaves.
    pub holes: bool,
    /// Wood grain along each piece. 0 is none, 2 is plain to see.
    pub grain: f32,
}

/// What shape wears at its edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Edges {
    /// A box if the mesh is one; anything else wears nowhere.
    #[default]
    Auto,
    Box,
    /// An upright cylinder: its rim wears, and its courses go round.
    Cylinder,
    None,
}

/// Weathers the mesh it is on. Start from a preset and change what you like;
/// changing it while the game runs works too.
///
/// The colour is your `StandardMaterial`'s. Strengths run from 0, none.
/// Tints multiply what is under them.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Weathered {
    /// How far blotches swing the brightness, 0–0.25 or so.
    pub mottle: f32,
    /// How far one thing's brightness strays from the next's.
    pub stray: f32,
    /// Stains running down the sides, and what they multiply by.
    pub streaks: f32,
    pub streak_tint: [f32; 3],
    /// Dirt rising from the foot, how far up (metres) and what it
    /// multiplies by.
    pub grime: f32,
    pub grime_height: f32,
    pub grime_tint: [f32; 3],
    /// Where the ground is, world y. `None` is the thing's own foot, which
    /// is right unless it is stacked on another.
    pub ground: Option<f32>,
    /// Worn edges: how much, how wide (metres), how much lighter (a
    /// multiplier) and how much rougher.
    pub wear: f32,
    pub wear_width: f32,
    pub wear_lift: f32,
    pub wear_rough: f32,
    /// What shows where the coat is gone, linear: a painted crate's steel.
    /// `None` is the colour itself, lighter.
    pub wear_to: Option<[f32; 3]>,
    /// What settles on top, 0–1 (1 covers), and its linear colour.
    pub dust: f32,
    pub dust_color: [f32; 3],
    /// How deep the joints, chips and grit are shaded. 1 as made, 0 flat;
    /// past 1 the surface is lumpy, like rock.
    pub relief: f32,
    pub courses: Option<Courses>,
    pub edges: Edges,
    /// Draws everything this much larger than life, for a game that is not
    /// in metres.
    pub scale: f32,
    /// It moves: stain it in its own frame, or the stains would swim.
    pub moving: bool,
}

/// What runs down a wall, and what splashes up it.
const STAIN: [f32; 3] = [0.4, 0.38, 0.34];
const GRIME: [f32; 3] = [0.24, 0.2, 0.15];
const RUST: [f32; 3] = [0.62, 0.3, 0.14];
const VARNISH: [f32; 3] = [0.5, 0.4, 0.33];
const DUST: [f32; 3] = [0.3, 0.28, 0.25];

impl Default for Weathered {
    fn default() -> Self {
        Self::concrete()
    }
}

impl Weathered {
    /// A plain cast wall. Also a good start for plaster.
    pub const fn concrete() -> Self {
        Self {
            mottle: 0.16,
            stray: 0.08,
            streaks: 0.85,
            streak_tint: STAIN,
            grime: 0.9,
            grime_height: 1.0,
            grime_tint: GRIME,
            ground: None,
            wear: 0.6,
            wear_width: 0.07,
            wear_lift: 1.28,
            wear_rough: 0.1,
            wear_to: None,
            dust: 0.35,
            dust_color: DUST,
            relief: 1.0,
            courses: None,
            edges: Edges::Auto,
            scale: 1.0,
            moving: false,
        }
    }

    /// Concrete poured in big panels, with the holes its formwork left.
    pub const fn panels() -> Self {
        Self {
            courses: Some(Courses {
                length: 2.4,
                height: 1.2,
                joint: 0.03,
                joint_tint: [0.58, 0.58, 0.58],
                shift: 0.0,
                stray: 0.11,
                holes: true,
                grain: 0.0,
            }),
            ..Self::concrete()
        }
    }

    /// Cut stone in courses.
    pub const fn stone() -> Self {
        Self {
            mottle: 0.14,
            streaks: 0.6,
            wear: 0.5,
            wear_width: 0.05,
            wear_lift: 1.22,
            courses: Some(Courses {
                length: 1.0,
                height: 0.5,
                joint: 0.028,
                joint_tint: [0.55, 0.55, 0.55],
                shift: 0.5,
                stray: 0.14,
                holes: false,
                grain: 0.0,
            }),
            ..Self::concrete()
        }
    }

    /// Bricks. Give it a brick's colour; the mortar is made paler.
    pub const fn bricks() -> Self {
        Self {
            mottle: 0.14,
            streaks: 0.5,
            wear: 0.35,
            wear_width: 0.03,
            wear_lift: 1.3,
            courses: Some(Courses {
                length: 0.25,
                height: 0.085,
                joint: 0.014,
                joint_tint: [1.25, 1.9, 2.1],
                shift: 0.5,
                stray: 0.25,
                holes: false,
                grain: 0.0,
            }),
            ..Self::concrete()
        }
    }

    /// Boards laid along, for wood.
    pub const fn planks() -> Self {
        Self {
            mottle: 0.2,
            streaks: 0.45,
            wear: 0.5,
            wear_width: 0.03,
            wear_lift: 1.45,
            courses: Some(Courses {
                length: 2.2,
                height: 0.2,
                joint: 0.012,
                joint_tint: [0.3, 0.28, 0.26],
                shift: 0.37,
                stray: 0.2,
                holes: false,
                grain: 1.6,
            }),
            ..Self::concrete()
        }
    }

    /// Bare steel, rust running down it, its corners rubbed bright.
    pub const fn metal() -> Self {
        Self {
            mottle: 0.12,
            stray: 0.06,
            streaks: 0.7,
            streak_tint: RUST,
            grime: 0.45,
            wear: 0.7,
            wear_width: 0.04,
            wear_lift: 1.35,
            wear_rough: -0.15,
            dust: 0.25,
            relief: 0.5,
            ..Self::concrete()
        }
    }

    /// A painted thing: a crate, a machine, a container.
    pub const fn paint() -> Self {
        Self {
            mottle: 0.13,
            streaks: 0.5,
            grime: 0.85,
            wear: 0.9,
            wear_width: 0.025,
            wear_rough: -0.1,
            wear_to: Some([0.17, 0.16, 0.15]),
            dust: 0.25,
            relief: 0.5,
            ..Self::concrete()
        }
    }

    /// A shipping container, or any ribbed sheet: paint over ribs that run up.
    pub const fn container() -> Self {
        Self {
            streaks: 0.65,
            streak_tint: RUST,
            courses: Some(Courses {
                length: 0.28,
                // Taller than anything: ribs, not blocks.
                height: 1000.0,
                joint: 0.08,
                joint_tint: [0.72, 0.72, 0.72],
                shift: 0.0,
                stray: 0.03,
                holes: false,
                grain: 0.0,
            }),
            relief: 1.0,
            ..Self::paint()
        }
    }

    /// Rock: broad stains, sand on its ledges.
    pub const fn rock() -> Self {
        Self {
            mottle: 0.22,
            stray: 0.1,
            streaks: 0.75,
            streak_tint: VARNISH,
            grime: 0.35,
            wear: 0.5,
            wear_width: 0.09,
            wear_lift: 1.22,
            wear_rough: 0.05,
            dust: 0.45,
            relief: 2.2,
            ..Self::concrete()
        }
    }

    /// All of it times `k`: 0 is as good as new, 2 is a ruin.
    pub const fn amount(mut self, k: f32) -> Self {
        self.mottle *= k;
        self.streaks *= k;
        self.grime *= k;
        self.wear *= k;
        self.dust *= k;
        self
    }

    /// Snow on top.
    pub const fn snowy(mut self) -> Self {
        self.dust = 1.0;
        self.dust_color = [0.8, 0.82, 0.86];
        self.grime_tint = [0.42, 0.46, 0.52];
        self
    }

    /// Sand, ash, moss: `amount` of this linear colour on top.
    pub const fn dusted(mut self, amount: f32, color: [f32; 3]) -> Self {
        self.dust = amount;
        self.dust_color = color;
        self
    }

    /// For what moves: a crate that is pushed, a lift, a vehicle.
    pub const fn moving(mut self) -> Self {
        self.moving = true;
        self
    }

    /// For a box standing on another: where the ground really is, world y.
    pub const fn ground(mut self, y: f32) -> Self {
        self.ground = Some(y);
        self
    }

    /// Everything `k` times larger.
    pub const fn scaled(mut self, k: f32) -> Self {
        self.scale = k;
        self
    }

    pub const fn edges(mut self, edges: Edges) -> Self {
        self.edges = edges;
        self
    }

    fn uniform(&self, body: Body) -> WeatherUniform {
        let v = |c: [f32; 3], w: f32| Vec4::new(c[0], c[1], c[2], w);
        let on = |b: bool| if b { 1.0 } else { 0.0 };
        let shape = match self.edges {
            Edges::Auto => on(body.boxy),
            Edges::Box => 1.0,
            Edges::Cylinder => 2.0,
            Edges::None => 0.0,
        };
        let (course, joint, holes) = self.courses.map_or((Vec4::ZERO, Vec4::ONE, 0.0), |c| {
            (
                Vec4::new(
                    c.length.max(0.01),
                    c.height.max(0.01),
                    c.joint * 0.5,
                    c.shift,
                ),
                v(c.joint_tint, c.stray),
                if c.holes { 1.0 } else { -c.grain.max(0.0) },
            )
        });
        WeatherUniform {
            value: Vec4::new(self.mottle, self.stray, self.relief, self.scale.max(1e-4)),
            streak: v(self.streak_tint, self.streaks),
            grime: v(self.grime_tint, self.grime),
            foot: Vec4::new(
                self.grime_height,
                self.ground.unwrap_or(0.0),
                on(self.ground.is_some()),
                holes,
            ),
            wear: Vec4::new(
                self.wear.clamp(0.0, 1.0),
                self.wear_width,
                self.wear_lift,
                self.wear_rough,
            ),
            bare: self.wear_to.map_or(Vec4::ZERO, |c| v(c, 1.0)),
            dust: v(self.dust_color, self.dust.clamp(0.0, 1.0)),
            centre: body.centre.extend(shape),
            half: body.half.extend(on(self.moving)),
            course,
            joint,
        }
    }
}

/// Weathers every mesh under it: put it where you put a glTF's scene. A mesh
/// with a [`Weathered`] of its own keeps it.
#[derive(Component, Clone, Copy, Debug)]
pub struct WeatheredScene(pub Weathered);

/// The shader's half of [`WeatheredMaterial`].
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct WeatherExtension {
    #[uniform(100)]
    weather: WeatherUniform,
}

#[derive(ShaderType, Clone, Copy, Debug)]
struct WeatherUniform {
    value: Vec4,
    streak: Vec4,
    grime: Vec4,
    foot: Vec4,
    wear: Vec4,
    bare: Vec4,
    dust: Vec4,
    centre: Vec4,
    half: Vec4,
    course: Vec4,
    joint: Vec4,
}

impl WeatherUniform {
    fn bits(&self) -> [u32; 44] {
        let all = [
            self.value,
            self.streak,
            self.grime,
            self.foot,
            self.wear,
            self.bare,
            self.dust,
            self.centre,
            self.half,
            self.course,
            self.joint,
        ];
        let mut out = [0; 44];
        for (o, f) in out.iter_mut().zip(all.iter().flat_map(|v| v.to_array())) {
            *o = f.to_bits();
        }
        out
    }
}

const SHADER: &str = "embedded://bevy_weathered/weathered.wesl";

impl MaterialExtension for WeatherExtension {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// How big a mesh is, and whether it is a box.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    centre: Vec3,
    half: Vec3,
    boxy: bool,
}

impl Body {
    /// `None` for a mesh whose points can't be read: it has none, or it was
    /// loaded for the GPU alone.
    fn of(mesh: &Mesh) -> Option<Body> {
        let Ok(VertexAttributeValues::Float32x3(pos)) =
            mesh.try_attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return None;
        };
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for p in pos {
            lo = lo.min(Vec3::from(*p));
            hi = hi.max(Vec3::from(*p));
        }
        if pos.is_empty() || !lo.is_finite() || !hi.is_finite() {
            return None;
        }
        let (centre, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        let near = half.max_element() * 1e-3;
        // A box is a mesh with a point at each corner and none elsewhere.
        let mut corners = 0u8;
        let boxy = half.min_element() > near
            && pos.iter().all(|p| {
                let d = Vec3::from(*p) - centre;
                corners |= 1
                    << (usize::from(d.x > 0.0)
                        | usize::from(d.y > 0.0) << 1
                        | usize::from(d.z > 0.0) << 2);
                (d.abs() - half).abs().max_element() <= near
            })
            && corners == 0xff;
        Some(Body { centre, half, boxy })
    }
}

/// What a dressed thing wore before.
#[derive(Component)]
struct Dressed {
    base: Handle<StandardMaterial>,
}

/// The materials made so far, so a hundred crates share one. Ids, not
/// handles: one nothing wears any more is let go.
#[derive(Resource, Default)]
struct Made(HashMap<(AssetId<StandardMaterial>, [u32; 44]), AssetId<WeatheredMaterial>>);

/// Hand a [`WeatheredScene`]'s weather to the meshes under it, as they come.
fn inherit(
    mut commands: Commands,
    fresh: Query<
        Entity,
        (
            Added<MeshMaterial3d<StandardMaterial>>,
            Without<Weathered>,
            Without<Dressed>,
        ),
    >,
    bare: Query<(), (With<MeshMaterial3d<StandardMaterial>>, Without<Weathered>)>,
    parents: Query<&ChildOf>,
    scenes: Query<&WeatheredScene>,
    new_scenes: Query<(Entity, &WeatheredScene), Added<WeatheredScene>>,
    children: Query<&Children>,
) {
    for e in &fresh {
        if let Some(s) = std::iter::once(e)
            .chain(parents.iter_ancestors(e))
            .find_map(|a| scenes.get(a).ok())
        {
            commands.entity(e).insert(s.0);
        }
    }
    for (root, s) in &new_scenes {
        for e in std::iter::once(root).chain(children.iter_descendants(root)) {
            if bare.contains(e) && !fresh.contains(e) {
                commands.entity(e).insert(s.0);
            }
        }
    }
}

/// Give back the plain material when [`Weathered`] is taken off.
fn undress(
    mut commands: Commands,
    mut gone: RemovedComponents<Weathered>,
    q: Query<&Dressed, Without<Weathered>>,
) {
    for e in gone.read() {
        if let Ok(d) = q.get(e) {
            commands
                .entity(e)
                .remove::<(Dressed, MeshMaterial3d<WeatheredMaterial>)>()
                .insert(MeshMaterial3d(d.base.clone()));
        }
    }
}

type Undressed = Or<(
    Without<Dressed>,
    Changed<Weathered>,
    Changed<Mesh3d>,
    // Given a new plain material since.
    With<MeshMaterial3d<StandardMaterial>>,
)>;

/// Swap the plain material of each [`Weathered`] thing for the weathered one,
/// once its mesh and its material have loaded.
fn dress(
    mut commands: Commands,
    mut made: ResMut<Made>,
    q: Query<
        (
            Entity,
            &Weathered,
            &Mesh3d,
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&Dressed>,
            &GlobalTransform,
            Has<MeshTag>,
        ),
        Undressed,
    >,
    meshes: Res<Assets<Mesh>>,
    plain: Res<Assets<StandardMaterial>>,
    mut weathered: ResMut<Assets<WeatheredMaterial>>,
) {
    for (e, w, mesh, now, was, gt, tagged) in &q {
        let Some(base) = now.map(|m| &m.0).or(was.map(|d| &d.base)) else {
            continue;
        };
        let (Some(mesh), Some(material)) = (meshes.get(&mesh.0), plain.get(base)) else {
            continue;
        };
        let body = Body::of(mesh).unwrap_or(Body {
            centre: Vec3::ZERO,
            half: Vec3::splat(0.5),
            boxy: false,
        });
        let weather = w.uniform(body);
        let key = (base.id(), weather.bits());
        let handle = made
            .0
            .get(&key)
            .and_then(|id| weathered.get_strong_handle(*id))
            .unwrap_or_else(|| {
                weathered.add(ExtendedMaterial {
                    base: material.clone(),
                    extension: WeatherExtension { weather },
                })
            });
        made.0.insert(key, handle.id());
        // A look that is changed every frame leaves a trail of them.
        if made.0.len() > 2 * weathered.len() + 64 {
            made.0.retain(|_, m| weathered.contains(*m));
        }
        let mut e = commands.entity(e);
        e.remove::<MeshMaterial3d<StandardMaterial>>()
            .insert((MeshMaterial3d(handle), Dressed { base: base.clone() }));
        if !tagged {
            e.insert(MeshTag::new(tag(gt.translation())));
        }
    }
}

/// A number of its own for each thing, from where it first stood, so every
/// player sees the same one.
fn tag(at: Vec3) -> u32 {
    let q = |v: f32| (v * 100.0).round() as i32 as u32;
    let mut h = q(at.x).wrapping_mul(73_856_093)
        ^ q(at.y).wrapping_mul(19_349_663)
        ^ q(at.z).wrapping_mul(83_492_791);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h ^ (h >> 15)
}

/// Carry a change to the plain material over to what was made from it, and
/// forget what nothing wears.
fn follow_base(
    mut events: MessageReader<AssetEvent<StandardMaterial>>,
    plain: Res<Assets<StandardMaterial>>,
    mut made: ResMut<Made>,
    mut weathered: ResMut<Assets<WeatheredMaterial>>,
) {
    for e in events.read() {
        let AssetEvent::Modified { id } = e else {
            continue;
        };
        let Some(base) = plain.get(*id) else { continue };
        made.0.retain(|_, m| weathered.contains(*m));
        for (_, m) in made.0.iter().filter(|((b, _), _)| b == id) {
            if let Some(mut m) = weathered.get_mut(*m) {
                m.base = base.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_known_from_what_is_not() {
        let b = Body::of(&Cuboid::new(4.0, 2.0, 1.0).into()).unwrap();
        assert!(b.boxy);
        assert_eq!(b.half, Vec3::new(2.0, 1.0, 0.5));
        assert!(!Body::of(&Sphere::new(1.0).into()).unwrap().boxy);
        assert!(!Body::of(&Cylinder::new(1.0, 2.0).into()).unwrap().boxy);
        assert!(!Body::of(&Plane3d::default().into()).unwrap().boxy);
    }
}
