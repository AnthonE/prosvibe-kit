//! The keyboard and mouse, a pad and a touchscreen, read into [`Steer`] and
//! [`Look`]. The sticks' shapes are oneshot's.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::picking::events::PointerPress;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::{Look, Player, Steer};

/// The keys, and how fast a mouse, a stick and a finger turn the view.
#[derive(Resource, Clone, Debug)]
pub struct Controls {
    /// Turn it off while a menu is up: the player stands, the view holds.
    pub enabled: bool,
    /// Take the mouse on a click, and turn the view with it only then. Esc
    /// gives it back. Off, every move of the mouse turns the view.
    pub grab: bool,

    pub ahead: Vec<KeyCode>,
    pub back: Vec<KeyCode>,
    pub left: Vec<KeyCode>,
    pub right: Vec<KeyCode>,
    pub jump: Vec<KeyCode>,
    pub crouch: Vec<KeyCode>,
    pub sprint: Vec<KeyCode>,

    /// Radians the view turns for a count of the mouse.
    pub mouse: f32,
    /// Radians a second with a pad's stick full over.
    pub pad: f32,
    /// Radians for a point of a finger's drag.
    pub finger: f32,
    /// Push up to look down.
    pub invert: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            enabled: true,
            grab: true,
            ahead: vec![KeyCode::KeyW, KeyCode::ArrowUp],
            back: vec![KeyCode::KeyS, KeyCode::ArrowDown],
            left: vec![KeyCode::KeyA, KeyCode::ArrowLeft],
            right: vec![KeyCode::KeyD, KeyCode::ArrowRight],
            jump: vec![KeyCode::Space],
            // Ctrl and W together close a browser's tab.
            crouch: if cfg!(target_arch = "wasm32") {
                vec![KeyCode::KeyC]
            } else {
                vec![KeyCode::ControlLeft, KeyCode::KeyC]
            },
            sprint: vec![KeyCode::ShiftLeft],
            mouse: 0.0016,
            pad: PI * 0.8,
            finger: 0.0055,
            invert: false,
        }
    }
}

/// The thumb on a touchscreen's left side, to draw a stick under. Its right
/// side turns the view, and a tap there jumps.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct TouchStick {
    /// Where the thumb came down, and where it is. In the window's points.
    pub from: Option<Vec2>,
    pub to: Vec2,
}

impl TouchStick {
    /// How far the thumb goes before the stick is full over.
    pub const REACH: f32 = 56.0;
}

/// Put it on a button of your UI that a finger presses while playing: fire, use.
/// That finger is the button's, and doesn't also jump, look or walk.
///
/// `.observe(|_: On<PointerPress>, ..| ..)` hears it as it comes down.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct TouchButton;

/// A finger that came down on a [`TouchButton`].
pub(crate) fn take_finger(
    press: On<PointerPress>,
    buttons: Query<(), With<TouchButton>>,
    parents: Query<&ChildOf>,
    mut f: ResMut<Fingers>,
    mut stick: ResMut<TouchStick>,
) {
    let PointerId::Touch(id) = press.pointer.id else {
        return;
    };
    let on = press.event_target();
    if std::iter::once(on)
        .chain(parents.iter_ancestors(on))
        .any(|e| buttons.contains(e))
        && !f.taken.contains(&id)
    {
        f.taken.push(id);
        f.taps.retain(|t| t.0 != id);
        if f.look.is_some_and(|l| l.0 == id) {
            f.look = None;
        }
        if f.walk == Some(id) {
            f.walk = None;
            stick.from = None;
        }
    }
}

/// A stick with a round dead middle, full a little before its rim.
fn push(v: Vec2, dead: f32, full: f32) -> Vec2 {
    let far = v.length();
    if far <= dead {
        return Vec2::ZERO;
    }
    v / far * ((far - dead) / (full - dead)).min(1.0)
}

/// How far a stick held hard over for `t` seconds has turned the view, in
/// seconds at its plain speed: one for one, then faster.
fn swept(t: f32) -> f32 {
    let u = ((t - 0.12) / 0.35).max(0.0);
    let ramp = if u < 1.0 { u * u * 0.5 } else { u - 0.5 };
    t + 0.6 * 0.35 * ramp
}

