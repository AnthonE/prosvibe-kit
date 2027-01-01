//! Panels, buttons and frames, and the line between a panel's parts.

use std::collections::HashMap;

use bevy::asset::Asset;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui::{InteractionDisabled, Pressed};

use crate::{lin, scale};

/// A metal: how it looks where the light falls on it, and where it doesn't.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metal {
    pub lit: Color,
    pub shade: Color,
}

impl Metal {
    pub const BRONZE: Metal = Metal {
        lit: Color::srgb(0.93, 0.78, 0.47),
        shade: Color::srgb(0.22, 0.165, 0.085),
    };
    pub const GOLD: Metal = Metal {
        lit: Color::srgb(1.0, 0.86, 0.52),
        shade: Color::srgb(0.42, 0.26, 0.06),
    };
    pub const SILVER: Metal = Metal {
        lit: Color::srgb(0.86, 0.90, 0.97),
        shade: Color::srgb(0.24, 0.27, 0.34),
    };
    pub const IRON: Metal = Metal {
        lit: Color::srgb(0.46, 0.48, 0.54),
        shade: Color::srgb(0.12, 0.13, 0.16),
    };
}

/// Any colour as a metal.
impl From<Color> for Metal {
    fn from(lit: Color) -> Self {
        let c = lit.to_linear();
        Self {
            lit,
            shade: Color::linear_rgba(c.red * 0.1, c.green * 0.1, c.blue * 0.1, c.alpha),
        }
    }
}

/// A slab in a metal rim, on any [`Node`].
///
/// Start from a look ([`Plate::panel`], [`Plate::button`], [`Plate::frame`]…)
/// and change what you like: `Plate::panel().metal(Metal::SILVER).gem(0.0)`.
/// Lengths are in the UI's own pixels. The rim is drawn inside the node, so
/// give the node some padding.
///
/// On a button (`bevy::ui_widgets::Button`, or anything with `Interaction` or
/// `Hovered`) it lights under the pointer, sinks when pressed and greys with
/// `InteractionDisabled`. [`PlateStates`] sets those looks by hand.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Node)]
pub struct Plate {
    /// The slab's colour at its top and its bottom. They can be see-through.
    pub top: Color,
    pub bottom: Color,
    pub metal: Metal,
    /// How wide the rim is. At 3 and over it is a ridge. 0 is no rim.
    pub rim: f32,
    /// How much each corner is cut off: top left, top right, bottom right,
    /// bottom left. At 0 a corner is as round as the node's border radius.
    pub cuts: [f32; 4],
    /// A speckle in the slab, 0 to about 0.2.
    pub grain: f32,
    /// How much darker the slab is toward its edges, 0 to 1.
    pub shade: f32,
    /// A line of light under the top rim.
    pub lip: f32,
    /// A light inside the rim: its colour (alpha is how strong), how far in it
    /// reaches, and how much it breathes, 0 to 1.
    pub glow: Color,
    pub glow_reach: f32,
    pub breath: f32,
    /// A band of light that crosses now and then: how strong, and how often in
    /// seconds.
    pub sheen: f32,
    pub sheen_secs: f32,
    /// A fine line set this far inside the rim (0 is none), how strong it is,
    /// and how long the bright bracket at each corner is.
    pub inlay: f32,
    pub inlay_lit: f32,
    pub bracket: f32,
    /// A light falling in from the top.
    pub head: f32,
    /// Veins through the slab, as in stone.
    pub veins: f32,
    /// A gem in the middle of the top rim: half its width. 0 is none.
    pub gem: f32,
    /// A light that runs round the rim: how strong, and seconds a lap.
    pub runner: f32,
    pub runner_secs: f32,
    /// How far the metal turns through the colours, 0 to 1.
    pub prism: f32,
    /// A band in the metal's colour across the top, for a title: how high.
    pub band: f32,
}

impl Default for Plate {
    fn default() -> Self {
        Self::plain()
    }
}

const EMBER: Color = Color::srgb(1.0, 0.62, 0.20);

