//! Walking, jumping, crouching and falling, a tick at a time.

use bevy::prelude::*;

use crate::solid::{Hit, Pill, Solids};

/// Ticks a second. The same at every frame rate, so a jump is as high on a slow
/// computer as on a fast one.
pub(crate) const HZ: f32 = 120.0;
const DT: f32 = 1.0 / HZ;
/// What is kept between a body and a wall.
const SKIN: f32 = 0.01;

/// Someone who walks: the numbers they move by.
///
/// Start from [`Player::shooter`], [`Player::survival`] or
/// [`Player::platformer`] and change what you like, when you like. Its
/// `Transform` is where its feet are. Metres and seconds.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Steer, Look, Body, Transform, Visibility)]
pub struct Player {
    /// The keys, the mouse, a pad and a finger move this one. Turn it off and
    /// write its [`Steer`] and [`Look`] yourself: a bot, a friend over the net.
    pub controlled: bool,

    /// Top speed ahead, and the share of it aside and backing off.
    pub speed: f32,
    pub aside: f32,
    pub back: f32,
    /// Top speed with sprint held, only ahead. The same as `speed` is no
    /// sprint.
    pub sprint: f32,
    pub crouch_speed: f32,
    /// Walked into something low that it would fit under, it ducks by itself: no key
    /// to reach for, and a phone has none.
    pub ducks: bool,
    /// How fast it gets to top speed, and how fast it stops. 10 and 6 are
    /// quick, with a little weight.
    pub accel: f32,
    pub friction: f32,
    /// How hard it can steer in the air, metres a second a second. 0 is a jump
    /// that can't be changed.
    pub air: f32,

    pub gravity: f32,
    /// How high a jump goes.
    pub jump: f32,
    /// Let go of jump early and it is cut short by this share. 0 is every jump
    /// the same.
    pub jump_cut: f32,
    /// Jumps in the air after the first.
    pub air_jumps: u8,
    /// A jump this long after walking off an edge still counts, and one asked
    /// for this long before landing.
    pub coyote: f32,
    pub buffer: f32,
    /// Jump again for as long as it is held.
    pub hop: bool,

    /// How wide and how tall.
    pub radius: f32,
    pub height: f32,
    pub crouch_height: f32,
    /// The eye, over the feet.
    pub eye: f32,
    pub crouch_eye: f32,
    /// Walked up without a jump, and down without a fall.
    pub step: f32,
    /// The steepest slope stood on, degrees.
    pub slope: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self::shooter()
    }
}

impl Player {
    /// Quick and floaty, with a high jump you commit to: an arena shooter.
    pub const fn shooter() -> Self {
        Self {
            controlled: true,
            speed: 6.86,
            aside: 0.89,
            back: 0.89,
            sprint: 6.86,
            crouch_speed: 3.5,
            ducks: true,
            accel: 10.0,
            friction: 6.0,
            air: 8.0,
            gravity: 11.3,
            jump: 2.76,
            jump_cut: 0.0,
            air_jumps: 0,
            coyote: 0.08,
            buffer: 0.1,
            hop: true,
            radius: 0.35,
            height: 1.8,
            crouch_height: 1.15,
            eye: 1.6,
            crouch_eye: 0.95,
            step: 0.5,
            slope: 46.0,
        }
    }

    /// A walk, a sprint and a low jump: survival, horror, exploring.
    pub const fn survival() -> Self {
        Self {
            speed: 2.8,
            aside: 1.0,
            back: 1.0,
            sprint: 5.5,
            crouch_speed: 1.7,
            accel: 12.0,
            friction: 9.0,
            air: 6.0,
            gravity: 20.0,
            jump: 1.22,
            hop: false,
            radius: 0.4,
            height: 1.75,
            crouch_height: 1.05,
            crouch_eye: 0.9,
            slope: 50.0,
            ..Self::shooter()
        }
    }

    /// Snappy, steered in the air, a jump as long as it is held and a second
    /// one: a platformer, best in third person.
    pub const fn platformer() -> Self {
        Self {
            speed: 7.0,
            aside: 1.0,
            back: 1.0,
            sprint: 9.5,
            crouch_speed: 4.5,
            accel: 14.0,
            friction: 11.0,
            air: 28.0,
            gravity: 26.0,
            jump: 2.6,
            jump_cut: 0.55,
            air_jumps: 1,
            coyote: 0.12,
            buffer: 0.14,
            hop: false,
            ..Self::shooter()
        }
    }

    /// The speed a jump leaves the ground at.
    pub fn jump_speed(&self) -> f32 {
        (2.0 * self.gravity.max(0.0) * self.jump.max(0.0)).sqrt()
    }
}

/// What a [`Player`] is trying to do. Written for you, unless it is not
/// `controlled`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Steer {
    /// Right and ahead, as a stick is pushed: no longer than 1.
    pub walk: Vec2,
    pub jump: bool,
    pub crouch: bool,
    pub sprint: bool,
}

/// Which way a [`Player`] looks, radians. At 0 it looks along −Z.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// Round to the left.
    pub yaw: f32,
    /// Up.
    pub pitch: f32,
}

