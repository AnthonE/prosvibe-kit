//! What stops a player: the triangles of every mesh marked [`Solid`], and
//! what can be asked of them.

use std::collections::HashMap;

use bevy::ecs::entity::EntityHashMap;
use bevy::mesh::{PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

/// The player can stand on this and not walk through it.
///
/// On something with a `Mesh3d` it is that mesh, and not what hangs on it: the
/// grass on a field, the lamp on a wall. On something with none, the root of a
/// scene (a glTF), it is every mesh under it. The mesh is the shape: its triangles, from either side. It
/// can move and turn, and carries whoever stands on it. For a simpler shape
/// than what is drawn, mark a hidden mesh instead.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Solid;

/// Inside something [`Solid`], but walked through: leaves, a curtain.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct NotSolid;

/// What something met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Where, and the way out of the surface there.
    pub at: Vec3,
    pub normal: Vec3,
    /// How far along, metres.
    pub distance: f32,
    pub entity: Entity,
}

pub(crate) type Tri = [Vec3; 3];

/// A box round some triangles, and a tree of them.
#[derive(Clone, Copy, Debug)]
struct Span {
    lo: Vec3,
    hi: Vec3,
    /// A leaf's triangles, `first..first + count`; a fork's two halves are the
    /// next span and the one at `first`, with a count of 0.
    first: u32,
    count: u32,
}

#[derive(Default, Debug)]
pub(crate) struct Shape {
    tris: Vec<Tri>,
    tree: Vec<Span>,
}

fn bounds(tris: &[Tri]) -> (Vec3, Vec3) {
    let mut lo = Vec3::MAX;
    let mut hi = Vec3::MIN;
    for p in tris.iter().flatten() {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    (lo, hi)
}

impl Shape {
    pub(crate) fn new(mut tris: Vec<Tri>) -> Self {
        // One with no area has no side to be on.
        tris.retain(|t| {
            t.iter().all(|p| p.is_finite()) && (t[1] - t[0]).cross(t[2] - t[0]).length() > 1e-9
        });
        let mut s = Self { tris, tree: vec![] };
        if !s.tris.is_empty() {
            s.split(0, s.tris.len());
        }
        s
    }

    fn split(&mut self, from: usize, to: usize) {
        let (lo, hi) = bounds(&self.tris[from..to]);
        let me = self.tree.len();
        self.tree.push(Span {
            lo,
            hi,
            first: from as u32,
            count: (to - from) as u32,
        });
        if to - from <= 6 {
            return;
        }
        let axis = (hi - lo).max_position();
        let mid = (from + to) / 2;
        let key = |t: &Tri| t[0][axis] + t[1][axis] + t[2][axis];
        self.tris[from..to].select_nth_unstable_by(mid - from, |a, b| key(a).total_cmp(&key(b)));
        self.split(from, mid);
        let right = self.tree.len() as u32;
        self.split(mid, to);
        self.tree[me].first = right;
        self.tree[me].count = 0;
    }

    fn near(&self, lo: Vec3, hi: Vec3, mut f: impl FnMut(&Tri)) {
        let mut stack = [0u32; 64];
        let mut n = usize::from(!self.tree.is_empty());
        while n > 0 {
            n -= 1;
            let i = stack[n] as usize;
            let s = self.tree[i];
            if s.lo.cmpgt(hi).any() || s.hi.cmplt(lo).any() {
                continue;
            }
            if s.count > 0 {
                for t in &self.tris[s.first as usize..(s.first + s.count) as usize] {
                    f(t);
                }
            } else {
                stack[n] = i as u32 + 1;
                stack[n + 1] = s.first;
                n += 2;
            }
        }
    }
}

/// An upright capsule, or a ball when it is no taller than it is wide.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pill {
    /// The middles of its bottom and top balls.
    pub a: Vec3,
    pub b: Vec3,
    pub r: f32,
}

impl Pill {
    /// Standing with its feet at `feet`.
    pub fn standing(feet: Vec3, r: f32, height: f32) -> Self {
        Self {
            a: feet + Vec3::Y * r,
            b: feet + Vec3::Y * (height - r).max(r),
            r,
        }
    }