impl Plate {
    /// Dark slate in a bronze rim, square, and nothing else. What the others
    /// start from.
    pub const fn plain() -> Self {
        Self {
            top: Color::srgb(0.075, 0.092, 0.130),
            bottom: Color::srgb(0.028, 0.036, 0.058),
            metal: Metal::BRONZE,
            rim: 3.0,
            cuts: [0.0; 4],
            grain: 0.10,
            shade: 0.30,
            lip: 0.10,
            glow: Color::NONE,
            glow_reach: 10.0,
            breath: 0.0,
            sheen: 0.0,
            sheen_secs: 4.0,
            inlay: 0.0,
            inlay_lit: 0.0,
            bracket: 18.0,
            head: 0.0,
            veins: 0.0,
            gem: 0.0,
            runner: 0.0,
            runner_secs: 6.0,
            prism: 0.0,
            band: 0.0,
        }
    }

    /// A panel: cut corners, an inlaid line, a gem in the top.
    pub const fn panel() -> Self {
        Self {
            cuts: [12.0; 4],
            inlay: 5.0,
            inlay_lit: 0.55,
            bracket: 26.0,
            veins: 0.22,
            head: 0.05,
            gem: 7.0,
            ..Self::plain()
        }
    }

    /// A quiet panel over the game: a little see-through, in a thin rim.
    pub const fn soft() -> Self {
        Self {
            // Blended in linear light: what shows through a tenth of it looks
            // like a third.
            top: Color::srgba(0.05, 0.062, 0.09, 0.95),
            bottom: Color::srgba(0.02, 0.028, 0.045, 0.90),
            metal: Metal {
                lit: Color::srgb(0.58, 0.46, 0.26),
                shade: Metal::BRONZE.shade,
            },
            rim: 1.0,
            cuts: [6.0, 0.0, 6.0, 0.0],
            shade: 0.15,
            lip: 0.05,
            ..Self::plain()
        }
    }

    /// A tooltip: solid, in a bright thin rim.
    pub const fn tooltip() -> Self {
        Self {
            top: Color::srgba(0.085, 0.10, 0.14, 0.985),
            bottom: Color::srgba(0.03, 0.038, 0.06, 0.985),
            rim: 2.0,
            cuts: [7.0, 0.0, 7.0, 0.0],
            shade: 0.2,
            inlay: 3.0,
            inlay_lit: 0.40,
            bracket: 12.0,
            veins: 0.15,
            ..Self::plain()
        }
    }

    /// A pane set into a panel: darker, in a hairline.
    pub const fn inset() -> Self {
        Self {
            top: Color::srgba(0.018, 0.023, 0.038, 0.92),
            bottom: Color::srgba(0.030, 0.038, 0.060, 0.92),
            metal: Metal {
                lit: Color::srgb(0.58, 0.46, 0.26),
                shade: Metal::BRONZE.shade,
            },
            rim: 1.0,
            cuts: [8.0; 4],
            shade: 0.35,
            lip: 0.0,
            inlay: 4.0,
            inlay_lit: 0.45,
            bracket: 14.0,
            veins: 0.15,
            ..Self::plain()
        }
    }

    /// A button: slate in a bronze rim.
    pub const fn button() -> Self {
        Self {
            top: Color::srgb(0.13, 0.15, 0.20),
            bottom: Color::srgb(0.055, 0.066, 0.095),
            rim: 2.0,
            cuts: [7.0; 4],
            shade: 0.18,
            lip: 0.20,
            ..Self::plain()
        }
    }

    /// The button to press now: lit from inside, a sheen crossing it.
    pub const fn call() -> Self {
        Self {
            top: Color::srgb(0.46, 0.30, 0.09),
            bottom: Color::srgb(0.20, 0.115, 0.03),
            metal: Metal::GOLD,
            cuts: [9.0; 4],
            grain: 0.08,
            shade: 0.18,
            lip: 0.30,
            inlay: 3.0,
            inlay_lit: 0.35,
            bracket: 12.0,
            glow: Color::srgba(1.0, 0.62, 0.20, 0.20),
            glow_reach: 14.0,
            breath: 0.5,
            sheen: 0.34,
            sheen_secs: 3.6,
            ..Self::plain()
        }
    }

    /// A rim with nothing in it, for a picture: put it on the same node as an
    /// `ImageNode`, or on one over it.
    pub const fn frame() -> Self {
        Self {
            top: Color::NONE,
            bottom: Color::NONE,
            grain: 0.05,
            shade: 0.0,
            lip: 0.0,
            glow_reach: 5.0,
            ..Self::plain()
        }
    }

