//! Game-style UI for Bevy: panels, buttons, frames, health bars, orbs,
//! cooldowns and dividers, one component each on an ordinary [`Node`]. They
//! are drawn by shaders, with no textures, and sharp at any size.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_plates::{Gauge, Plate, PlatesPlugin};
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, PlatesPlugin))
//!         .add_systems(Startup, |mut commands: Commands| {
//!             commands.spawn(Camera2d);
//!             commands.spawn((
//!                 Node { width: px(320), padding: UiRect::all(px(20)), ..default() },
//!                 Plate::panel(),
//!                 children![(
//!                     Node { width: percent(100), height: px(22), ..default() },
//!                     Gauge::health(0.8),
//!                 )],
//!             ));
//!         })
//!         .run();
//! }
//! ```
//!
//! Set [`Gauge::value`] and the rest happens: what was lost drains after it,
//! and it beats red when it is low. Put a [`Plate::button`] on a button and it
//! lights under the pointer and sinks when pressed.

mod gauge;
mod plate;

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::ui::UiSystems;

pub use gauge::{Cooldown, CooldownMaterial, Gauge, GaugeMaterial};
pub use plate::{Lit, Metal, Plate, PlateMaterial, PlateStates, Rule, RuleMaterial};

/// Draws [`Plate`], [`Gauge`], [`Cooldown`] and [`Rule`].
pub struct PlatesPlugin;

/// When what the components ask for is worked out: in [`PostUpdate`], after
/// the layout. Change them any time before.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlatesSystems;

impl Plugin for PlatesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "plate.wesl");
        embedded_asset!(app, "rule.wesl");
        embedded_asset!(app, "gauge.wesl");
        embedded_asset!(app, "clock.wesl");
        app.add_plugins((
            UiMaterialPlugin::<PlateMaterial>::default(),
            UiMaterialPlugin::<RuleMaterial>::default(),
            UiMaterialPlugin::<GaugeMaterial>::default(),
            UiMaterialPlugin::<CooldownMaterial>::default(),
        ))
        .init_resource::<plate::Made<PlateMaterial>>()
        .init_resource::<plate::Made<RuleMaterial>>()
        .add_systems(
            PostUpdate,
            (
                (plate::hoverable, plate::plates).chain(),
                plate::rules,
                gauge::gauges,
                gauge::cooldowns,
            )
                .in_set(PlatesSystems)
                .after(UiSystems::Layout)
                // Or a material made this frame is drawn the next.
                .before(bevy::asset::AssetEventSystems),
        );
    }
}

/// A colour as the shaders take it.
fn lin(c: Color) -> Vec4 {
    c.to_linear().to_vec4()
}

/// The screen's pixels to one of the UI's.
fn scale(node: &ComputedNode) -> f32 {
    let inverse = node.inverse_scale_factor();
    if inverse > 0.0 && inverse.is_finite() {
        1.0 / inverse
    } else {
        1.0
    }
}
