//! How the menus look.

use bevy::prelude::*;
use bevy_plates::{Metal, Plate};

/// How the menus look. Change it any time, and they change.
///
/// Start from [`MenuSkin::forge`], [`MenuSkin::frost`], [`MenuSkin::neon`] or
/// [`MenuSkin::candy`].
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct MenuSkin {
    pub metal: Metal,
    /// The panels' colour. `None` is their own dark slate.
    pub slab: Option<Color>,
    /// What is picked, and the button to press.
    pub accent: Color,
    /// The words, and the quieter ones.
    pub ink: Color,
    pub dim: Color,
    /// Round corners for cut ones.
    pub round: bool,
    /// No stone and no gems: a thin bright rim that glows.
    pub glows: bool,
    /// Your fonts. `None` is Bevy's own.
    pub title_font: Option<Handle<Font>>,
    pub font: Option<Handle<Font>>,
    /// The size of it all.
    pub scale: f32,
}

impl Default for MenuSkin {
    fn default() -> Self {
        Self::forge()
    }
}

impl MenuSkin {
    /// Slate and bronze.
    pub fn forge() -> Self {
        Self {
            metal: Metal::BRONZE,
            slab: None,
            accent: Color::srgb(1.0, 0.72, 0.32),
            ink: Color::srgb(0.95, 0.90, 0.80),
            dim: Color::srgb(0.68, 0.64, 0.56),
            round: false,
            glows: false,
            title_font: None,
            font: None,
            scale: 1.0,
        }
    }

    /// Deep blue and silver.
    pub fn frost() -> Self {
        Self {
            metal: Metal::SILVER,
            slab: Some(Color::srgb(0.10, 0.17, 0.27)),
            accent: Color::srgb(0.45, 0.78, 1.0),
            ink: Color::srgb(0.90, 0.95, 1.0),
            dim: Color::srgb(0.62, 0.70, 0.80),
            ..Self::forge()
        }
    }

    /// Nearly black, lit cyan and pink.
    pub fn neon() -> Self {
        Self {
            metal: Metal {
                lit: Color::srgb(0.25, 0.95, 0.90),
                shade: Color::srgb(0.07, 0.30, 0.29),
            },
            slab: Some(Color::srgba(0.03, 0.06, 0.09, 0.97)),
            accent: Color::srgb(1.0, 0.25, 0.62),
            ink: Color::srgb(0.85, 1.0, 0.98),
            dim: Color::srgb(0.55, 0.74, 0.74),
            glows: true,
            ..Self::forge()
        }
    }

    /// Round and purple.
    pub fn candy() -> Self {
        Self {
            metal: Metal {
                lit: Color::srgb(1.0, 0.93, 0.85),
                shade: Color::srgb(0.80, 0.52, 0.62),
            },
            slab: Some(Color::srgb(0.42, 0.25, 0.55)),
            accent: Color::srgb(1.0, 0.72, 0.25),
            ink: Color::WHITE,
            dim: Color::srgb(0.85, 0.78, 0.92),
            round: true,
            ..Self::forge()
        }
    }

    pub fn fonts(mut self, title: Handle<Font>, rest: Handle<Font>) -> Self {
        self.title_font = Some(title);
        self.font = Some(rest);
        self
    }

    /// Any plate in this skin, for the rest of your game's UI.
    pub fn plate(&self, mut p: Plate) -> Plate {
        p = p.metal(self.metal);
        if let (Some(slab), true) = (self.slab, p.top.alpha() > 0.0) {
            p = p.slab(slab);
        }
        if self.round {
            p = p.rounded();
            p.veins = 0.0;
            p.grain = 0.0;
            p.inlay = 0.0;
            p.lip = 0.5;
        }
        if self.glows {
            p.rim = p.rim.min(1.5);
            p.veins = 0.0;
            p.grain = 0.0;
            p.gem = 0.0;
            p = p.glow(self.metal.lit.with_alpha(0.16));
        }
        p
    }

    pub(crate) fn button(&self) -> Plate {
        let mut p = self.plate(Plate::button());
        if let Some(slab) = self.slab {
            // Off the panel it lies on.
            p = p.slab(slab.mix(&Color::WHITE, 0.10));
        }
        p
    }

    /// The button to press now.
    pub(crate) fn main(&self) -> Plate {
        let c = self.accent.to_linear();
        self.plate(Plate::call())
            .slab(Color::linear_rgb(
                c.red * 0.20,
                c.green * 0.20,
                c.blue * 0.20,
            ))
            .glow(self.accent.with_alpha(0.25))
    }

    /// A settings row, and the one the focus is on.
    pub(crate) fn row(&self, here: bool) -> Plate {
        let mut p = Plate {
            rim: if here { 1.0 } else { 0.0 },
            cuts: [if self.round { 0.0 } else { 6.0 }; 4],
            grain: 0.0,
            shade: 0.0,
            lip: 0.0,
            ..Plate::plain()
        }
        .metal(self.accent);
        let c = self.accent.to_linear();
        let k = if here { 0.055 } else { 0.0 };
        p.top = Color::linear_rgba(
            0.012 + c.red * k,
            0.014 + c.green * k,
            0.020 + c.blue * k,
            if here { 0.75 } else { 0.35 },
        );
        p.bottom = p.top;
        p
    }

    /// A small thing on a row: a switch, a key.
    pub(crate) fn chip(&self, on: bool) -> Plate {
        let p = self.button();
        let mut p = Plate {
            rim: 1.0,
            cuts: [if self.round { 0.0 } else { 4.0 }; 4],
            inlay: 0.0,
            ..p
        };
        if on {
            let c = self.accent.to_linear();
            p = p.metal(self.accent).slab(Color::linear_rgb(
                c.red * 0.32,
                c.green * 0.32,
                c.blue * 0.32,
            ));
        }
        p
    }
}
