//! A player's body, seen from outside: it turns, leans, recoils and squashes on
//! top of whatever its model is doing. After Eloram's champions.

use bevy::prelude::*;

use crate::camera::View;
use crate::spring::{ease, Spring};
use crate::{Body, Jumped, Landed, Look, Player};

/// Put it on a child of a [`Player`]: a model, or a few boxes, its feet at its
/// origin and its face toward −Z: a glTF that faces +Z wants a `Transform`
/// turned half round. It turns the way the player goes, leans into
/// it, stretches off a jump and squashes on a landing. In first person it is
/// hidden.
#[derive(Component, Clone, Copy, Debug)]
#[require(Transform, Visibility)]
pub struct Figure {
    /// Face where it looks, as a shooter's does, and not where it goes.
    pub aims: bool,
    /// How much it leans, and how much it squashes. 1 is as made, 0 is none.
    pub lean: f32,
    pub squash: f32,
    /// How much a crouch is shown by making it smaller. 0 is none, for a model that has
    /// a crouch of its own.
    pub duck: f32,
    /// How long a turn takes, seconds.
    pub turn: f32,
    /// Its own. Left to `..default()`.
    #[doc(hidden)]
    pub s: Pose,
}

#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct Pose {
    /// How it was put, and how it was last drawn.
    rest: Option<(Transform, Transform)>,
    yaw: Option<f32>,
    velocity: Vec2,
    push: Vec2,
    lean: [Spring; 2],
    kick: [Spring; 2],
    squash: Spring,
    /// Hidden by us.
    hid: bool,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            aims: false,
            lean: 1.0,
            squash: 1.0,
            duck: 1.0,
            turn: 0.07,
            s: Pose::default(),
        }
    }
}

impl Figure {
    /// Faces where the player looks.
    pub fn aiming() -> Self {
        Self {
            aims: true,
            turn: 0.035,
            ..default()
        }
    }

    /// It was hit, and reels: `away` is the way it was pushed, as long as the
    /// hit was hard. 1 is a good one.
    pub fn hit(&mut self, away: Vec3) {
        let d = away.xz().clamp_length_max(2.0) * 0.22;
        self.s.kick[0].kick(d.x, 4.1, 0.45);
        self.s.kick[1].kick(d.y, 4.1, 0.45);
    }

    /// Squash it by a share of its height, and let it spring back. Less than
    /// 0 stretches it.
    pub fn squash_by(&mut self, share: f32) {
        self.s.squash.kick(-share.clamp(-0.5, 0.5), 3.8, 0.35);
    }
}

pub(crate) fn pose(
    time: Res<Time>,
    mut figures: Query<(&mut Figure, &mut Transform, &mut Visibility, &ChildOf)>,
    players: Query<(&Player, &Look, &Body)>,
    views: Query<&View>,
    mut jumps: MessageReader<Jumped>,
    mut lands: MessageReader<Landed>,
) {
    let dt = time.delta_secs().min(0.1);
    let jumps: Vec<Entity> = jumps.read().map(|j| j.player).collect();
    let lands: Vec<Landed> = lands.read().copied().collect();
    for (mut f, mut t, mut vis, parent) in &mut figures {
        let e = parent.parent();
        let Ok((p, look, body)) = players.get(e) else {
            continue;
        };
        let inside = views.iter().any(|v| v.player == Some(e) && v.inside);
        if inside != f.s.hid {
            f.s.hid = inside;
            *vis = if inside {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
        }
        for _ in jumps.iter().filter(|j| **j == e) {
            f.squash_by(-0.13);
        }
        for l in lands.iter().filter(|l| l.player == e) {
            f.squash_by(0.16 * (l.speed / 9.0).clamp(0.15, 1.3));
        }
        let (lean, squash, slow, aims, ducks) = (f.lean, f.squash, f.turn, f.aims, f.duck);
        let s = &mut f.s;
        let v = body.velocity.xz();
        // The way it faces, the short way round.
        let to = if aims || s.yaw.is_none() {
            look.yaw
        } else if v.length() > 0.4 {
            (-v.x).atan2(-v.y)
        } else {
            s.yaw.unwrap_or(look.yaw)
        };
        let yaw = s.yaw.get_or_insert(to);
        let round = std::f32::consts::TAU;
        let d = (to - *yaw + round * 0.5).rem_euclid(round) - round * 0.5;
        *yaw = (*yaw + d * ease(1.0 / slow.max(1e-3), dt)).rem_euclid(round);
        let yaw = *yaw;
        // It leans the way it is going, and more the way it is pushing: into a
        // turn, and back as it stops.
        if dt > 0.0 {
            let push = if body.grounded {
                ((v - s.velocity) / dt).clamp_length_max(60.0)
            } else {
                Vec2::ZERO
            };
            s.push += (push - s.push) * ease(12.0, dt);
        }
        s.velocity = v;
        let want = (v / p.speed.max(0.1) * 0.07 + s.push * 0.0035).clamp_length_max(0.24) * lean;
        for (spring, to) in s.lean.iter_mut().zip([want.x, want.y]) {
            spring.step_to(to, 2.9, 0.95, dt);
        }
        for k in &mut s.kick {
            k.step(4.1, 0.45, dt);
        }
        s.squash.step(3.8, 0.35, dt);
        let over = Vec2::new(s.lean[0].x + s.kick[0].x, s.lean[1].x + s.kick[1].x);
        // Long in the air, when it goes fast.
        let long = if body.grounded {
            0.0
        } else {
            (body.velocity.y.abs() * 0.006).min(0.07)
        };
        let tall = (1.0 + (s.squash.x + long) * squash).clamp(0.5, 1.5);
        let wide = 1.0 / tall.sqrt();
        // Down in a crouch, and bent over the way it faces.
        let down = body.duck * body.duck * (3.0 - 2.0 * body.duck) * ducks;
        let low = (p.crouch_height / p.height.max(0.1)).clamp(0.2, 1.0);
        let tall = tall * (1.0 - down * (1.0 - low));
        let wide = wide * (1.0 + 0.10 * down);
        let bent = Vec2::new(-yaw.sin(), -yaw.cos()) * 0.16 * down;
        let over = over + bent;
        // Its head goes that way: about the line across it on the ground.
        let tip = Quat::from_scaled_axis(Vec3::new(over.y, 0.0, -over.x));
        let rest = match s.rest {
            Some((rest, drawn)) if drawn == *t => rest,
            _ => *t,
        };
        *t = Transform {
            rotation: tip * Quat::from_rotation_y(yaw) * rest.rotation,
            scale: rest.scale * Vec3::new(wide, tall, wide),
            ..rest
        };
        s.rest = Some((rest, *t));
    }
}
