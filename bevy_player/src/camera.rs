//! The camera, what shakes it, and what is held in front of it. The numbers are
//! oneshot's.

use bevy::prelude::*;

use crate::spring::{ease, noise, Spring};
use crate::{Body, Landed, Look, Player, Solids};

/// Put it on a `Camera3d` and it follows a [`Player`].
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform, View)]
pub struct PlayerCamera {
    /// Who. `None` is the first one that is `controlled`.
    pub player: Option<Entity>,
    /// How far behind: 0 is first person. It comes closer when something is in
    /// the way.
    pub distance: f32,
    /// Off to the right, and up over the eye: third person's.
    pub shoulder: Vec2,
    /// Seconds it trails behind, third person's.
    pub lag: f32,
    /// How far the view goes up and down with each step, metres.
    pub bob: f32,
    /// All of its movement that isn't yours: the bob, the dip on landing and
    /// the shakes. 0 is none: put it in your settings, some people need it.
    pub motion: f32,
}

impl PlayerCamera {
    /// Through the player's eyes. Its [`Figure`](crate::Figure) is hidden.
    pub const fn first_person() -> Self {
        Self {
            player: None,
            distance: 0.0,
            shoulder: Vec2::ZERO,
            lag: 0.0,
            bob: 0.022,
            motion: 1.0,
        }
    }

    /// Behind, a little over the right shoulder.
    pub const fn third_person() -> Self {
        Self {
            distance: 4.2,
            shoulder: Vec2::new(0.45, 0.25),
            lag: 0.05,
            bob: 0.0,
            ..Self::first_person()
        }
    }
}

/// Shakes the cameras: write one when something big happens.
///
/// `shakes.write(Shake::at(blast, 1.0))`
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    /// 0 to 1. 0.3 is a bump, 1 an explosion at your feet.
    pub strength: f32,
    /// Where, and how near is all of it and how far is none. `None` is felt
    /// everywhere.
    pub at: Option<Vec3>,
    pub near: f32,
    pub far: f32,
}

impl Shake {
    /// Felt by every camera.
    pub const fn all(strength: f32) -> Self {
        Self {
            strength,
            at: None,
            near: 4.0,
            far: 28.0,
        }
    }

    /// Less the further from `at`, and nothing past 28 m.
    pub const fn at(at: Vec3, strength: f32) -> Self {
        Self {
            at: Some(at),
            ..Self::all(strength)
        }
    }

    fn felt(&self, eye: Vec3) -> f32 {
        let k = self.at.map_or(1.0, |at| {
            ((self.far - at.distance(eye)) / (self.far - self.near).max(1e-3)).clamp(0.0, 1.0)
        });
        self.strength.max(0.0) * k * k
    }
}

/// What a camera is in the middle of.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct View {
    trauma: f32,
    /// The shake it has come up to: all at once it reads as a stutter.
    level: f32,
    clock: f32,
    dip: Spring,
    walk: f32,
    arm: f32,
    trail: Option<Vec3>,
    /// Who it follows, and whether it is in their head.
    pub player: Option<Entity>,
    pub inside: bool,
}

/// How much a landing at `speed` dips the view, metres.
fn dip(speed: f32) -> f32 {
    if speed < 3.5 {
        return 0.0;
    }
    (0.012 + (speed - 3.5) * 0.007).min(0.11)
}