/// The mouse, taken on a click and let go on Esc.
pub(crate) fn grab(
    controls: Res<Controls>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    players: Query<&Player>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut had: Local<bool>,
) {
    let Ok(mut c) = cursor.single_mut() else {
        return;
    };
    let locked = c.grab_mode != CursorGrabMode::None;
    let here = players.iter().any(|p| p.controlled);
    let free = !controls.enabled || !controls.grab || !here || keys.just_pressed(KeyCode::Escape);
    if locked && *had && free {
        c.grab_mode = CursorGrabMode::None;
        c.visible = true;
        *had = false;
    } else if !locked && !free && mouse.just_pressed(MouseButton::Left) {
        c.grab_mode = CursorGrabMode::Locked;
        c.visible = false;
        *had = true;
    } else {
        *had &= locked;
    }
}

/// A browser keeps Esc for itself and Bevy never hears that the mouse was let
/// go. Put right here, or the next click wouldn't take it again.
#[derive(Default)]
pub(crate) struct Lock {
    wanting: u32,
    held: bool,
}

impl Lock {
    /// Whether to let go: the browser took the mouse back, or never gave it.
    fn step(&mut self, want: bool, has: bool) -> bool {
        if !want {
            *self = Self::default();
            return false;
        }
        self.wanting += 1;
        if has {
            // The end of the last one isn't the start of this one.
            self.held |= self.wanting > 4;
            return false;
        }
        self.held || self.wanting > 30
    }
}

fn browser_has() -> Option<bool> {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window()
        .and_then(|w| w.document())
        .map(|d| d.pointer_lock_element().is_some());
    #[cfg(not(target_arch = "wasm32"))]
    None
}

pub(crate) fn follow_browser(
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut lock: Local<Lock>,
) {
    let (Some(has), Ok(mut c)) = (browser_has(), cursor.single_mut()) else {
        return;
    };
    let want = c.grab_mode != CursorGrabMode::None;
    if lock.step(want, has) {
        c.grab_mode = CursorGrabMode::None;
        c.visible = true;
    }
}

/// What the fingers are doing.
#[derive(Resource, Default)]
pub(crate) struct Fingers {
    walk: Option<u64>,
    /// Down on something else: a button, a menu.
    taken: Vec<u64>,
    look: Option<(u64, Vec2)>,
    /// One that may be a tap: how long it has been down, and how far it went.
    taps: Vec<(u64, Vec2, f32, f32)>,
    /// Seconds a tap's jump is still held.
    jump: f32,
    /// How long a pad's stick has been hard over.
    over: f32,
}