    /// A tall card: a band across its head, a gem, a light from the top.
    pub const fn card() -> Self {
        Self {
            top: Color::srgb(0.085, 0.10, 0.14),
            bottom: Color::srgb(0.022, 0.028, 0.045),
            cuts: [13.0; 4],
            shade: 0.34,
            lip: 0.25,
            inlay: 6.0,
            inlay_lit: 0.60,
            bracket: 30.0,
            head: 0.06,
            veins: 0.25,
            gem: 8.0,
            band: 36.0,
            glow_reach: 18.0,
            breath: 0.4,
            sheen: 0.05,
            sheen_secs: 5.0,
            runner_secs: 5.0,
            ..Self::plain()
        }
    }

    /// Nothing but a light round the edge, red and beating: over the whole
    /// screen while health is low. Give the node `Pickable::IGNORE`.
    pub const fn danger() -> Self {
        Self {
            rim: 0.0,
            grain: 0.0,
            glow: Color::srgba(0.85, 0.04, 0.02, 0.62),
            glow_reach: 110.0,
            breath: 0.7,
            ..Self::frame()
        }
    }

    /// The rim's metal: a [`Metal`], or any colour.
    pub fn metal(mut self, metal: impl Into<Metal>) -> Self {
        self.metal = metal.into();
        self
    }

    /// The slab's colour, a little darker toward its bottom.
    pub fn slab(mut self, color: Color) -> Self {
        let c = color.to_linear();
        self.top = color;
        self.bottom = Color::linear_rgba(c.red * 0.4, c.green * 0.4, c.blue * 0.4, c.alpha);
        self
    }

    pub const fn cut(mut self, all: f32) -> Self {
        self.cuts = [all; 4];
        self
    }

    /// No corner cut: as round as the node's `border_radius`.
    pub const fn rounded(self) -> Self {
        self.cut(0.0)
    }

    pub const fn gem(mut self, half_width: f32) -> Self {
        self.gem = half_width;
        self
    }

    pub const fn band(mut self, height: f32) -> Self {
        self.band = height;
        self
    }

    /// A light inside the rim; the colour's alpha is how strong.
    pub const fn glow(mut self, color: Color) -> Self {
        self.glow = color;
        self
    }

    /// A light that runs round the rim: 1 is bright.
    pub const fn runner(mut self, strength: f32) -> Self {
        self.runner = strength;
        self
    }

    /// Metal that turns through the colours.
    pub const fn prism(mut self) -> Self {
        self.prism = 1.0;
        self
    }

    /// This plate under the pointer.
    pub fn lit(self) -> Self {
        let brighter = |c: Color| {
            let l = c.to_linear();
            let up = |v: f32| (v * 1.7 + 0.004).min(1.0);
            Color::linear_rgba(up(l.red), up(l.green), up(l.blue), l.alpha)
        };
        let glow = self.glow.to_linear();
        Self {
            top: brighter(self.top),
            bottom: brighter(self.bottom),
            glow: if glow.alpha > 0.0 {
                self.glow.with_alpha((glow.alpha * 1.4).min(1.0))
            } else {
                self.metal.lit.with_alpha(0.10)
            },
            lip: self.lip * 1.3,
            ..self
        }
    }

    /// This plate pressed.
    pub fn sunk(self) -> Self {
        let darker = |c: Color| {
            let l = c.to_linear();
            Color::linear_rgba(l.red * 0.6, l.green * 0.6, l.blue * 0.6, l.alpha)
        };
        Self {
            top: darker(self.top),
            bottom: darker(self.bottom),
            lip: 0.0,
            sheen: 0.0,
            shade: (self.shade + 0.2).min(1.0),
            ..self
        }
    }

    /// This plate while it can't be used: grey and still.
    pub fn off(self) -> Self {
        let grey = |c: Color, dim: f32| {
            let l = c.to_linear();
            let y = (l.red * 0.2126 + l.green * 0.7152 + l.blue * 0.0722) * dim;
            Color::linear_rgba(y, y, y * 1.1, l.alpha)
        };
        Self {
            top: grey(self.top, 0.6),
            bottom: grey(self.bottom, 0.6),
            metal: Metal {
                lit: grey(self.metal.lit, 0.25),
                shade: grey(self.metal.shade, 0.6),
            },
            glow: Color::NONE,
            sheen: 0.0,
            runner: 0.0,
            prism: 0.0,
            ..self
        }
    }

