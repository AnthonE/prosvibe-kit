//! Bars, orbs and cooldowns.

use bevy::asset::Asset;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::{lin, scale};

/// A bar that fills: health, mana, a boss, a level's progress. Or an orb.
///
/// Set [`value`](Self::value) from 0 to 1 whenever you like. What was lost
/// stays a moment in another colour and drains away, and it beats red when it
/// is low.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Node, Shown)]
pub struct Gauge {
    /// How full, 0 to 1.
    pub value: f32,
    /// A shield past the end of it, in the same measure.
    pub shield: f32,
    pub color: Color,
    /// What was just lost, before it drains.
    pub lost: Color,
    /// The empty part.
    pub back: Color,
    /// How much of the whole a mark stands for: 0.1 is a mark each tenth. 0 is
    /// none.
    pub tick: f32,
    /// Every which mark is a heavy one.
    pub heavy: u32,
    /// It beats red under this. 0 is never.
    pub low: f32,
    /// How much each corner is cut off. 0 is as round as the node's border
    /// radius.
    pub cut: f32,
    /// Fill from the bottom up, as a liquid. With a round node it is an orb.
    pub upright: bool,
    /// Show what was lost, and fill smoothly. Turn it off for a slider.
    pub eased: bool,
}

impl Gauge {
    pub const fn new(color: Color, value: f32) -> Self {
        Self {
            value,
            shield: 0.0,
            color,
            lost: Color::srgb(0.95, 0.80, 0.45),
            back: Color::srgba(0.05, 0.055, 0.075, 0.92),
            tick: 0.0,
            heavy: 5,
            low: 0.0,
            cut: 0.0,
            upright: false,
            eased: true,
        }
    }

    /// Green, marked in tenths, beating red under a quarter.
    pub const fn health(value: f32) -> Self {
        Self {
            tick: 0.1,
            low: 0.25,
            ..Self::new(Color::srgb(0.30, 0.78, 0.27), value)
        }
    }

    /// An enemy's: red.
    pub const fn enemy(value: f32) -> Self {
        Self::new(Color::srgb(0.84, 0.20, 0.15), value)
    }

    /// Blue.
    pub const fn mana(value: f32) -> Self {
        Self::new(Color::srgb(0.22, 0.48, 0.93), value)
    }

    /// Gold.
    pub const fn progress(value: f32) -> Self {
        Self::new(Color::srgb(0.95, 0.68, 0.22), value)
    }

    pub const fn upright(mut self) -> Self {
        self.upright = true;
        self
    }

    pub const fn ticks(mut self, tick: f32, heavy: u32) -> Self {
        self.tick = tick;
        self.heavy = heavy;
        self
    }

    pub const fn cut(mut self, px: f32) -> Self {
        self.cut = px;
        self
    }

    fn params(&self, shown: &Shown, scale: f32) -> GaugeParams {
        let value = shown.value;
        let c = self.color.to_linear();
        let deep = Vec4::new(c.red * 0.42, c.green * 0.42, c.blue * 0.42, 1.0);
        let low = self.low > 0.0 && self.value < self.low && self.value > 0.0;
        GaugeParams {
            lo: deep,
            hi: lin(self.color),
            lost: lin(self.lost),
            back: lin(self.back),
            amount: Vec4::new(
                value,
                shown.trail.max(value),
                self.tick.max(0.0),
                if self.shield > 0.0 {
                    (value + self.shield).min(1.0)
                } else {
                    0.0
                },
            ),
            live: Vec4::new(
                low as u8 as f32,
                1.6,
                self.heavy as f32,
                self.upright as u8 as f32,
            ),
            shape: Vec4::new(self.cut, scale, 0.0, 0.0),
        }
    }
}

/// What a gauge is showing, on its way to its value.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Shown {
    value: f32,
    trail: f32,
    /// Seconds until the trail starts to drain.
    hold: f32,
    started: bool,
}

/// How long what was lost stays, and how fast it goes, a second.
const HOLD: f32 = 0.45;
const DRAIN: f32 = 1.1;
/// How fast it fills.
const RISE: f32 = 2.5;

impl Shown {
    fn step(&mut self, to: f32, dt: f32) {
        let to = if to.is_finite() {
            to.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if !self.started {
            *self = Self {
                value: to,
                trail: to,
                hold: 0.0,
                started: true,
            };
            return;
        }
        if to < self.value {
            // Down at once; the trail stays where it was, and waits again.
            self.value = to;
            self.hold = HOLD;
        } else if to > self.value {
            self.value = (self.value + RISE * dt).min(to);
        }
        if self.trail > self.value {
            if self.hold > 0.0 {
                self.hold -= dt;
            } else {
                self.trail -= (DRAIN * dt).min(self.trail - self.value);
            }
        }
        self.trail = self.trail.max(self.value);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
struct GaugeParams {
    lo: Vec4,
    hi: Vec4,
    lost: Vec4,
    back: Vec4,
    amount: Vec4,
    live: Vec4,
    shape: Vec4,
}

/// What a [`Gauge`] is drawn with.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct GaugeMaterial {
    #[uniform(0)]
    g: GaugeParams,
}

impl UiMaterial for GaugeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bevy_plates/gauge.wesl".into()
    }
}