pub(crate) fn read(
    time: Res<Time<Real>>,
    controls: Res<Controls>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    pads: Query<&Gamepad>,
    mut touches: MessageReader<TouchInput>,
    window: Query<(&Window, &CursorOptions), With<PrimaryWindow>>,
    mut stick: ResMut<TouchStick>,
    mut f: ResMut<Fingers>,
    mut players: Query<(&Player, &mut Steer, &mut Look)>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut walk = Vec2::ZERO;
    let mut turn = Vec2::ZERO;
    let (mut jump, mut crouch, mut sprint) = (false, false, false);
    let (width, locked) = window.single().map_or((0.0, false), |(w, c)| {
        (w.width(), c.grab_mode != CursorGrabMode::None)
    });

    // Fingers, followed even while it is off, so that none is left down.
    f.jump -= dt;
    for t in &mut f.taps {
        t.2 += dt;
    }
    for t in touches.read() {
        // One that came down on a menu is the menu's until it lifts, even if that
        // closes it: Play isn't a jump.
        if t.phase == TouchPhase::Started && !controls.enabled && !f.taken.contains(&t.id) {
            f.taken.push(t.id);
        }
        if f.taken.contains(&t.id) {
            if matches!(t.phase, TouchPhase::Ended | TouchPhase::Canceled) {
                f.taken.retain(|i| *i != t.id);
            }
            continue;
        }
        match t.phase {
            TouchPhase::Started => {
                if t.position.x < width * 0.45 && f.walk.is_none() {
                    f.walk = Some(t.id);
                    stick.from = Some(t.position);
                    stick.to = t.position;
                } else {
                    f.look.get_or_insert((t.id, t.position));
                    f.taps.push((t.id, t.position, 0.0, 0.0));
                }
            }
            TouchPhase::Moved => {
                if f.walk == Some(t.id) {
                    stick.to = t.position;
                    // Past its reach the stick comes along.
                    if let Some(from) = &mut stick.from {
                        let d = t.position - *from;
                        let long = d.length();
                        if long > TouchStick::REACH * 1.3 {
                            *from += d / long * (long - TouchStick::REACH * 1.3);
                        }
                    }
                }
                if let Some((id, was)) = &mut f.look {
                    if *id == t.id {
                        turn += (t.position - *was) * Vec2::new(1.0, -1.0) * controls.finger;
                        *was = t.position;
                    }
                }
                for tap in &mut f.taps {
                    if tap.0 == t.id {
                        tap.3 = tap.3.max(tap.1.distance(t.position));
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                if f.walk == Some(t.id) {
                    f.walk = None;
                    stick.from = None;
                }
                if f.look.is_some_and(|l| l.0 == t.id) {
                    f.look = None;
                }
                let tapped = f
                    .taps
                    .iter()
                    .any(|a| a.0 == t.id && a.2 < 0.25 && a.3 < 14.0);
                if tapped && t.phase == TouchPhase::Ended {
                    f.jump = 0.15;
                }
                f.taps.retain(|a| a.0 != t.id);
            }
        }
    }
    if let Some(from) = stick.from {
        let d = (stick.to - from) * Vec2::new(1.0, -1.0) / TouchStick::REACH;
        walk += push(d, 0.14, 0.9);
        // Pushed well past its rim.
        sprint |= d.length() > 1.15;
    }
    jump |= f.jump > 0.0;

    if !controls.enabled {
        for (p, mut steer, _) in &mut players {
            if p.controlled {
                steer.set_if_neq(Steer::default());
            }
        }
        return;
    }

    let held = |k: &[KeyCode]| k.iter().any(|k| keys.pressed(*k) || keys.just_pressed(*k));
    let axis = |a: &[KeyCode], b: &[KeyCode]| f32::from(held(a)) - f32::from(held(b));
    walk += Vec2::new(
        axis(&controls.right, &controls.left),
        axis(&controls.ahead, &controls.back),
    );
    jump |= held(&controls.jump);
    crouch |= held(&controls.crouch);
    sprint |= held(&controls.sprint);
    if locked || !controls.grab {
        turn += motion.delta * Vec2::new(1.0, -1.0) * controls.mouse;
    }

    let mut over = 0.0;
    for pad in &pads {
        walk += push(pad.left_stick(), 0.18, 0.95);
        let v = push(pad.right_stick(), 0.18, 0.95);
        let side = if v.x.abs() > 0.9 {
            over = f.over + dt;
            swept(over) - swept(f.over)
        } else {
            dt
        };
        // The square of the push: a small one aims.
        turn += v * v.length() * Vec2::new(side, 0.6 * dt) * controls.pad;
        let on = |b| pad.pressed(b) || pad.just_pressed(b);
        jump |= on(GamepadButton::South);
        crouch |= on(GamepadButton::East);
        sprint |= on(GamepadButton::LeftThumb) || on(GamepadButton::LeftTrigger);
    }
    f.over = over;
    if controls.invert {
        turn.y = -turn.y;
    }

    let walk = walk.clamp_length_max(1.0);
    for (p, mut steer, mut look) in &mut players {
        if !p.controlled {
            continue;
        }
        steer.set_if_neq(Steer {
            walk,
            jump,
            crouch,
            sprint,
        });
        if turn != Vec2::ZERO {
            look.yaw = (look.yaw - turn.x).rem_euclid(PI * 2.0);
            look.pitch = (look.pitch + turn.y).clamp(-FRAC_PI_2 + 0.02, FRAC_PI_2 - 0.02);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_is_the_same_at_any_frame_rate() {
        let turned = |fps: f32| {
            let mut t = 0.0;
            let mut sum = 0.0;
            for _ in 0..fps as usize {
                sum += swept(t + 1.0 / fps) - swept(t);
                t += 1.0 / fps;
            }
            sum
        };
        assert!((turned(30.0) - turned(144.0)).abs() < 1e-3);
        assert!(turned(60.0) > 1.2, "and faster, held over");
    }

    #[test]
    fn a_stick_at_rest_is_at_rest() {
        assert_eq!(push(Vec2::new(0.1, 0.1), 0.18, 0.95), Vec2::ZERO);
        assert_eq!(push(Vec2::X, 0.18, 0.95), Vec2::X);
        assert!(push(Vec2::new(0.25, 0.0), 0.18, 0.95).x < 0.1);
    }

    #[test]
    fn a_browser_that_takes_the_mouse_back_is_heard() {
        let mut l = Lock::default();
        assert!(!l.step(true, false), "asked for, not here yet");
        for _ in 0..10 {
            assert!(!l.step(true, true));
        }
        assert!(l.step(true, false));
        let mut l = Lock::default();
        assert!((0..40).any(|_| l.step(true, false)), "never given");
        assert!(!l.step(false, false));
    }
}