    fn params(&self, scale: f32) -> PlateParams {
        PlateParams {
            top: lin(self.top),
            bottom: lin(self.bottom),
            rim_hi: lin(self.metal.lit),
            rim_lo: lin(self.metal.shade),
            glow: lin(self.glow),
            cuts: Vec4::from_array(self.cuts),
            shape: Vec4::new(self.rim, self.grain, self.shade, self.glow_reach),
            live: Vec4::new(self.sheen, self.sheen_secs, self.breath, self.lip),
            dress: Vec4::new(self.inlay, self.inlay_lit, self.head, self.veins),
            orn: Vec4::new(self.gem, self.runner, self.runner_secs, self.bracket),
            more: Vec4::new(self.prism, self.band, scale, 0.0),
        }
    }
}

/// Lights a [`Plate`] as if the pointer were over it: for a focus moved by keys or
/// a pad.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Lit;

/// A button's looks by hand, instead of the ones worked out from its
/// [`Plate`]. Any left `None` is worked out.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct PlateStates {
    pub hovered: Option<Plate>,
    pub pressed: Option<Plate>,
    pub disabled: Option<Plate>,
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub(crate) struct PlateParams {
    top: Vec4,
    bottom: Vec4,
    rim_hi: Vec4,
    rim_lo: Vec4,
    glow: Vec4,
    cuts: Vec4,
    shape: Vec4,
    live: Vec4,
    dress: Vec4,
    orn: Vec4,
    more: Vec4,
}

/// What a [`Plate`] is drawn with. Made and shared for you.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct PlateMaterial {
    #[uniform(0)]
    p: PlateParams,
}

impl UiMaterial for PlateMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bevy_plates/plate.wesl".into()
    }
}

/// The materials in use, by what is in them: plates that look the same share
/// one.
#[derive(Resource)]
pub(crate) struct Made<M: Asset> {
    all: HashMap<Vec<u32>, Handle<M>>,
    sweep_at: usize,
}

impl<M: Asset> Default for Made<M> {
    fn default() -> Self {
        Self {
            all: HashMap::new(),
            sweep_at: 64,
        }
    }
}

impl<M: Asset> Made<M> {
    fn get(
        &mut self,
        what: &[Vec4],
        assets: &mut Assets<M>,
        make: impl FnOnce() -> M,
    ) -> Handle<M> {
        // One whose colour is animated makes a new one a frame: let go of those
        // nothing wears.
        if self.all.len() >= self.sweep_at {
            self.all.retain(
                |_, h| matches!(h, Handle::Strong(s) if std::sync::Arc::strong_count(s) > 1),
            );
            self.sweep_at = (self.all.len() * 2).max(64);
        }
        let key = what
            .iter()
            .flat_map(|v| v.to_array())
            .map(f32::to_bits)
            .collect();
        self.all
            .entry(key)
            .or_insert_with(|| assets.add(make()))
            .clone()
    }
}

/// How a button stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mood {
    Still,
    Lit,
    Sunk,
    Off,
}

/// What a node's material was last made for.
#[derive(Component)]
pub(crate) struct Worn(Mood, f32);

/// Bevy's own buttons keep no hover of their own.
pub(crate) fn hoverable(
    new: Query<
        Entity,
        (
            With<Plate>,
            With<bevy::ui_widgets::Button>,
            Without<Hovered>,
        ),
    >,
    mut commands: Commands,
) {
    for e in &new {
        commands.entity(e).insert(Hovered::default());
    }
}