pub(crate) fn follow(
    time: Res<Time>,
    solids: Res<Solids>,
    players: Query<(Entity, &Player, &Look, &Body, &Transform), Without<PlayerCamera>>,
    mut cameras: Query<(&PlayerCamera, &mut View, &mut Transform)>,
    mut lands: MessageReader<Landed>,
    mut shakes: MessageReader<Shake>,
) {
    let dt = time.delta_secs().min(0.1);
    let lands: Vec<Landed> = lands.read().copied().collect();
    let shakes: Vec<Shake> = shakes.read().copied().collect();
    for (cam, mut v, mut t) in &mut cameras {
        let who = match cam.player {
            Some(e) => players.get(e).ok(),
            None => players.iter().find(|p| p.1.controlled),
        };
        let Some((e, p, look, body, at)) = who else {
            v.player = None;
            continue;
        };
        v.player = Some(e);
        for l in lands.iter().filter(|l| l.player == e) {
            v.dip.kick(dip(l.speed), 3.2, 0.55);
            v.trauma += ((l.speed - 10.0) / 8.0).clamp(0.0, 1.0) * 0.35;
        }
        for s in &shakes {
            v.trauma += s.felt(t.translation);
        }
        v.trauma = (v.trauma.min(1.0) - 1.4 * dt).max(0.0);
        v.clock += dt * 9.0;
        v.level += (v.trauma * v.trauma - v.level) * ease(28.0, dt);
        v.dip.step(3.2, 0.55, dt);
        let going = if body.grounded {
            (body.speed() / 5.0).min(1.0) * if body.crouched { 0.6 } else { 1.0 }
        } else {
            0.0
        };
        v.walk += (going - v.walk) * ease(10.0, dt);

        let motion = cam.motion.max(0.0);
        let turn = look.rotation();
        let eye = at.translation + Vec3::Y * body.eye(p);
        let place = if cam.distance <= 0.0 {
            v.inside = true;
            v.trail = None;
            v.arm = 0.0;
            // Lowest as each foot lands, and over to that side.
            let phase = body.stride * std::f32::consts::PI;
            let bob = Vec3::new(-phase.sin() * 0.6, -(phase * 2.0).cos() * 0.5, 0.0)
                * cam.bob
                * v.walk
                * motion;
            eye + turn * bob
        } else {
            let eye = match v.trail {
                Some(was) if cam.lag > 0.0 && was.distance(eye) < 3.0 => {
                    was + (eye - was) * ease(1.0 / cam.lag, dt)
                }
                _ => eye,
            };
            v.trail = Some(eye);
            // Out to the shoulder, then back, stopped by what is there.
            let r = 0.2;
            let reach = |from: Vec3, d: Vec3| {
                let long = d.length();
                match Dir3::new(d) {
                    Ok(way) => solids.ball(from, r, way, long).map_or(long, |h| h.distance),
                    Err(_) => 0.0,
                }
            };
            let side = Quat::from_rotation_y(look.yaw) * Vec3::X * cam.shoulder.x
                + Vec3::Y * cam.shoulder.y;
            let out = eye + side.normalize_or_zero() * reach(eye, side);
            let back = turn * Vec3::Z;
            let room = reach(out, back * cam.distance);
            // In at once, out again gently.
            v.arm = if v.arm <= 0.0 || room < v.arm {
                room
            } else {
                v.arm + (room - v.arm) * ease(6.0, dt)
            };
            v.inside = v.arm < 0.7;
            out + back * v.arm
        };
        // Pitch and yaw and never roll: that is what makes people ill.
        let k = v.level * motion;
        let n = |seed| noise(v.clock, seed) * k;
        let shaken = turn * Quat::from_euler(EulerRot::YXZ, n(23) * 0.016, n(11) * 0.026, 0.0);
        t.rotation = shaken;
        t.translation =
            place + shaken * (Vec3::new(n(41), n(53), n(67)) * 0.03) - Vec3::Y * v.dip.x * motion;
    }
}

/// Something in the hand: a gun, a torch, a sword. Put it on a child of the
/// camera, where you want it to rest, and it lags behind a turn, swings with
/// the walk, drops with a landing and [kicks](Self::kick).
#[derive(Component, Clone, Copy, Debug)]
#[require(Transform)]
pub struct Held {
    /// How much of it all. 1 is as made, for something the size of a rifle.
    pub sway: f32,
    /// How much a kick throws it.
    pub recoil: f32,
    /// Its own. Left to `..default()`.
    #[doc(hidden)]
    pub s: Sway,
}

#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct Sway {
    /// Where it was put, and where it was last drawn.
    rest: Option<(Transform, Transform)>,
    look: Option<Look>,
    lag: [Spring; 2],
    heave: Spring,
    kick: Spring,
    walk: f32,
    aside: f32,
    air: f32,
    fall: f32,
    duck: f32,
    breath: f32,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            sway: 1.0,
            recoil: 1.0,
            s: Sway::default(),
        }
    }
}

impl Held {
    /// Throw it back: 1 is a rifle's shot, 0.4 one of an automatic's.
    pub fn kick(&mut self, strength: f32) {
        self.s.kick.kick(strength.clamp(0.0, 2.0), 6.5, 0.55);
    }
}