    fn by(self, d: Vec3) -> Self {
        Self {
            a: self.a + d,
            b: self.b + d,
            ..self
        }
    }
}

/// The nearest point of a triangle to `p`.
fn on_tri(p: Vec3, [a, b, c]: &Tri) -> Vec3 {
    let (a, b, c) = (*a, *b, *c);
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let k = 1.0 / (va + vb + vc);
    a + ab * (vb * k) + ac * (vc * k)
}

/// The nearest points of two lines' pieces, on the first and on the second.
fn between(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (Vec3, Vec3) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    let (s, t);
    if a <= 1e-12 {
        s = 0.0;
        t = (f / e.max(1e-12)).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        let b = d1.dot(d2);
        let denom = a * e - b * b;
        let s0 = if denom > 1e-9 {
            ((b * f - c * e) / denom).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t0 = (b * s0 + f) / e.max(1e-12);
        if t0 < 0.0 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else if t0 > 1.0 {
            t = 1.0;
            s = ((b - c) / a).clamp(0.0, 1.0);
        } else {
            t = t0;
            s = s0;
        }
    }
    (p1 + d1 * s, p2 + d2 * t)
}

/// The nearest points of a pill's core and a triangle: on the core, on the
/// triangle. The same point when it is run through.
fn nearest(a: Vec3, b: Vec3, t: &Tri) -> (Vec3, Vec3) {
    let mut best = (a, on_tri(a, t));
    let mut far = best.0.distance_squared(best.1);
    if a != b {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        let (da, db) = (n.dot(a - t[0]), n.dot(b - t[0]));
        if da * db < 0.0 {
            let p = a + (b - a) * (da / (da - db));
            let inside = (0..3).all(|i| {
                let (u, v) = (t[i], t[(i + 1) % 3]);
                n.dot((v - u).cross(p - u)) >= 0.0
            });
            if inside {
                return (p, p);
            }
        }
        let mut offer = |on: (Vec3, Vec3)| {
            let d = on.0.distance_squared(on.1);
            if d < far {
                far = d;
                best = on;
            }
        };
        offer((b, on_tri(b, t)));
        for i in 0..3 {
            offer(between(a, b, t[i], t[(i + 1) % 3]));
        }
    }
    best
}

struct Kept {
    at: GlobalTransform,
    shape: Shape,
}

/// Everything [`Solid`], to ask things of: what a shot hits, whether there is
/// room, what is underfoot.
#[derive(Resource, Default)]
pub struct Solids {
    all: EntityHashMap<Kept>,
    /// Something is still on its way.
    loading: bool,
}

impl Solids {
    /// The first thing on a line from `from`, going `way`, within `reach`
    /// metres.
    pub fn ray(&self, from: Vec3, way: Dir3, reach: f32) -> Option<Hit> {
        let end = from + *way * reach;
        let (lo, hi) = (from.min(end), from.max(end));
        let mut best: Option<Hit> = None;
        for (entity, k) in &self.all {
            k.shape.near(lo, hi, |t| {
                let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
                let p = way.cross(e2);
                let det = e1.dot(p);
                if det.abs() < 1e-12 {
                    return;
                }
                let s = from - t[0];
                let u = s.dot(p) / det;
                let q = s.cross(e1);
                let v = way.dot(q) / det;
                let d = e2.dot(q) / det;
                // A hair over the edge, so that none slips between two.
                if u < -1e-5 || v < -1e-5 || u + v > 1.0 + 1e-5 || d < 0.0 {
                    return;
                }
                if d <= best.map_or(reach, |b| b.distance) {
                    let n = e1.cross(e2).normalize_or(Vec3::Y);
                    best = Some(Hit {
                        at: from + *way * d,
                        normal: if n.dot(*way) > 0.0 { -n } else { n },
                        distance: d,
                        entity: *entity,
                    });
                }
            });
        }
        best
    }

    /// The first thing a ball meets, going `way` from `from`.
    pub fn ball(&self, from: Vec3, radius: f32, way: Dir3, reach: f32) -> Option<Hit> {
        let p = Pill {
            a: from,
            b: from,
            r: radius,
        };
        self.sweep(p, *way * reach)
    }

    /// Whether a ball there touches anything.
    pub fn touches(&self, at: Vec3, radius: f32) -> bool {
        let p = Pill {
            a: at,
            b: at,
            r: radius,
        };
        self.deepest(p).is_some()
    }

    fn near(&self, lo: Vec3, hi: Vec3, mut f: impl FnMut(Entity, &Tri)) {
        for (e, k) in &self.all {
            k.shape.near(lo, hi, |t| f(*e, t));
        }
    }

    /// The first thing a pill meets, moved by `d`. What it is already
    /// touching stops it only if it goes further in.
    pub(crate) fn sweep(&self, p: Pill, d: Vec3) -> Option<Hit> {
        let long = d.length();
        if long < 1e-7 {
            return None;
        }
        let way = d / long;
        let r = Vec3::splat(p.r + 0.002);
        let lo = p.a.min(p.b).min(p.a + d).min(p.b + d) - r;
        let hi = p.a.max(p.b).max(p.a + d).max(p.b + d) + r;
        let mut best: Option<Hit> = None;
        self.near(lo, hi, |entity, t| {
            // The distance between two convex things, one moving straight, only
            // ever curves up: a step to where its slope meets nothing never
            // goes past the touch, and gets there in a few.
            let mut far = 0.0;
            for _ in 0..24 {
                if far >= best.map_or(long, |b| b.distance) {
                    return;
                }
                let on = way * far;
                let (c, q) = nearest(p.a + on, p.b + on, t);
                let gap = c.distance(q);
                let normal = if gap > 1e-6 {
                    (c - q) / gap
                } else {
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize();
                    if n.dot(way) > 0.0 {
                        -n
                    } else {
                        n
                    }
                };
                let closing = -way.dot(normal);
                if closing < 1e-4 {
                    return;
                }
                if gap - p.r < 5e-4 {
                    best = Some(Hit {
                        at: q,
                        normal,
                        distance: far,
                        entity,
                    });
                    return;
                }
                far += (gap - p.r) / closing;
            }
        });
        best
    }

    /// What a pill is in the deepest: how far in, and the way out.
    fn deepest(&self, p: Pill) -> Option<(f32, Vec3)> {
        let r = Vec3::splat(p.r);
        let mut best: Option<(f32, Vec3)> = None;
        self.near(p.a.min(p.b) - r, p.a.max(p.b) + r, |_, t| {
            let (c, q) = nearest(p.a, p.b, t);
            let gap = c.distance(q);
            let deep = p.r - gap;
            if deep > best.map_or(0.0, |b| b.0) {
                let n = if gap > 1e-6 {
                    (c - q) / gap
                } else {
                    // Run through: out the way its middle is.
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize();
                    if n.dot((p.a + p.b) * 0.5 - t[0]) < 0.0 {
                        -n
                    } else {
                        n
                    }
                };
                best = Some((deep, n));
            }
        });
        best
    }

    /// The way to move a pill so that it is in nothing.
    pub(crate) fn way_out(&self, p: Pill) -> Vec3 {
        let mut by = Vec3::ZERO;
        for _ in 0..8 {
            match self.deepest(p.by(by)) {
                Some((deep, n)) if deep > 1e-4 => by += n * deep,
                _ => break,
            }
        }
        by
    }

    /// Something marked [`Solid`] has not loaded yet.
    pub fn loading(&self) -> bool {
        self.loading
    }

    /// Where something stands.
    pub(crate) fn place(&self, entity: Entity) -> Option<GlobalTransform> {
        self.all.get(&entity).map(|k| k.at)
    }

    #[cfg(test)]
    pub(crate) fn of(tris: Vec<Tri>) -> Self {
        let mut s = Self::default();
        s.put(Entity::PLACEHOLDER, tris);
        s
    }

    #[cfg(test)]
    pub(crate) fn put(&mut self, e: Entity, tris: Vec<Tri>) {
        self.all.insert(
            e,
            Kept {
                at: GlobalTransform::IDENTITY,
                shape: Shape::new(tris),
            },
        );
    }
}

/// A mesh's triangles as they are in it.
fn triangles(mesh: &Mesh) -> Option<Vec<Tri>> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    let Ok(VertexAttributeValues::Float32x3(pos)) = mesh.try_attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let order: Vec<usize> = match mesh.try_indices() {
        Ok(i) => i.iter().collect(),
        Err(_) => (0..pos.len()).collect(),
    };
    let corner = |i: usize| pos.get(i).map(|p| Vec3::from(*p));
    Some(
        order
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|c| Some([corner(c[0])?, corner(c[1])?, corner(c[2])?]))
            .collect(),
    )
}

