//! Where the grass grows: a ground mesh's triangles by block, and a block's
//! tufts as one mesh.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::math::Affine3A;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

use crate::sheet::{self, hash01};
use crate::Meadow;

/// A block's side, metres: one mesh each.
pub const BLOCK_M: f32 = 16.0;
/// A triangle over more blocks than this is asked about by every block.
const BIG: i32 = 64;
const CARDS: u32 = 3;
/// How far below its root a card's normals fan out from, in half-widths: its
/// foot is shaded as the ground is.
const BED: f32 = 8.0;
/// How much of the tuft's normal a card's tip keeps.
const TIP: f32 = 0.75;

/// The two lots a meadow is grown in: the one seen all the way out, and the
/// rest, seen near by only. Far off a third of the tufts cover the ground as
/// well, seen so low across it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Lot {
    Far,
    Near,
}

impl Lot {
    pub const ALL: [Lot; 2] = [Lot::Far, Lot::Near];
    const FAR: f32 = 0.34;

    fn has(self, cell: u32) -> bool {
        (hash01(cell, 41) < Self::FAR) == (self == Lot::Far)
    }

    /// Where it has thinned out to nothing, as a share of the meadow's
    /// distance, and where it starts to.
    pub fn reach(self) -> (f32, f32) {
        match self {
            Lot::Far => (0.65, 1.0),
            Lot::Near => (0.25, 0.5),
        }
    }
}

/// Somewhere nothing grows, in plan.
#[derive(Clone, Copy, Debug)]
pub struct Bare {
    pub at: Vec2,
    /// Its own x and z ways, and its half size along each; a circle's are
    /// both its radius.
    pub x: Vec2,
    pub half: Vec2,
    pub round: bool,
}

impl Bare {
    pub fn has(&self, p: Vec2) -> bool {
        let d = p - self.at;
        if self.round {
            return d.length_squared() < self.half.x * self.half.x;
        }
        d.dot(self.x).abs() < self.half.x && d.dot(self.x.perp()).abs() < self.half.y
    }

    /// The blocks it could touch.
    pub fn blocks(&self) -> (IVec2, IVec2) {
        let r = Vec2::splat(if self.round {
            self.half.x
        } else {
            self.half.length()
        });
        (block_of(self.at - r), block_of(self.at + r))
    }
}

pub fn block_of(p: Vec2) -> IVec2 {
    (p / BLOCK_M).floor().as_ivec2()
}

/// A ground's triangles, in the world as it was when it was read.
#[derive(Default)]
pub struct Ground {
    tris: Vec<[Vec3; 3]>,
    bins: HashMap<IVec2, Vec<u32>>,
    big: Vec<u32>,
    lo: IVec2,
    hi: IVec2,
}