pub(crate) fn hold(
    time: Res<Time>,
    mut held: Query<(&mut Held, &mut Transform, &ChildOf)>,
    views: Query<&View>,
    parents: Query<&ChildOf>,
    players: Query<(&Player, &Look, &Body)>,
    mut lands: MessageReader<Landed>,
) {
    let dt = time.delta_secs().min(0.1);
    let lands: Vec<Landed> = lands.read().copied().collect();
    for (mut h, mut t, parent) in &mut held {
        let who = std::iter::once(parent.parent())
            .chain(parents.iter_ancestors(parent.parent()))
            .find_map(|e| views.get(e).ok())
            .and_then(|v| v.player);
        let Some((e, (p, look, body))) = who.and_then(|e| Some((e, players.get(e).ok()?))) else {
            continue;
        };
        let (sway, recoil) = (h.sway, h.recoil);
        let s = &mut h.s;
        // Moved by hand since: that is where it rests now.
        let rest = match s.rest {
            Some((rest, drawn)) if drawn == *t => rest,
            _ => *t,
        };
        for l in lands.iter().filter(|l| l.player == e) {
            if l.speed > 3.0 {
                s.heave
                    .kick(-(0.006 + (l.speed - 3.0) * 0.004).min(0.05), 1.9, 0.55);
            }
        }
        // It lags behind a turn and swings a little past.
        let was = s.look.replace(*look).unwrap_or(*look);
        let round = std::f32::consts::TAU;
        let d = Vec2::new(
            (look.yaw - was.yaw + round * 0.5).rem_euclid(round) - round * 0.5,
            look.pitch - was.pitch,
        );
        let rate = if dt > 0.0 && d.length() < 1.0 {
            d / dt
        } else {
            Vec2::ZERO
        };
        for (spring, rate) in s.lag.iter_mut().zip([rate.x, rate.y]) {
            spring.step_to((-rate * 0.028).clamp(-0.09, 0.09), 2.4, 0.72, dt);
        }
        s.heave.step(1.9, 0.55, dt);
        s.kick.step(6.5, 0.55, dt);
        let v = Quat::from_rotation_y(-look.yaw) * body.velocity;
        let top = p.speed.max(0.1);
        let toward = |x: &mut f32, to: f32, rate: f32| *x += (to - *x) * ease(rate, dt);
        let on = f32::from(body.grounded);
        let going = on * (body.speed() / top).min(1.0) * if body.crouched { 0.6 } else { 1.0 };
        toward(&mut s.walk, going, 10.0);
        toward(&mut s.aside, (v.x / top).clamp(-1.0, 1.0), 8.0);
        toward(&mut s.air, 1.0 - on, 9.0);
        toward(&mut s.fall, if body.grounded { 0.0 } else { v.y }, 9.0);
        toward(&mut s.duck, f32::from(body.crouched), 10.0);
        s.breath = (s.breath + dt * 0.22).fract();
        let breath = (s.breath * round).sin() * (1.0 - s.walk);

        let phase = body.stride * std::f32::consts::PI;
        let (bx, by) = (phase.sin(), (phase * 2.0).cos());
        let by_sway = Vec3::new(
            bx * 0.016 * s.walk - s.aside * 0.008,
            by * -0.006 * s.walk + s.heave.x + s.air * 0.014 + breath * 0.0035,
            0.0,
        ) * sway;
        let k = s.kick.x * recoil;
        let off = by_sway + Vec3::new(0.0, 0.012, 0.04) * k;
        let float = (-s.fall * 0.005).clamp(-0.06, 0.06);
        let turn = Quat::from_euler(
            EulerRot::YXZ,
            s.lag[0].x * sway,
            (s.lag[1].x + s.air * 0.025 + float + breath * 0.006) * sway + k * 0.085,
            (bx * 0.022 * s.walk - s.aside * 0.035 + s.duck * 0.07 + s.lag[0].x * 0.5) * sway
                + k * 0.035,
        );
        *t = Transform {
            translation: rest.translation + off,
            rotation: turn * rest.rotation,
            ..rest
        };
        h.s.rest = Some((rest, *t));
    }
}