// `Interaction` is on its way out of Bevy, but many games still have it.
#[allow(deprecated)]
pub(crate) fn plates(
    mut commands: Commands,
    mut made: ResMut<Made<PlateMaterial>>,
    mut assets: ResMut<Assets<PlateMaterial>>,
    plates: Query<(
        Entity,
        Ref<Plate>,
        Option<Ref<PlateStates>>,
        &ComputedNode,
        Option<&Worn>,
        Option<&Hovered>,
        Has<Pressed>,
        Has<InteractionDisabled>,
        Option<&Interaction>,
        Has<Lit>,
    )>,
    mut gone: RemovedComponents<Plate>,
    mut unset: RemovedComponents<PlateStates>,
) {
    for e in gone.read() {
        if !plates.contains(e) {
            if let Ok(mut e) = commands.get_entity(e) {
                e.try_remove::<(MaterialNode<PlateMaterial>, Worn)>();
            }
        }
    }
    let unset: Vec<Entity> = unset.read().collect();
    for (e, plate, states, node, worn, hovered, pressed, off, old, lit) in &plates {
        let over = lit || hovered.is_some_and(|h| h.0) || old == Some(&Interaction::Hovered);
        let mood = if off {
            Mood::Off
        } else if pressed || old == Some(&Interaction::Pressed) {
            Mood::Sunk
        } else if over {
            Mood::Lit
        } else {
            Mood::Still
        };
        let scale = scale(node);
        let same = worn.is_some_and(|w| w.0 == mood && w.1 == scale);
        let told = states.as_ref().is_some_and(|s| s.is_changed());
        if same && !plate.is_changed() && !told && !unset.contains(&e) {
            continue;
        }
        let by_hand = states.map(|s| *s).unwrap_or_default();
        let look = match mood {
            Mood::Still => *plate,
            Mood::Lit => by_hand.hovered.unwrap_or_else(|| plate.lit()),
            Mood::Sunk => by_hand.pressed.unwrap_or_else(|| plate.sunk()),
            Mood::Off => by_hand.disabled.unwrap_or_else(|| plate.off()),
        };
        let p = look.params(scale);
        let PlateParams {
            top,
            bottom,
            rim_hi,
            rim_lo,
            glow,
            cuts,
            shape,
            live,
            dress,
            orn,
            more,
        } = p;
        let handle = made.get(
            &[
                top, bottom, rim_hi, rim_lo, glow, cuts, shape, live, dress, orn, more,
            ],
            &mut assets,
            || PlateMaterial { p },
        );
        commands
            .entity(e)
            .try_insert((MaterialNode(handle), Worn(mood, scale)));
    }
}

/// A line across a panel that fades at both ends, with a gem in its middle.
/// Give the node a width; 15 high is right for one with a gem.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Node)]
pub struct Rule {
    pub metal: Metal,
    /// The gem's light.
    pub light: Color,
    /// Half the gem's width. 0 is none.
    pub gem: f32,
    /// How strong the line is, 0 to 1.
    pub strength: f32,
}

impl Default for Rule {
    fn default() -> Self {
        Self::gem()
    }
}

impl Rule {
    pub const fn gem() -> Self {
        Self {
            metal: Metal::BRONZE,
            light: EMBER,
            gem: 5.5,
            strength: 0.85,
        }
    }

    /// Only the line, and fainter.
    pub const fn plain() -> Self {
        Self {
            gem: 0.0,
            strength: 0.5,
            ..Self::gem()
        }
    }

    pub fn metal(mut self, metal: impl Into<Metal>) -> Self {
        self.metal = metal.into();
        self.light = self.metal.lit;
        self
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub(crate) struct RuleParams {
    hi: Vec4,
    lo: Vec4,
    gem: Vec4,
    shape: Vec4,
}

/// What a [`Rule`] is drawn with.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct RuleMaterial {
    #[uniform(0)]
    r: RuleParams,
}

impl UiMaterial for RuleMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bevy_plates/rule.wesl".into()
    }
}

pub(crate) fn rules(
    mut commands: Commands,
    mut made: ResMut<Made<RuleMaterial>>,
    mut assets: ResMut<Assets<RuleMaterial>>,
    rules: Query<(Entity, Ref<Rule>, &ComputedNode, Option<&Worn>), Without<Plate>>,
    mut gone: RemovedComponents<Rule>,
) {
    for e in gone.read() {
        if !rules.contains(e) {
            if let Ok(mut e) = commands.get_entity(e) {
                e.try_remove::<MaterialNode<RuleMaterial>>();
            }
        }
    }
    for (e, rule, node, worn) in &rules {
        let scale = scale(node);
        if worn.is_some_and(|w| w.1 == scale) && !rule.is_changed() {
            continue;
        }
        let r = RuleParams {
            hi: lin(rule.metal.lit),
            lo: lin(rule.metal.shade),
            gem: lin(rule.light).with_w(0.9),
            shape: Vec4::new(rule.gem, 0.55, rule.strength, scale),
        };
        let handle = made.get(&[r.hi, r.lo, r.gem, r.shape], &mut assets, || {
            RuleMaterial { r }
        });
        commands
            .entity(e)
            .try_insert((MaterialNode(handle), Worn(Mood::Still, scale)));
    }
}