pub(crate) fn gauges(
    mut commands: Commands,
    // Not the game's clock: a bar still moves while the game is paused.
    time: Res<Time<Real>>,
    mut assets: ResMut<Assets<GaugeMaterial>>,
    mut gauges: Query<(
        Entity,
        &Gauge,
        &mut Shown,
        &ComputedNode,
        Option<&MaterialNode<GaugeMaterial>>,
    )>,
    mut gone: RemovedComponents<Gauge>,
) {
    for e in gone.read() {
        if !gauges.contains(e) {
            if let Ok(mut e) = commands.get_entity(e) {
                e.try_remove::<(MaterialNode<GaugeMaterial>, Shown)>();
            }
        }
    }
    for (e, gauge, mut shown, node, worn) in &mut gauges {
        if !gauge.eased {
            shown.started = false;
        }
        shown.step(gauge.value, time.delta_secs());
        let g = gauge.params(&shown, scale(node));
        match worn {
            Some(m) => {
                // Sent to the GPU again only when something moved.
                if assets.get(&m.0).is_some_and(|now| now.g != g) {
                    if let Some(mut now) = assets.get_mut(&m.0) {
                        now.g = g;
                    }
                }
            }
            None => {
                commands
                    .entity(e)
                    .try_insert(MaterialNode(assets.add(GaugeMaterial { g })));
            }
        }
    }
}

/// A cooldown over an icon: a shade that a hand sweeps away, and a flash when
/// it is ready.
///
/// Put it on a node over the icon, [`start`](Self::start) it, and ask it if it
/// [is ready](Self::ready). It counts down by itself.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Node)]
pub struct Cooldown {
    /// The whole of it, and what is left, in seconds.
    pub secs: f32,
    pub left: f32,
    pub shade: Color,
    /// The hand's light, and the flash's.
    pub light: Color,
    /// How much each corner is cut off. 0 is as round as the node's border
    /// radius.
    pub cut: f32,
    /// The flash as it fades, 1 to 0. Starts by itself when it is ready.
    pub flash: f32,
}

impl Cooldown {
    /// One of so many seconds, ready now.
    pub const fn new(secs: f32) -> Self {
        Self {
            secs,
            left: 0.0,
            shade: Color::srgba(0.01, 0.015, 0.03, 0.78),
            light: Color::srgb(1.0, 0.90, 0.65),
            cut: 0.0,
            flash: 0.0,
        }
    }

    pub const fn cut(mut self, px: f32) -> Self {
        self.cut = px;
        self
    }

    pub fn start(&mut self) {
        self.left = self.secs.max(0.0);
        self.flash = 0.0;
    }

    pub fn ready(&self) -> bool {
        self.left <= 0.0
    }

    fn step(&mut self, dt: f32) {
        if self.left > 0.0 {
            self.left = (self.left - dt).max(0.0);
            if self.left == 0.0 {
                self.flash = 1.0;
            }
        } else if self.flash > 0.0 {
            self.flash = (self.flash - dt / 0.35).max(0.0);
        }
    }

    fn params(&self, scale: f32) -> CooldownParams {
        let left = if self.secs > 0.0 {
            (self.left / self.secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        CooldownParams {
            shade: lin(self.shade),
            light: lin(self.light),
            state: Vec4::new(left, self.flash * self.flash, self.cut, scale),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
struct CooldownParams {
    shade: Vec4,
    light: Vec4,
    state: Vec4,
}

/// What a [`Cooldown`] is drawn with.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct CooldownMaterial {
    #[uniform(0)]
    c: CooldownParams,
}

impl UiMaterial for CooldownMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bevy_plates/clock.wesl".into()
    }
}

pub(crate) fn cooldowns(
    mut commands: Commands,
    time: Res<Time>,
    mut assets: ResMut<Assets<CooldownMaterial>>,
    mut all: Query<(
        Entity,
        &mut Cooldown,
        &ComputedNode,
        Option<&MaterialNode<CooldownMaterial>>,
    )>,
    mut gone: RemovedComponents<Cooldown>,
) {
    for e in gone.read() {
        if !all.contains(e) {
            if let Ok(mut e) = commands.get_entity(e) {
                e.try_remove::<MaterialNode<CooldownMaterial>>();
            }
        }
    }
    for (e, mut cd, node, worn) in &mut all {
        if cd.left > 0.0 || cd.flash > 0.0 {
            cd.step(time.delta_secs());
        }
        let c = cd.params(scale(node));
        match worn {
            Some(m) => {
                if assets.get(&m.0).is_some_and(|now| now.c != c) {
                    if let Some(mut now) = assets.get_mut(&m.0) {
                        now.c = c;
                    }
                }
            }
            None => {
                commands
                    .entity(e)
                    .try_insert(MaterialNode(assets.add(CooldownMaterial { c })));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_lost_waits_and_drains() {
        let mut s = Shown::default();
        s.step(0.9, 0.016);
        assert_eq!(
            (s.value, s.trail),
            (0.9, 0.9),
            "as it is at first, with no run up"
        );
        s.step(0.4, 0.016);
        assert_eq!(s.value, 0.4, "down at once");
        assert!(s.trail > 0.89);
        for _ in 0..20 {
            s.step(0.4, 0.016);
        }
        assert!(s.trail > 0.89, "it stays a moment");
        for _ in 0..120 {
            s.step(0.4, 0.016);
        }
        assert_eq!(s.trail, 0.4);
        for _ in 0..60 {
            s.step(2.0, 0.016);
        }
        assert_eq!((s.value, s.trail), (1.0, 1.0), "full, and no fuller");
        s.step(f32::NAN, 0.016);
        assert_eq!(s.value, 0.0);
    }

    #[test]
    fn a_cooldown_counts_down_and_flashes_once() {
        let mut c = Cooldown::new(1.0);
        assert!(c.ready());
        c.step(0.5);
        assert_eq!(c.flash, 0.0, "one that never ran doesn't flash");
        c.start();
        assert!(!c.ready());
        c.step(0.6);
        assert!((c.params(1.0).state.x - 0.4).abs() < 1e-5);
        c.step(0.6);
        assert!(c.ready());
        assert_eq!(c.flash, 1.0);
        c.step(1.0);
        assert_eq!(c.flash, 0.0);
    }
}