impl Look {
    /// From `eye` to `at`.
    pub fn toward(eye: Vec3, at: Vec3) -> Self {
        let d = at - eye;
        Self {
            yaw: (-d.x).atan2(-d.z),
            pitch: d.y.atan2(d.xz().length()),
        }
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    pub fn way(&self) -> Dir3 {
        Dir3::new(self.rotation() * Vec3::NEG_Z).unwrap_or(Dir3::NEG_Z)
    }
}

/// How a [`Player`] is moving, to read. Write [`velocity`](Self::velocity) or
/// call [`push`](Self::push) to throw it. To place it, write its `Transform`.
#[derive(Component, Clone, Copy, Debug)]
pub struct Body {
    /// Its feet, at the last tick. `Transform` is between ticks, and smooth.
    pub feet: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    pub crouched: bool,
    /// How far down a crouch the eye is, 0 to 1.
    pub duck: f32,
    /// How far it has walked, in steps: a foot lands at each whole one.
    pub stride: f32,

    pub(crate) before: Vec3,
    /// How much lower it is drawn than it is, after a step up.
    pub(crate) lag: f32,
    pub(crate) owed: f32,
    pub(crate) started: bool,
    /// Seconds it has waited for the ground to load.
    pub(crate) waited: f32,
    /// Where it was last drawn, and how fast what it stands on goes.
    pub(crate) drawn: Vec3,
    pub(crate) carried: Vec3,
    /// What it stands on, and where that was.
    pub(crate) on: Option<(Entity, GlobalTransform)>,
    off_ground: f32,
    asked: f32,
    was_asked: bool,
    jumping: bool,
    air_jumps: u8,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            feet: Vec3::ZERO,
            velocity: Vec3::ZERO,
            grounded: false,
            crouched: false,
            duck: 0.0,
            stride: 0.0,
            before: Vec3::ZERO,
            lag: 0.0,
            owed: 0.0,
            started: false,
            waited: 0.0,
            drawn: Vec3::ZERO,
            carried: Vec3::ZERO,
            on: None,
            off_ground: 1.0,
            asked: 1.0,
            was_asked: false,
            jumping: false,
            air_jumps: 0,
        }
    }
}

/// What happened in a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Beat {
    Jumped { in_air: bool },
    Landed { speed: f32 },
    Step { left: bool },
}

impl Body {
    /// Throw it: a jump pad, a blast. Metres a second, on top of what it has.
    pub fn push(&mut self, by: Vec3) {
        self.velocity += by;
        if by.y > 0.0 {
            self.leave();
        }
    }

    /// Put its feet there, still.
    pub(crate) fn put(&mut self, feet: Vec3) {
        *self = Self {
            feet,
            before: feet,
            drawn: feet,
            started: true,
            ..default()
        };
    }

    /// Its speed along the ground.
    pub fn speed(&self) -> f32 {
        self.velocity.xz().length()
    }

    fn leave(&mut self) {
        self.grounded = false;
        self.on = None;
        // Thrown, so the last edge is no ground to jump from.
        self.off_ground = 1.0;
        self.jumping = false;
    }

    fn pill(&self, p: &Player, feet: Vec3) -> Pill {
        let h = if self.crouched {
            p.crouch_height
        } else {
            p.height
        };
        let mut pill = Pill::standing(feet, p.radius, h);
        pill.r += SKIN;
        pill.a.y += SKIN;
        pill.b.y = (pill.b.y - SKIN).max(pill.a.y);
        pill
    }

    /// Whether what was hit, going down, holds it up, and how the ground there
    /// lies. The lip of a step is steep to a round foot and is still ground.
    fn stands(&self, p: &Player, s: &Solids, hit: &Hit) -> Option<Vec3> {
        let flat = p.slope.to_radians().cos();
        if hit.normal.y >= flat {
            return Some(hit.normal);
        }
        if hit.normal.y <= 0.02 {
            return None;
        }
        let out = Vec3::new(-hit.normal.x, 0.0, -hit.normal.z).normalize_or_zero();
        let top = s.ray(hit.at + out * 0.02 + Vec3::Y * 0.05, Dir3::NEG_Y, 0.1)?;
        (top.normal.y >= flat).then_some(Vec3::Y)
    }