impl Ground {
    /// `None` if the mesh has no triangles that can be read.
    pub fn read(mesh: &Mesh, at: &Affine3A) -> Option<Ground> {
        if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
            return None;
        }
        let Ok(VertexAttributeValues::Float32x3(pos)) =
            mesh.try_attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return None;
        };
        let pos: Vec<Vec3> = pos
            .iter()
            .map(|p| at.transform_point3(Vec3::from(*p)))
            .collect();
        let order: Vec<usize> = match mesh.try_indices() {
            Ok(i) => i.iter().collect(),
            Err(_) => (0..pos.len()).collect(),
        };
        // Turned inside out by a mirrored transform.
        let flipped = at.matrix3.determinant() < 0.0;
        let mut g = Ground {
            lo: IVec2::MAX,
            hi: IVec2::MIN,
            ..default()
        };
        for &[a, b, c] in order.as_chunks::<3>().0 {
            let (Some(&a), Some(&b), Some(&c)) = (pos.get(a), pos.get(b), pos.get(c)) else {
                continue;
            };
            let (b, c) = if flipped { (c, b) } else { (b, c) };
            // Only what faces up, and is not a wall.
            let n = (b - a).cross(c - a);
            if !n.is_finite() || n.y <= 1e-6 || n.y < 0.05 * n.length() {
                continue;
            }
            let id = g.tris.len() as u32;
            g.tris.push([a, b, c]);
            let lo = block_of(a.xz().min(b.xz()).min(c.xz()));
            let hi = block_of(a.xz().max(b.xz()).max(c.xz()));
            (g.lo, g.hi) = (g.lo.min(lo), g.hi.max(hi));
            let size = (hi - lo).saturating_add(IVec2::ONE);
            if size.x.saturating_mul(size.y) > BIG {
                g.big.push(id);
                continue;
            }
            for z in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    g.bins.entry(IVec2::new(x, z)).or_default().push(id);
                }
            }
        }
        (!g.tris.is_empty()).then_some(g)
    }

    /// Whether anything could grow in this block.
    pub fn covers(&self, b: IVec2) -> bool {
        b.cmpge(self.lo).all()
            && b.cmple(self.hi).all()
            && (!self.big.is_empty() || self.bins.contains_key(&b))
    }

    /// The block's tufts of a lot as a mesh in the ground's own frame (`back` is the
    /// world to it), or `None` if none grow there.
    pub fn grow(
        &self,
        block: IVec2,
        lot: Lot,
        m: &Meadow,
        bare: &[Bare],
        back: &Affine3A,
    ) -> Option<Mesh> {
        let step = 1.0 / m.density.clamp(0.01, 40.0).sqrt();
        let lo = block.as_vec2() * BLOCK_M;
        let hi = lo + BLOCK_M;
        let (b0, b1) = (block, block);
        let bare: Vec<Bare> = bare
            .iter()
            .filter(|b| {
                let (x, y) = b.blocks();
                x.cmple(b1).all() && y.cmpge(b0).all()
            })
            .copied()
            .collect();
        let max_slope = m.slope.clamp(0.0, 89.0).to_radians().cos();
        let mut soup = Soup::new(back);
        let ids = self.bins.get(&block).into_iter().flatten().chain(&self.big);
        for &id in ids {
            let [a, b, c] = self.tris[id as usize];
            let n = (b - a).cross(c - a).normalize();
            if n.y < max_slope {
                continue;
            }
            // One place a cell, the same whichever triangle it falls on.
            let from = a.xz().min(b.xz()).min(c.xz()).max(lo);
            let to = a.xz().max(b.xz()).max(c.xz()).min(hi);
            let (from, to) = (
                (from / step).floor().as_ivec2(),
                (to / step).floor().as_ivec2(),
            );
            for z in from.y..=to.y {
                for x in from.x..=to.x {
                    let cell = hash2(x, z, m.seed);
                    if !lot.has(cell) {
                        continue;
                    }
                    let p = (Vec2::new(x as f32, z as f32)
                        + Vec2::new(hash01(cell, 1), hash01(cell, 2)))
                        * step;
                    if p.cmplt(lo).any() || p.cmpge(hi).any() {
                        continue;
                    }
                    let Some(y) = height_on(p, a, b, c) else {
                        continue;
                    };
                    if bare.iter().any(|b| b.has(p)) {
                        continue;
                    }
                    soup.sprout(m, Vec3::new(p.x, y, p.y), n, cell);
                }
            }
        }
        soup.mesh()
    }
}

fn hash2(x: i32, z: i32, seed: u32) -> u32 {
    let h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (z as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f);
    (h ^ (h >> 13)).wrapping_mul(0x7feb_352d)
}

/// The triangle's height over `p`, if `p` is on it. An edge belongs to one of
/// the two triangles that share it.
fn height_on(p: Vec2, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let (ab, ac, ap) = (b.xz() - a.xz(), c.xz() - a.xz(), p - a.xz());
    let det = ab.perp_dot(ac);
    if det.abs() < 1e-12 {
        return None;
    }
    let v = ap.perp_dot(ac) / det;
    let w = ab.perp_dot(ap) / det;
    (v >= 0.0 && w >= 0.0 && v + w < 1.0).then_some(a.y + (b.y - a.y) * v + (c.y - a.y) * w)
}

/// Smooth noise over the plane, 0..1: the patches a meadow is made of.
fn patch(p: Vec2, seed: u32) -> f32 {
    let octave = |p: Vec2| {
        let i = p.floor();
        let f = p - i;
        let u = f * f * (3.0 - 2.0 * f);
        let at =
            |dx: i32, dz: i32| hash01(hash2(i.x as i32 + dx, i.y as i32 + dz, seed ^ 0x5eed), 7);
        let a = at(0, 0) + (at(1, 0) - at(0, 0)) * u.x;
        let b = at(0, 1) + (at(1, 1) - at(0, 1)) * u.x;
        a + (b - a) * u.y
    };
    octave(p / 11.0) * 0.65 + octave(p / 4.3 + 17.0) * 0.35
}