/// Keeps [`Solids`] as the world is.
pub(crate) fn gather(
    mut solids: ResMut<Solids>,
    meshes: Res<Assets<Mesh>>,
    mut events: MessageReader<AssetEvent<Mesh>>,
    mut waiting: Local<HashMap<Entity, bool>>,
    marked: Query<(Has<Solid>, Has<NotSolid>)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    all: Query<(Entity, &Mesh3d)>,
    new: Query<Entity, Changed<Mesh3d>>,
    remarked: Query<Entity, Or<(Added<Solid>, Added<NotSolid>, Changed<ChildOf>)>>,
    (mut a, mut b, mut c): (
        RemovedComponents<Solid>,
        RemovedComponents<NotSolid>,
        RemovedComponents<Mesh3d>,
    ),
    empty: Query<(), (With<Solid>, Without<Mesh3d>, Without<Children>)>,
    places: TransformHelper,
    moved: Query<(), Changed<Transform>>,
) {
    // Who to look at again.
    for e in &new {
        waiting.insert(e, false);
    }
    for e in remarked.iter().chain(a.read()).chain(b.read()) {
        waiting.insert(e, false);
        for e in children.iter_descendants(e) {
            waiting.insert(e, false);
        }
    }
    for e in c.read() {
        waiting.insert(e, false);
    }
    let changed: Vec<AssetId<Mesh>> = events
        .read()
        .filter_map(|e| match e {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    if !changed.is_empty() {
        for (e, m) in &all {
            if changed.contains(&m.0.id()) {
                waiting.insert(e, false);
            }
        }
    }
    waiting.retain(|e, told| {
        solids.all.remove(e);
        let Ok((_, mesh)) = all.get(*e) else {
            return false;
        };
        // The nearest mark up the tree says.
        let solid = std::iter::once(*e)
            .chain(parents.iter_ancestors(*e))
            .find_map(|up| match marked.get(up) {
                Ok((_, true)) => Some(false),
                // One with a mesh speaks for itself alone.
                Ok((true, _)) if up == *e || !all.contains(up) => Some(true),
                _ => None,
            });
        if solid != Some(true) {
            return false;
        }
        let Some(mesh) = meshes.get(&mesh.0) else {
            // Still loading.
            return true;
        };
        let Some(tris) = triangles(mesh) else {
            if !*told {
                warn!("{e} is Solid, but its mesh has no triangles that can be read here");
                *told = true;
            }
            return false;
        };
        let Ok(at) = places.compute_global_transform(*e) else {
            return true;
        };
        solids.all.insert(
            *e,
            Kept {
                at,
                shape: Shape::new(moved_to(tris, &at)),
            },
        );
        false
    });
    // A scene that has not come yet has nothing under it.
    solids.loading = !waiting.is_empty() || !empty.is_empty();
    // What moved.
    let mut anew = Vec::new();
    for (e, k) in &solids.all {
        if !std::iter::once(*e)
            .chain(parents.iter_ancestors(*e))
            .any(|e| moved.contains(e))
        {
            continue;
        }
        if let Ok(at) = places.compute_global_transform(*e) {
            if at != k.at {
                anew.push((*e, at));
            }
        }
    }
    for (e, at) in anew {
        let tris = all
            .get(e)
            .ok()
            .and_then(|(_, m)| meshes.get(&m.0))
            .and_then(triangles);
        match tris {
            Some(tris) => {
                solids.all.insert(
                    e,
                    Kept {
                        at,
                        shape: Shape::new(moved_to(tris, &at)),
                    },
                );
            }
            None => {
                solids.all.remove(&e);
            }
        }
    }
}

fn moved_to(tris: Vec<Tri>, at: &GlobalTransform) -> Vec<Tri> {
    tris.into_iter()
        .map(|t| t.map(|p| at.transform_point(p)))
        .collect()
}