    pub(crate) fn tick(
        &mut self,
        p: &Player,
        steer: &Steer,
        yaw: f32,
        s: &Solids,
        mut tell: impl FnMut(Beat),
    ) {
        self.before = self.feet;
        if !self.velocity.is_finite() {
            self.velocity = Vec3::ZERO;
        }
        // Out of anything that came into it.
        let out = s.way_out(Pill {
            r: p.radius + SKIN * 0.5,
            ..self.pill(p, self.feet)
        });
        self.feet += out;

        let walk = steer.walk.clamp_length_max(1.0);
        let push = walk.length();
        let turn = Quat::from_rotation_y(yaw);
        let way = (turn * Vec3::new(walk.x, 0.0, -walk.y)).normalize_or_zero();
        let low = p.ducks && self.grounded && push > 0.0 && self.is_low(p, s, way);
        self.crouch(p, steer.crouch || low, s);

        let top = if self.crouched && self.grounded {
            p.crouch_speed
        } else if push > 0.0 {
            // Between ahead and aside, on the ellipse.
            let ahead = if steer.sprint && walk.y > 0.0 && walk.x.abs() <= walk.y {
                p.sprint.max(p.speed)
            } else {
                p.speed
            };
            let d = walk / push;
            let y = d.y * if d.y >= 0.0 { ahead } else { p.speed * p.back };
            Vec2::new(d.x * p.speed * p.aside, y).length()
        } else {
            0.0
        } * push;

        // Asked for anew, or held.
        self.asked = if steer.jump && (p.hop || !self.was_asked) {
            0.0
        } else {
            self.asked + DT
        };
        let let_go = self.was_asked && !steer.jump;
        self.was_asked = steer.jump;

        let mut v = self.velocity;
        if self.grounded {
            self.off_ground = 0.0;
            self.air_jumps = p.air_jumps;
            let speed = v.xz().length();
            if speed > 0.0 {
                // Under this it slows as if it went this fast, so that it stops.
                let drop = speed.max(p.speed * 0.36) * p.friction * DT;
                let k = (speed - drop).max(0.0) / speed;
                v.x *= k;
                v.z *= k;
            }
            v = accelerate(v, way, top, p.accel * top * DT);
        } else {
            self.off_ground += DT;
            v = accelerate(v, way, top, p.air * push * DT);
        }

        let wants = self.asked <= if p.hop { 0.0 } else { p.buffer };
        let ground = self.off_ground <= p.coyote && !self.jumping;
        if wants && (ground || (self.air_jumps > 0 && self.asked == 0.0)) {
            if !ground {
                self.air_jumps -= 1;
            }
            v.y = p.jump_speed();
            self.leave();
            self.jumping = true;
            self.asked = f32::MAX;
            tell(Beat::Jumped { in_air: !ground });
        } else if let_go && self.jumping && v.y > 0.0 {
            v.y *= 1.0 - p.jump_cut.clamp(0.0, 1.0);
        }
        if !self.grounded {
            v.y = (v.y - p.gravity * DT).max(-60.0);
        }
        self.velocity = v;

        if self.grounded {
            self.walk(p, s);
        } else {
            // Halfway between its speed before and after, so that a jump is as
            // high as was asked for.
            self.fly(p, s, p.gravity * DT * 0.5, &mut tell);
        }

        // Steps come with the ground covered, longer ones at speed.
        if self.grounded {
            let went = (self.feet - self.before - out).xz().length();
            let long = 0.7 + 0.2 * went * HZ;
            let was = self.stride;
            self.stride += went / long;
            if self.stride.floor() > was.floor() {
                tell(Beat::Step {
                    left: self.stride.floor() as i64 % 2 == 0,
                });
            }
        }
        let eased = (DT * 8.0).min(1.0);
        let to = f32::from(self.crouched);
        self.duck += (to - self.duck).clamp(-eased, eased);
        self.lag *= (-16.0 * DT).exp();
    }

    /// Whether the way ahead is too low to walk and high enough to duck under.
    fn is_low(&self, p: &Player, s: &Solids, way: Vec3) -> bool {
        const AHEAD: f32 = 0.35;
        let r = p.radius;
        // Its head, where it is when it stands.
        let head = self.feet + Vec3::Y * (p.height - r);
        let head = Pill {
            a: head,
            b: head,
            r,
        };
        if s.sweep(head, way * AHEAD).is_none() {
            return false;
        }
        // And all of it ducked, but for what a step would clear.
        let over = (p.step * 0.6).min(p.crouch_height * 0.4);
        let feet = self.feet + Vec3::Y * over;
        let body = Pill::standing(feet, r, p.crouch_height - over);
        s.sweep(body, way * (AHEAD + r)).is_none()
    }

    fn crouch(&mut self, p: &Player, want: bool, s: &Solids) {
        let lift = (p.height - p.crouch_height).max(0.0);
        if want && !self.crouched {
            self.crouched = true;
            if !self.grounded {
                // In the air the legs come up and the head stays.
                self.feet.y += lift;
                self.before.y += lift;
                self.duck = 1.0;
            }
        } else if !want && self.crouched {
            let mut pill = self.pill(p, self.feet);
            pill.r -= SKIN * 0.5;
            if self.grounded {
                // Up where the head fits.
                if s.sweep(pill, Vec3::Y * lift).is_none() {
                    self.crouched = false;
                }
            } else if s.sweep(pill, Vec3::NEG_Y * lift).is_none() {
                self.crouched = false;
                self.feet.y -= lift;
                self.before.y -= lift;
                self.duck = 0.0;
            } else if s.sweep(pill, Vec3::Y * lift).is_none() {
                self.crouched = false;
            }
        }
    }

