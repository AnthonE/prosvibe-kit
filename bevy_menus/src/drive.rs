//! Keys, a pad and the pointer, into one focus.

use bevy::input::touch::TouchInput;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorMoved, CursorOptions, PrimaryWindow};

use crate::{keys, Act, Menu, MenuBeat, MenuPressed, Menus, Settings, Value, What};

/// A stick past this is a push.
const STICK: f32 = 0.55;
/// A held direction goes again after this, and then this often.
const FIRST_S: f32 = 0.35;
const AGAIN_S: f32 = 0.09;

#[derive(Default)]
pub(crate) struct Drive {
    held: IVec2,
    next: f32,
    /// Seconds in which Esc is not heard: the browser's own just was.
    deaf: f32,
    /// The mouse was locked, and is to be again.
    had: bool,
    /// It is the game's again as soon as it can be had.
    owed: bool,
    /// The browser gave the lock that was asked for.
    given: bool,
    was_open: bool,
    /// We stopped the clock.
    stopped: bool,
    turn: u32,
}

/// Whether the page has the mouse. `None` is no browser.
fn browser_has() -> Option<bool> {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window()
        .and_then(|w| w.document())
        .map(|d| d.pointer_lock_element().is_some());
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Whether a browser would give the mouse if it were asked now: only just after a
/// click or a key, and Esc is not one. Asked at another time it throws.
fn may_lock() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        // A browser without it is asked, and may say no.
        let Some(w) = web_sys::window() else {
            return false;
        };
        let active = w.navigator().user_activation();
        let there: &web_sys::wasm_bindgen::JsValue = active.as_ref();
        there.is_undefined() || active.is_active()
    }
    #[cfg(not(target_arch = "wasm32"))]
    true
}

/// What a press of the focused row does, and what left and right do.
struct Hand<'a> {
    menus: &'a mut Menus,
    settings: &'a mut Settings,
    pressed: Vec<MenuPressed>,
    quit: bool,
}

impl Hand<'_> {
    fn what(&self, i: usize) -> Option<What> {
        let page = self.menus.pages.last()?;
        Some(page.menu.rows.get(i)?.what.clone())
    }

    fn focus(&mut self, i: usize) {
        let Some(page) = self.menus.pages.last_mut() else {
            return;
        };
        let ok = page.menu.rows.get(i).is_some_and(|r| r.what.takes_focus());
        if ok && page.focus != i {
            page.focus = i;
            self.menus.listening = false;
            self.menus.beats.push(MenuBeat::Moved);
        }
    }

    /// The next row that takes it, round the end.
    fn step(&mut self, by: i32) {
        let Some(page) = self.menus.pages.last() else {
            return;
        };
        let n = page.menu.rows.len() as i32;
        let mut i = page.focus as i32;
        for _ in 0..n {
            i = (i + by).rem_euclid(n);
            if page.menu.rows[i as usize].what.takes_focus() {
                break;
            }
        }
        if n > 0 {
            self.menus.keyed = true;
            self.focus(i as usize);
        }
    }

    fn set(&mut self, id: &str, to: Value) {
        // Told as changed only when it is.
        if self.settings.get(id) != Some(to) && self.settings.set(id, to) {
            self.menus.beats.push(MenuBeat::Changed);
        }
    }

    fn adjust(&mut self, i: usize, by: i32) {
        match self.what(i) {
            Some(What::Slider { id, lo, hi }) => {
                let step = (hi - lo) / 20.0;
                // On to the next whole step, wherever it was left.
                let at = (self.settings.number(&id) - lo) / step;
                let to = if by > 0 {
                    (at + 1e-3).floor() + 1.0
                } else {
                    (at - 1e-3).ceil() - 1.0
                };
                self.set(&id, Value::Number(tidy(lo + to * step, hi - lo)));
            }
            Some(What::Toggle(id)) => self.set(&id, Value::On(by > 0)),
            Some(What::Choice { id, of }) => {
                let n = of.len() as i32;
                let to = (self.settings.pick(&id) as i32 + by).rem_euclid(n);
                self.set(&id, Value::Pick(to as usize));
            }
            Some(w) if w.is_button() => self.step(by),
            _ => {}
        }
    }

    fn slide(&mut self, i: usize, k: f32) {
        if let Some(What::Slider { id, lo, hi }) = self.what(i) {
            let k = (k.clamp(0.0, 1.0) * 100.0).round() / 100.0;
            self.set(&id, Value::Number(tidy(lo + k * (hi - lo), hi - lo)));
        }
    }

    fn press(&mut self, i: usize) {
        let Some(what) = self.what(i) else { return };
        if what.is_button() {
            self.menus.beats.push(MenuBeat::Pressed);
        }
        // Yes, to what was asked.
        let asked = self.menus.pages.last().and_then(|p| p.yes.clone());
        match (what, asked) {
            (What::Button { .. }, Some(What::Reset)) => {
                self.settings.reset();
                self.menus.back();
            }
            (What::Button { .. }, Some(What::Ask { id, .. })) => {
                self.menus.back();
                self.pressed.push(MenuPressed { id });
            }
            (What::Button { id, close }, _) => {
                self.pressed.push(MenuPressed { id });
                if close {
                    self.menus.close();
                }
            }
            (What::Open(name), _) => self.menus.open(&name),
            (What::Back, _) => self.menus.back(),
            (What::Quit, _) => self.quit = true,
            (w @ What::Ask { .. }, _) => {
                let What::Ask { question, .. } = &w else {
                    return;
                };
                self.ask(question.clone(), w.clone());
            }
            (What::Reset, _) => {
                self.ask("Put every setting back as it was?".into(), What::Reset);
            }
            (What::Toggle(id), _) => {
                let on = self.settings.on(&id);
                self.set(&id, Value::On(!on));
            }
            (What::Choice { .. }, _) => self.adjust(i, 1),
            (What::Key(_), _) => self.menus.listening = true,
            (What::Slider { .. } | What::Label | What::Text, _) => {}
        }
    }

    fn ask(&mut self, question: String, yes: What) {
        let menu = Menu::new(question).button("Yes", "").back("No");
        self.menus.show("ask".into(), menu, Some(yes));
    }
}