struct Soup<'a> {
    back: &'a Affine3A,
    /// A world normal to the ground's frame: undone by the mesh's own.
    turn: Mat3,
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    uv1: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl<'a> Soup<'a> {
    fn new(back: &'a Affine3A) -> Self {
        Self {
            back,
            turn: Mat3::from(back.matrix3).inverse().transpose(),
            pos: Vec::new(),
            nor: Vec::new(),
            uv: Vec::new(),
            uv1: Vec::new(),
            col: Vec::new(),
            idx: Vec::new(),
        }
    }

    /// What grows here, if anything.
    fn sprout(&mut self, m: &Meadow, at: Vec3, ground: Vec3, cell: u32) {
        let t = patch(at.xz(), m.seed);
        // Patchy: thinned where the noise is low.
        let thick = 1.0 - m.patchy.clamp(0.0, 1.0) * (1.0 - ((t - 0.3) / 0.3).clamp(0.0, 1.0));
        let here = m
            .only_where
            .as_ref()
            .map_or(1.0, |f| f(at, ground).clamp(0.0, 1.0));
        if hash01(cell, 3) >= thick * here {
            return;
        }
        // Shorter where it is thin.
        let h = m.height * (0.75 + 0.5 * hash01(cell, 4)) * (0.6 + 0.4 * thick * here);
        if h <= 0.0 {
            return;
        }
        // Flowers keep together, in drifts of their own.
        let drift = patch(at.xz() * 1.7 + 91.0, m.seed);
        let flower = hash01(cell, 6) < m.flowers * 3.0 * ((drift - 0.45) / 0.2).clamp(0.0, 1.0);
        let dry = hash01(cell, 8) < m.dry;
        let green = Vec3::from_array(m.color.to_linear().to_f32_array_no_alpha());
        let straw = Vec3::from_array(m.dry_color.to_linear().to_f32_array_no_alpha());
        // Yellower in some patches, deeper in others.
        let (sere, lush) = (
            ((t - 0.55) / 0.25).clamp(0.0, 1.0),
            ((0.42 - t) / 0.25).clamp(0.0, 1.0),
        );
        let tint = green
            * Vec3::new(
                1.0 + 0.22 * sere - 0.10 * lush,
                1.0 + 0.04 * sere + 0.02 * lush,
                1.0 - 0.25 * sere,
            );
        let tint = if dry { straw } else { tint };
        let yaw = hash01(cell, 5) * TAU;
        for i in 0..CARDS {
            let bloom = flower && i == 0;
            let n = if bloom {
                sheet::TUFTS
                    + (hash01(hash2(at.x as i32 / 9, at.z as i32 / 9, m.seed), 9)
                        * sheet::FLOWERS as f32) as u32
            } else {
                (hash01(cell, 90 + i) * sheet::TUFTS as f32) as u32
            };
            let value = 0.84 + 0.32 * hash01(cell, 13 + i);
            let tint = if bloom { Vec3::ONE } else { tint * value };
            let h = h * (0.8 + 0.4 * hash01(cell, 20 + i)) * if bloom { 1.25 } else { 1.0 };
            self.card(
                at,
                ground,
                yaw + i as f32 * PI / CARDS as f32,
                h,
                n,
                tint,
                hash01(cell, 211 + i),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn card(&mut self, at: Vec3, ground: Vec3, yaw: f32, h: f32, cell: u32, tint: Vec3, rand: f32) {
        let level = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        // Its foot lies along the ground, and it stands straight up.
        let side = (level - ground * level.dot(ground)).normalize_or(level);
        let half = h;
        let (du, dv) = (1.0 / sheet::COLS as f32, 1.0 / sheet::ROWS as f32);
        let (u, v) = (
            (cell % sheet::COLS) as f32 * du,
            (cell / sheet::COLS) as f32 * dv,
        );
        let facet = Vec3::Y.cross(side);
        // Each card stands off to its own side and leans out that way: three
        // upright through one point are a star from above.
        let out = facet * (0.5 + 0.9 * rand) * if cell.is_multiple_of(2) { 1.0 } else { -1.0 };
        let root = at - Vec3::Y * h * 0.05 + (out - ground * out.dot(ground)) * h * 0.28;
        let stem = Vec3::Y + out * 0.55;
        let bed = root - ground * half * BED;
        let base = self.pos.len() as u32;
        for (s, up) in [(-1.0, 0.0), (-1.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
            let p = root + side * half * s + stem * h * up;
            let keep = 1.0 - (1.0 - TIP) * up;
            let n = (facet * (1.0 - keep) + (p - bed).normalize_or(ground) * keep)
                .normalize_or(Vec3::Y);
            self.pos.push(self.back.transform_point3(p).to_array());
            self.nor
                .push((self.turn * n).normalize_or(Vec3::Y).to_array());
            self.uv
                .push([u + du * (s * 0.5 + 0.5), v + dv * (1.0 - up)]);
            self.uv1.push([h * up, rand.min(0.999)]);
            self.col.push([tint.x, tint.y, tint.z, 1.0]);
        }
        self.idx
            .extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }

    fn mesh(self) -> Option<Mesh> {
        (!self.idx.is_empty()).then(|| {
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.uv1)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tufts(m: &Option<Mesh>) -> usize {
        m.as_ref().map_or(0, |m| m.count_vertices() / 12)
    }

    fn all(g: &Ground, m: &Meadow, bare: &[Bare]) -> usize {
        let mut n = 0;
        for z in g.lo.y..=g.hi.y {
            for x in g.lo.x..=g.hi.x {
                for lot in Lot::ALL {
                    n += tufts(&g.grow(IVec2::new(x, z), lot, m, bare, &Affine3A::IDENTITY));
                }
            }
        }
        n
    }

    fn even() -> Meadow {
        Meadow {
            patchy: 0.0,
            density: 4.0,
            ..default()
        }
    }

    #[test]
    fn as_thick_as_asked_however_it_is_cut_into_triangles() {
        for cuts in [0, 7, 60] {
            let mesh = Plane3d::default()
                .mesh()
                .size(40.0, 40.0)
                .subdivisions(cuts)
                .build();
            let g = Ground::read(&mesh, &Affine3A::IDENTITY).unwrap();
            let n = all(&g, &even(), &[]);
            assert!((6300..=6500).contains(&n), "{cuts} cuts: {n}");
        }
    }

    #[test]
    fn a_plane_miles_wide_is_read_at_once() {
        let mesh = Plane3d::default().mesh().size(50_000.0, 50_000.0).build();
        let g = Ground::read(&mesh, &Affine3A::IDENTITY).unwrap();
        assert!(g.bins.is_empty());
        assert!(
            tufts(&g.grow(
                IVec2::new(900, -900),
                Lot::Near,
                &even(),
                &[],
                &Affine3A::IDENTITY
            )) > 600
        );
    }

    #[test]
    fn none_grows_on_a_wall_a_ceiling_or_where_it_is_kept_off() {
        let plane = Plane3d::default().mesh().size(30.0, 30.0).build();
        for turn in [85.0f32, 180.0] {
            let at = Affine3A::from_rotation_x(turn.to_radians());
            let n = Ground::read(&plane, &at).map_or(0, |g| all(&g, &even(), &[]));
            assert_eq!(n, 0, "{turn}");
        }
        let g = Ground::read(&plane, &Affine3A::IDENTITY).unwrap();
        let whole = all(&g, &even(), &[]);
        let bare = Bare {
            at: Vec2::ZERO,
            x: Vec2::X,
            half: Vec2::new(5.0, 2.0),
            round: false,
        };
        let less = whole - all(&g, &even(), &[bare]);
        assert!((140..=180).contains(&less), "{less} off 40 m²");
        let m = even().only_where(|p, _| if p.x > 0.0 { 1.0 } else { 0.0 });
        let half = all(&g, &m, &[]);
        assert!((half as f32 / whole as f32 - 0.5).abs() < 0.03);
    }

    /// Baked in the ground's frame, it stands life-size in the world whatever
    /// the ground's scale and turn.
    #[test]
    fn a_stretched_ground_has_grass_the_usual_size() {
        let mesh = Plane3d::default().mesh().size(1.0, 1.0).build();
        let at = Affine3A::from_scale_rotation_translation(
            Vec3::new(30.0, 0.2, 12.0),
            Quat::from_rotation_y(0.7),
            Vec3::new(5.0, 3.0, -2.0),
        );
        let g = Ground::read(&mesh, &at).unwrap();
        let m = g
            .grow(
                block_of(Vec2::new(5.0, -2.0)),
                Lot::Far,
                &even(),
                &[],
                &at.inverse(),
            )
            .unwrap();
        let Ok(VertexAttributeValues::Float32x3(pos)) = m.try_attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        for c in pos.chunks_exact(4) {
            let p = |i: usize| at.transform_point3(Vec3::from(c[i]));
            let h = p(1).y - p(0).y;
            assert!((0.05..1.0).contains(&h), "{h}");
            assert!(((p(2) - p(0)).length() / h - 2.0).abs() < 0.01);
            assert!((p(0).y - 3.0).abs() < 0.1);
        }
    }
}