    /// Over the ground: along slopes, up steps, and down them without a fall.
    fn walk(&mut self, p: &Player, s: &Solids) {
        self.velocity.y = 0.0;
        let want = self.velocity.xz() * DT;
        let mut left = want;
        let mut wall: Option<Vec2> = None;
        for _ in 0..4 {
            if left.length_squared() < 1e-12 {
                break;
            }
            let d = Vec3::new(left.x, 0.0, left.y);
            let Some(hit) = s.sweep(self.pill(p, self.feet), d) else {
                self.feet += d;
                break;
            };
            let gone = (hit.distance / d.length()).clamp(0.0, 1.0);
            self.feet += d * gone;
            left *= 1.0 - gone;
            if left.length_squared() < 1e-12 {
                break;
            }
            // Up it: a step, or the foot of a slope.
            if let Some(up) = self.climb(p, s, left) {
                self.feet = up;
                break;
            }
            // Along it.
            let n = Vec2::new(hit.normal.x, hit.normal.z).normalize_or_zero();
            if n == Vec2::ZERO {
                break;
            }
            let along = left - n * left.dot(n).min(0.0);
            self.velocity -= {
                let v = self.velocity.xz();
                let into = n * v.dot(n).min(0.0);
                Vec3::new(into.x, 0.0, into.y)
            };
            // In a corner.
            if wall.is_some_and(|w| along.dot(w) < -1e-6) {
                self.velocity = Vec3::ZERO;
                break;
            }
            wall = Some(n);
            left = along;
        }

        // And stay on it.
        let reach = p.step.max(0.05);
        let under = s
            .sweep(self.pill(p, self.feet), Vec3::NEG_Y * reach)
            .filter(|hit| self.stands(p, s, hit).is_some());
        let Some(hit) = under else {
            self.grounded = false;
            self.on = None;
            return;
        };
        self.feet.y -= hit.distance;
        self.stand_on(s, hit.entity);
        // A slope is smooth already; a step down is not.
        if hit.distance > p.slope.to_radians().tan() * want.length() + 0.02 {
            self.lag -= hit.distance;
        }
    }

    /// Where it ends up by going up what is in its way, if it can.
    fn climb(&mut self, p: &Player, s: &Solids, left: Vec2) -> Option<Vec3> {
        let pill = self.pill(p, self.feet);
        let up = s
            .sweep(pill, Vec3::Y * p.step)
            .map_or(p.step, |h| (h.distance - 1e-3).max(0.0));
        if up < 1e-3 {
            return None;
        }
        let d = Vec3::new(left.x, 0.0, left.y);
        let high = self.feet + Vec3::Y * up;
        let on = s
            .sweep(self.pill(p, high), d)
            .map_or(1.0, |h| (h.distance / d.length()).clamp(0.0, 1.0));
        if on < 0.05 {
            return None;
        }
        let over = high + d * on;
        let hit = s.sweep(self.pill(p, over), Vec3::NEG_Y * (up + 1e-3))?;
        self.stands(p, s, &hit)?;
        // A foot on a lip over its reach is not up it yet, and never will be.
        if hit.at.y > self.feet.y + p.step + SKIN {
            return None;
        }
        let end = over - Vec3::Y * hit.distance;
        let rise = end.y - self.feet.y;
        // Up a slope this is smooth already; onto a flat top it is a step.
        let out = Vec3::new(d.x, 0.0, d.z).normalize_or_zero() * 0.02;
        let top = s.ray(hit.at + out + Vec3::Y * 0.05, Dir3::NEG_Y, 0.1);
        if top.is_none_or(|t| t.normal.y > 0.99)
            || rise > p.slope.to_radians().tan() * left.length() + 0.005
        {
            self.lag += rise;
        }
        Some(end)
    }

    /// Through the air, sliding along what it meets, until it lands.
    fn fly(&mut self, p: &Player, s: &Solids, half: f32, tell: &mut impl FnMut(Beat)) {
        let mut left = (self.velocity + Vec3::Y * half) * DT;
        let mut met: [Vec3; 4] = [Vec3::ZERO; 4];
        for i in 0..4 {
            if left.length_squared() < 1e-12 {
                break;
            }
            let Some(hit) = s.sweep(self.pill(p, self.feet), left) else {
                self.feet += left;
                break;
            };
            let long = left.length();
            self.feet += left * (hit.distance / long).clamp(0.0, 1.0);
            left *= 1.0 - (hit.distance / long).clamp(0.0, 1.0);
            if self.velocity.y <= 0.0 && self.stands(p, s, &hit).is_some() {
                let speed = -self.velocity.y;
                self.velocity.y = 0.0;
                self.grounded = true;
                self.jumping = false;
                self.stand_on(s, hit.entity);
                tell(Beat::Landed { speed });
                return;
            }
            let mut n = hit.normal;
            let flat = Vec3::new(n.x, 0.0, n.z).normalize_or(n);
            let clip = |v: Vec3, n: Vec3| v - n * v.dot(n).min(0.0);
            // A run at a face too steep to stand on doesn't carry it up it.
            if n.y > 0.0 && clip(self.velocity, n).y > self.velocity.y.max(0.0) {
                n = flat;
            }
            self.velocity = clip(self.velocity, n);
            left = clip(left, n);
            // Between two faces it goes along the crease.
            for m in &met[..i] {
                if left.dot(*m) < -1e-7 {
                    let crease = m.cross(n).normalize_or_zero();
                    left = crease * left.dot(crease);
                    self.velocity = crease * self.velocity.dot(crease);
                }
            }
            met[i] = n;
        }
    }

    pub(crate) fn stand_on(&mut self, s: &Solids, e: Entity) {
        self.on = s.place(e).map(|at| (e, at));
    }

    /// Where it is drawn, `k` of the way through a tick.
    pub(crate) fn between(&self, k: f32) -> Vec3 {
        self.before.lerp(self.feet, k) - Vec3::Y * self.lag
    }