/// Without the dust of the sums: 0.35, and not 0.34999999.
fn tidy(v: f32, span: f32) -> f32 {
    let places = 10f32.powi((3.0 - span.log10().ceil()).clamp(0.0, 6.0) as i32);
    (v * places).round() / places
}

pub(crate) fn drive(
    time: Res<Time<Real>>,
    mut clock: ResMut<Time<Virtual>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    mut touches: MessageReader<TouchInput>,
    mut moves: MessageReader<CursorMoved>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut menus: ResMut<Menus>,
    mut settings: ResMut<Settings>,
    mut presses: MessageWriter<MenuPressed>,
    mut beats: MessageWriter<MenuBeat>,
    mut exit: MessageWriter<AppExit>,
    mut s: Local<Drive>,
) {
    let m = menus.bypass_change_detection();
    let dt = time.delta_secs().min(0.1);
    s.deaf -= dt;

    let clicked = mouse.just_pressed(MouseButton::Left);
    // What was last used.
    if moves.read().count() > 0 || mouse.get_just_pressed().next().is_some() {
        m.touched = false;
    }
    if keys.get_just_pressed().next().is_some() {
        m.touched = false;
    }
    if touches.read().count() > 0 {
        m.touched = true;
    }

    // A browser keeps Esc for itself when it has the mouse: all we see is that it
    // has not any more.
    let mut c = cursor.single_mut().ok();
    if let Some(c) = &mut c {
        let want = c.grab_mode != CursorGrabMode::None;
        let has = browser_has().unwrap_or(want);
        if want && has {
            s.given = true;
        } else if want && s.given {
            s.given = false;
            s.deaf = 0.25;
            c.grab_mode = CursorGrabMode::None;
            c.visible = true;
            if !m.is_open() {
                m.acts.push(Act::Pause);
                s.had = true;
            }
        } else if !want {
            s.given = false;
        }
    }

    // The keys and the pads.
    let mut dir = IVec2::ZERO;
    let any = |k: &[KeyCode]| keys.any_pressed(k.iter().copied());
    use KeyCode::*;
    dir.x += i32::from(any(&[ArrowRight, KeyD])) - i32::from(any(&[ArrowLeft, KeyA]));
    dir.y += i32::from(any(&[ArrowDown, KeyS])) - i32::from(any(&[ArrowUp, KeyW]));
    let mut press = false;
    for k in [Enter, NumpadEnter, Space] {
        press |= keys.just_pressed(k);
    }
    let escape = keys.just_pressed(Escape) && s.deaf <= 0.0;
    let (mut back, mut start) = (escape, escape);
    for g in &pads {
        let d = if g.dpad() != Vec2::ZERO {
            g.dpad()
        } else if g.left_stick().length() > STICK {
            g.left_stick()
        } else {
            Vec2::ZERO
        };
        if d.x.abs() > d.y.abs() {
            dir.x += d.x.signum() as i32;
        } else if d.y != 0.0 {
            dir.y -= d.y.signum() as i32;
        }
        press |= g.just_pressed(GamepadButton::South);
        back |= g.just_pressed(GamepadButton::East) || g.just_pressed(GamepadButton::Start);
        start |= g.just_pressed(GamepadButton::Start);
        if g.get_just_pressed().next().is_some() {
            m.touched = false;
        }
    }
    let mut dir = dir.signum();
    if dir.y != 0 {
        dir.x = 0;
    }
    // One thing at a time, and nothing held over from before the page turned.
    let mut moved = IVec2::ZERO;
    if s.turn != m.turn {
        s.turn = m.turn;
        s.held = dir;
        s.next = f32::MAX;
    }
    if dir == IVec2::ZERO || dir != s.held {
        moved = dir;
        s.next = FIRST_S;
    } else {
        s.next -= dt;
        if s.next <= 0.0 {
            moved = dir;
            s.next = AGAIN_S;
        }
    }
    s.held = dir;

    let acts = std::mem::take(&mut m.acts);
    let mut quit = false;
    if !m.is_open() {
        if start || acts.contains(&Act::Pause) {
            if let Some(name) = m.pause_with.clone() {
                m.open(&name);
                keys.reset(Escape);
            }
        }
    } else if m.listening {
        // The next key is the setting's.
        let id = m
            .pages
            .last()
            .and_then(|p| match &p.menu.rows[p.focus].what {
                What::Key(id) => Some(id.clone()),
                _ => None,
            });
        let key = keys.get_just_pressed().next().copied();
        let clicked = acts.iter().any(|a| matches!(a, Act::Press(_)));
        if let Some(k) = key {
            keys.reset(k);
            let k = keys::plain(k);
            if k == Escape {
                m.listening = false;
            } else if let (Some(id), true) = (id, keys::known(k)) {
                m.listening = false;
                settings.set(&id, k);
                m.beats.push(MenuBeat::Changed);
            }
        } else if back || clicked {
            m.listening = false;
        }
    } else {
        // Only what really changes a setting says that it did.
        let was = settings.ids();
        let mut hand = Hand {
            menus: m,
            settings: settings.bypass_change_detection(),
            pressed: vec![],
            quit: false,
        };
        for a in acts {
            match a {
                Act::Focus(i) => hand.focus(i),
                Act::Press(i) => {
                    hand.focus(i);
                    hand.press(i);
                }
                Act::Adjust(i, by) => {
                    hand.focus(i);
                    hand.adjust(i, by);
                }
                Act::Slide(i, k) => {
                    hand.focus(i);
                    hand.slide(i, k);
                }
                Act::Pause => {}
            }
        }
        let here = hand.menus.pages.last().map(|p| p.focus);
        if let Some(i) = here {
            if back {
                keys.reset(Escape);
                hand.menus.back();
            } else if press {
                // Or the game jumps with the same key.
                for k in [Enter, NumpadEnter, Space] {
                    keys.reset(k);
                }
                hand.press(i);
            } else if moved.y != 0 {
                hand.step(moved.y);
            } else if moved.x != 0 {
                hand.adjust(i, moved.x);
            } else if keys.just_pressed(Tab) {
                let up = keys.any_pressed([ShiftLeft, ShiftRight]);
                hand.step(if up { -1 } else { 1 });
            }
        }
        quit = hand.quit;
        for p in hand.pressed {
            presses.write(p);
        }
        if settings.ids() != was {
            settings.set_changed();
        }
    }
    for b in m.beats.drain(..) {
        beats.write(b);
    }
    if quit {
        exit.write(AppExit::Success);
    }

    // The game's clock.
    let stop = m.pages.iter().any(|p| p.menu.pauses);
    if stop && !s.stopped && !clock.is_paused() {
        clock.pause();
        s.stopped = true;
    } else if !stop && s.stopped {
        clock.unpause();
        s.stopped = false;
    }

    // The mouse: free while a menu is up, and the game's again after it.
    let open = m.is_open();
    if let Some(c) = &mut c {
        let locked = c.grab_mode != CursorGrabMode::None;
        if open && locked {
            s.had = true;
            c.grab_mode = CursorGrabMode::None;
            c.visible = true;
        } else if open {
            s.owed |= s.had || m.takes_mouse;
        } else if locked {
            s.owed = false;
        } else if s.owed && !m.touched && (s.was_open || clicked) && may_lock() {
            // At once if it can be had, or with the next click.
            c.grab_mode = CursorGrabMode::Locked;
            c.visible = false;
            s.had = false;
            s.owed = false;
        }
    }
    s.was_open = open;
}