    /// The eye over the feet.
    pub(crate) fn eye(&self, p: &Player) -> f32 {
        let d = self.duck * self.duck * (3.0 - 2.0 * self.duck);
        p.eye + (p.crouch_eye - p.eye) * d
    }
}

/// Toward `top` along `way`, gaining at most `by`: and never faster for it than
/// the greater of that and what it had, so that no wiggle of the mouse is
/// faster than a run.
fn accelerate(v: Vec3, way: Vec3, top: f32, by: f32) -> Vec3 {
    let add = top - v.dot(way);
    if way == Vec3::ZERO || add <= 0.0 {
        return v;
    }
    let to = v.xz() + way.xz() * by.min(add);
    let most = v.xz().length().max(top);
    let to = to.clamp_length_max(most);
    Vec3::new(to.x, v.y, to.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::Tri;

    fn block(out: &mut Vec<Tri>, lo: Vec3, hi: Vec3) {
        let c = |i: usize| {
            Vec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            )
        };
        for q in [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ] {
            out.push([c(q[0]), c(q[1]), c(q[2])]);
            out.push([c(q[0]), c(q[2]), c(q[3])]);
        }
    }

    fn floor() -> Vec<Tri> {
        let mut t = vec![];
        block(
            &mut t,
            Vec3::new(-50.0, -1.0, -50.0),
            Vec3::new(50.0, 0.0, 50.0),
        );
        t
    }

    /// A ramp up −Z from the origin, of so many degrees, 4 m wide.
    fn ramp(out: &mut Vec<Tri>, deg: f32, long: f32) {
        let h = long * deg.to_radians().tan();
        let (a, b) = (Vec3::new(-2.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0));
        let (c, d) = (Vec3::new(-2.0, h, -long), Vec3::new(2.0, h, -long));
        out.push([a, b, d]);
        out.push([a, d, c]);
    }

    fn at(x: f32, y: f32, z: f32) -> Body {
        let mut b = Body::default();
        b.put(Vec3::new(x, y, z));
        b
    }

    const AHEAD: Steer = Steer {
        walk: Vec2::Y,
        jump: false,
        crouch: false,
        sprint: false,
    };

    fn run(b: &mut Body, p: &Player, steer: Steer, s: &Solids, secs: f32) -> Vec<Beat> {
        let mut beats = vec![];
        for _ in 0..(secs * HZ) as usize {
            b.tick(p, &steer, 0.0, s, |x| beats.push(x));
            assert!(b.feet.is_finite() && b.velocity.is_finite());
        }
        beats
    }

    #[test]
    fn it_runs_at_its_speed_and_stops() {
        let s = Solids::of(floor());
        for p in [Player::shooter(), Player::survival(), Player::platformer()] {
            let mut b = at(0.0, 0.3, 0.0);
            run(&mut b, &p, Steer::default(), &s, 0.5);
            assert!(b.grounded && b.feet.y.abs() < 0.002, "{}", b.feet.y);
            run(&mut b, &p, AHEAD, &s, 1.5);
            assert!((b.speed() - p.speed).abs() < 0.05, "{}", b.speed());
            assert!(b.velocity.z < 0.0, "ahead is −Z");
            run(
                &mut b,
                &p,
                Steer {
                    sprint: true,
                    ..AHEAD
                },
                &s,
                1.5,
            );
            assert!((b.speed() - p.sprint).abs() < 0.05, "{}", b.speed());
            run(&mut b, &p, Steer::default(), &s, 1.0);
            assert_eq!(b.speed(), 0.0);
            assert!(b.grounded && b.feet.y.abs() < 0.002);
        }
    }

    #[test]
    fn a_jump_is_as_high_as_it_says() {
        let s = Solids::of(floor());
        for p in [Player::shooter(), Player::survival(), Player::platformer()] {
            let mut b = at(0.0, 0.0, 0.0);
            run(&mut b, &p, Steer::default(), &s, 0.2);
            let mut top: f32 = 0.0;
            let up = Steer {
                jump: true,
                ..default()
            };
            let mut beats = vec![];
            for _ in 0..(1.0 * HZ) as usize {
                b.tick(&p, &up, 0.0, &s, |x| beats.push(x));
                top = top.max(b.feet.y);
                if b.grounded {
                    break;
                }
            }
            assert!((top - p.jump).abs() < 0.02, "{top} for {}", p.jump);
            assert_eq!(beats[0], Beat::Jumped { in_air: false });
        }
    }

    #[test]
    fn held_it_jumps_once_or_hops() {
        let s = Solids::of(floor());
        let up = Steer {
            jump: true,
            ..default()
        };
        let jumps = |p: &Player| {
            let mut b = at(0.0, 0.0, 0.0);
            run(&mut b, p, Steer::default(), &s, 0.2);
            run(&mut b, p, up, &s, 4.0)
                .iter()
                .filter(|b| matches!(b, Beat::Jumped { .. }))
                .count()
        };
        assert_eq!(jumps(&Player::survival()), 1);
        assert!(jumps(&Player::shooter()) >= 2);
        assert_eq!(jumps(&Player::platformer()), 1);
    }

    #[test]
    fn a_short_press_is_a_short_jump_and_there_is_a_second() {
        let s = Solids::of(floor());
        let p = Player::platformer();
        let up = Steer {
            jump: true,
            ..default()
        };
        let mut b = at(0.0, 0.0, 0.0);
        run(&mut b, &p, Steer::default(), &s, 0.2);
        run(&mut b, &p, up, &s, 0.06);
        let mut top: f32 = 0.0;
        for _ in 0..120 {
            b.tick(&p, &Steer::default(), 0.0, &s, |_| ());
            top = top.max(b.feet.y);
        }
        assert!(top < p.jump * 0.6, "{top}");
        // Twice, and not three times.
        let mut beats = run(&mut b, &p, up, &s, 0.15);
        beats.extend(run(&mut b, &p, Steer::default(), &s, 0.05));
        beats.extend(run(&mut b, &p, up, &s, 0.1));
        beats.extend(run(&mut b, &p, Steer::default(), &s, 0.05));
        beats.extend(run(&mut b, &p, up, &s, 0.05));
        let jumps: Vec<_> = beats
            .iter()
            .filter(|b| matches!(b, Beat::Jumped { .. }))
            .collect();
        assert_eq!(
            jumps,
            [
                &Beat::Jumped { in_air: false },
                &Beat::Jumped { in_air: true }
            ]
        );
    }

    #[test]
    fn a_jump_just_off_an_edge_counts_and_one_just_before_landing() {
        let mut t = vec![];
        block(
            &mut t,
            Vec3::new(-5.0, -1.0, -2.0),
            Vec3::new(5.0, 0.0, 5.0),
        );
        let s = Solids::of(t);
        let p = Player::survival();
        let mut b = at(0.0, 0.0, 0.0);
        while !b.grounded {
            b.tick(&p, &AHEAD, 0.0, &s, |_| ());
        }
        while b.grounded {
            b.tick(&p, &AHEAD, 0.0, &s, |_| ());
        }
        let mut late = b;
        run(&mut b, &p, AHEAD, &s, 0.05);
        let jump = Steer {
            jump: true,
            ..AHEAD
        };
        assert!(!run(&mut b, &p, jump, &s, 0.02).is_empty());
        run(&mut late, &p, AHEAD, &s, 0.2);
        assert!(run(&mut late, &p, jump, &s, 0.02).is_empty());
        // Asked for a moment before the floor.
        let s = Solids::of(floor());
        let mut b = at(0.0, 1.0, 0.0);
        while b.feet.y > 0.3 {
            b.tick(&p, &Steer::default(), 0.0, &s, |_| ());
        }
        let up = Steer {
            jump: true,
            ..default()
        };
        let mut beats = run(&mut b, &p, up, &s, 0.02);
        beats.extend(run(&mut b, &p, Steer::default(), &s, 0.1));
        assert!(beats.contains(&Beat::Jumped { in_air: false }), "{beats:?}");
    }

    #[test]
    fn stairs_are_walked_up_and_down_and_a_wall_is_not() {
        let p = Player::shooter();
        for rise in [0.15, 0.3, 0.45] {
            let mut t = floor();
            for i in 0..8 {
                block(
                    &mut t,
                    Vec3::new(-2.0, 0.0, -20.0),
                    Vec3::new(2.0, rise * (i + 1) as f32, -3.0 - 0.35 * i as f32),
                );
            }
            let s = Solids::of(t);
            let mut b = at(0.1, 0.0, 0.0);
            let beats = run(&mut b, &p, AHEAD, &s, 2.0);
            assert!(
                (b.feet.y - rise * 8.0).abs() < 0.01,
                "{rise}: {} at {}",
                b.feet.y,
                b.feet.z
            );
            assert!(
                beats
                    .iter()
                    .filter(|b| matches!(b, Beat::Landed { .. }))
                    .count()
                    <= 1,
                "never off the ground"
            );
            // And at a good pace.
            assert!(b.feet.z < -9.0, "{rise}: {}", b.feet.z);
            let back = Steer {
                walk: Vec2::NEG_Y,
                ..default()
            };
            let beats = run(&mut b, &p, back, &s, 2.5);
            assert!(b.feet.y.abs() < 0.01 && b.feet.z > -3.0);
            assert!(!beats.iter().any(|b| matches!(b, Beat::Landed { .. })));
        }
        let mut t = floor();
        block(
            &mut t,
            Vec3::new(-2.0, 0.0, -20.0),
            Vec3::new(2.0, 0.6, -3.0),
        );
        let s = Solids::of(t);
        let mut b = at(0.0, 0.0, 0.0);
        run(&mut b, &p, AHEAD, &s, 2.0);
        assert!(b.feet.y.abs() < 0.01, "{}", b.feet.y);
        assert!((b.feet.z + 3.0 - p.radius).abs() < 0.03, "{}", b.feet.z);
        // But over it with a jump.
        run(
            &mut b,
            &p,
            Steer {
                jump: true,
                ..AHEAD
            },
            &s,
            0.3,
        );
        run(&mut b, &p, AHEAD, &s, 1.5);
        assert!((b.feet.y - 0.6).abs() < 0.01);
    }

    #[test]
    fn a_step_is_drawn_smoothly() {
        let mut t = floor();
        block(
            &mut t,
            Vec3::new(-2.0, 0.0, -20.0),
            Vec3::new(2.0, 0.4, -2.0),
        );
        let s = Solids::of(t);
        let p = Player::shooter();
        let mut b = at(0.0, 0.0, 0.0);
        let mut was = 0.0;
        for _ in 0..240 {
            b.tick(&p, &AHEAD, 0.0, &s, |_| ());
            let now = b.between(1.0).y;
            assert!((now - was).abs() < 0.07, "{was} to {now}");
            was = now;
        }
        assert!((was - 0.4).abs() < 0.01);
    }

    #[test]
    fn slopes() {
        let p = Player::shooter();
        let mut t = floor();
        ramp(&mut t, 30.0, 12.0);
        let s = Solids::of(t);
        let mut b = at(0.0, 0.0, 2.0);
        let beats = run(&mut b, &p, AHEAD, &s, 1.5);
        assert!(b.grounded && b.feet.y > 2.5, "{:?}", b.feet);
        assert!((b.speed() - p.speed).abs() < 0.1, "{}", b.speed());
        // Still on it, it stays.
        run(&mut b, &p, Steer::default(), &s, 1.0);
        let there = b.feet;
        run(&mut b, &p, Steer::default(), &s, 2.0);
        assert!(b.feet.distance(there) < 0.005, "{}", b.feet.distance(there));
        // Down it on its feet.
        let down = Steer {
            walk: Vec2::NEG_Y,
            ..default()
        };
        let after = run(&mut b, &p, down, &s, 2.0);
        assert!(b.feet.y.abs() < 0.01);
        assert!(!after.iter().any(|b| matches!(b, Beat::Landed { .. })));
        assert!(
            beats
                .iter()
                .filter(|b| matches!(b, Beat::Landed { .. }))
                .count()
                <= 1
        );

        // Too steep: not walked up, nor jumped up, and slid down.
        let mut t = floor();
        ramp(&mut t, 60.0, 12.0);
        let s = Solids::of(t);
        let mut b = at(0.0, 0.0, 2.0);
        run(&mut b, &p, AHEAD, &s, 2.0);
        assert!(b.feet.y < 0.3, "{:?}", b.feet);
        run(
            &mut b,
            &p,
            Steer {
                jump: true,
                ..AHEAD
            },
            &s,
            6.0,
        );
        assert!(b.feet.y < p.jump + 1.0, "{:?}", b.feet);
        let mut b = at(0.0, 9.0, -4.0);
        run(&mut b, &p, Steer::default(), &s, 3.0);
        assert!(
            b.grounded && b.feet.y.abs() < 0.01 && b.feet.z > -0.5,
            "{:?}",
            b.feet
        );
    }

    #[test]
    fn it_crouches_under_a_bar_and_stays_down_there() {
        let mut t = floor();
        block(
            &mut t,
            Vec3::new(-2.0, 1.4, -6.0),
            Vec3::new(2.0, 3.0, -2.0),
        );
        let s = Solids::of(t);
        let p = Player {
            ducks: false,
            ..Player::shooter()
        };
        let mut b = at(0.0, 0.0, 0.0);
        run(&mut b, &p, AHEAD, &s, 1.5);
        assert!(b.feet.z > -2.0, "its head is in the way");
        let low = Steer {
            crouch: true,
            ..AHEAD
        };
        run(&mut b, &p, low, &s, 0.8);
        assert!(b.feet.z < -2.5 && b.feet.z > -6.0);
        run(&mut b, &p, Steer::default(), &s, 0.5);
        assert!(b.crouched, "no room to stand");
        run(&mut b, &p, AHEAD, &s, 2.0);
        assert!(!b.crouched && b.feet.z < -6.4, "{:?}", b.feet);
    }

    /// Walked at from every side it would be, off its middle too, and with nothing
    /// held but the way.
    #[test]
    fn it_ducks_under_what_is_low_by_itself() {
        let mut t = floor();
        // An arch: two posts and a roof.
        for x in [-1.6, 1.6] {
            block(
                &mut t,
                Vec3::new(x - 0.35, 0.0, -5.0),
                Vec3::new(x + 0.35, 3.0, -2.0),
            );
        }
        block(
            &mut t,
            Vec3::new(-2.2, 1.4, -5.0),
            Vec3::new(2.2, 2.0, -2.0),
        );
        // A wall, a table and a bar at the chest, which are not for ducking.
        block(
            &mut t,
            Vec3::new(8.0, 0.0, -3.0),
            Vec3::new(12.0, 3.0, -2.0),
        );
        block(
            &mut t,
            Vec3::new(14.0, 0.0, -3.0),
            Vec3::new(18.0, 1.0, -2.0),
        );
        block(
            &mut t,
            Vec3::new(20.0, 0.9, -3.0),
            Vec3::new(24.0, 2.0, -2.0),
        );
        let s = Solids::of(t);
        for p in [Player::shooter(), Player::survival(), Player::platformer()] {
            for deg in [-25.0f32, -10.0, 0.0, 10.0, 25.0] {
                for x in [-0.7, 0.0, 0.7] {
                    let yaw = deg.to_radians();
                    // So that it comes to the mouth at `x`.
                    let mut b = at(x + 2.0 * yaw.tan(), 0.0, 0.0);
                    let (mut under, mut flips, mut was) = (false, 0, false);
                    for _ in 0..(4.0 * HZ) as usize {
                        b.tick(&p, &AHEAD, yaw, &s, |_| ());
                        under |= b.feet.z < -2.5 && b.feet.z > -4.5 && b.crouched;
                        flips += usize::from(b.crouched != was);
                        was = b.crouched;
                    }
                    assert!(
                        under && b.feet.z < -5.5 && !b.crouched,
                        "{deg} {x}: {:?}",
                        b.feet
                    );
                    assert_eq!(flips, 2, "down once and up once");
                }
            }
            for x in [10.0, 16.0, 22.0] {
                let mut b = at(x, 0.0, 0.0);
                for _ in 0..(1.5 * HZ) as usize {
                    b.tick(&p, &AHEAD, 0.0, &s, |_| ());
                    assert!(!b.crouched, "nothing to duck under at {x}");
                }
            }
        }
    }

    #[test]
    fn a_ceiling_stops_a_jump() {
        let mut t = floor();
        block(&mut t, Vec3::new(-5.0, 2.2, -5.0), Vec3::new(5.0, 3.0, 5.0));
        let s = Solids::of(t);
        let p = Player::shooter();
        let mut b = at(0.0, 0.0, 0.0);
        run(&mut b, &p, Steer::default(), &s, 0.1);
        let up = Steer {
            jump: true,
            ..default()
        };
        for _ in 0..600 {
            b.tick(&p, &up, 0.0, &s, |_| ());
            assert!(b.feet.y < 0.42, "{}", b.feet.y);
        }
    }

    /// Into every corner and wall, from everywhere, as fast as it can: it is
    /// never in anything, nor through it.
    #[test]
    fn nothing_gets_out_of_a_box() {
        let mut t = vec![];
        let (w, h) = (4.0, 6.0);
        block(&mut t, Vec3::new(-w, -0.1, -w), Vec3::new(w, 0.0, w));
        block(&mut t, Vec3::new(-w, h, -w), Vec3::new(w, h + 0.1, w));
        block(&mut t, Vec3::new(-w - 0.1, 0.0, -w), Vec3::new(-w, h, w));
        block(&mut t, Vec3::new(w, 0.0, -w), Vec3::new(w + 0.1, h, w));
        block(&mut t, Vec3::new(-w, 0.0, -w - 0.1), Vec3::new(w, h, -w));
        block(&mut t, Vec3::new(-w, 0.0, w), Vec3::new(w, h, w + 0.1));
        // And things in it.
        block(
            &mut t,
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(0.5, 0.45, 1.0),
        );
        block(&mut t, Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.3, 3.0, 2.5));
        ramp(&mut t, 40.0, 3.0);
        ramp(&mut t, 70.0, 2.0);
        let s = Solids::of(t);
        for p in [Player::shooter(), Player::platformer()] {
            let mut b = at(-3.0, 0.5, 3.0);
            let mut x = 1u32;
            let mut roll = move || {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x
            };
            let (mut steer, mut yaw) = (AHEAD, 0.0);
            for i in 0..60_000 {
                if i % 31 == 0 {
                    let r = roll();
                    yaw = (r % 628) as f32 * 0.01;
                    steer = Steer {
                        walk: Vec2::new((r >> 8 & 3) as f32 - 1.0, 1.0),
                        jump: r >> 12 & 1 == 0,
                        crouch: r >> 13 & 3 == 0,
                        sprint: r >> 15 & 1 == 0,
                    };
                    if r >> 16 & 15 == 0 {
                        b.push(Vec3::new(40.0, 20.0, -35.0) * ((r >> 20 & 3) as f32 - 1.5));
                    }
                }
                b.tick(&p, &steer, yaw, &s, |_| ());
                let f = b.feet;
                let m = w - p.radius + 0.02;
                assert!(
                    f.x.abs() < m
                        && f.z.abs() < m
                        && f.y > -0.02
                        && f.y < h - p.crouch_height + 0.02,
                    "{i}: {f}"
                );
            }
        }
    }

    #[test]
    fn no_wiggle_is_faster_than_a_run() {
        let s = Solids::of(floor());
        let p = Player::shooter();
        let mut b = at(0.0, 0.0, 0.0);
        let mut yaw: f32 = 0.0;
        for i in 0..2400 {
            yaw += if i / 30 % 2 == 0 { 0.02 } else { -0.02 };
            let steer = Steer {
                walk: Vec2::new(if i / 30 % 2 == 0 { -1.0 } else { 1.0 }, 1.0),
                jump: true,
                ..default()
            };
            b.tick(&p, &steer, yaw, &s, |_| ());
            assert!(b.speed() <= p.speed + 0.01, "{}", b.speed());
        }
    }

    #[test]
    fn steps_are_counted() {
        let s = Solids::of(floor());
        let mut b = at(0.0, 0.0, 0.0);
        let p = Player::shooter();
        let beats = run(&mut b, &p, AHEAD, &s, 3.0);
        let feet: Vec<bool> = beats
            .iter()
            .filter_map(|b| match b {
                Beat::Step { left } => Some(*left),
                _ => None,
            })
            .collect();
        assert!((7..=12).contains(&feet.len()), "{}", feet.len());
        assert!(feet.windows(2).all(|w| w[0] != w[1]), "a foot each");
    }
}
