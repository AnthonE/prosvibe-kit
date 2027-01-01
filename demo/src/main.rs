//! The demos in two programs. With `--features hud`, `page=hud` (a game's UI) and
//! `page=menu` (the whole kit in one small game). Without, `page=pops` (effects and sound), `page=yard`
//! (weathered boxes), `page=field` (grass) and `page=run` (the player).
//!
//! What they do is set by [`Knobs`]: from the address (`?page=yard&snow=1`),
//! or from the command line on the desktop, and after that by the page's own
//! buttons.

#[cfg(not(feature = "hud"))]
mod field;
#[cfg(feature = "hud")]
mod hud;
#[cfg(feature = "hud")]
mod menu;
#[cfg(not(feature = "hud"))]
mod pops;
mod run;
#[cfg_attr(feature = "hud", allow(dead_code))]
mod yard;

// The other pages' plugins, which the UI page's program doesn't use.
#[cfg(feature = "hud")]
use bevy_meadow as _;

use std::collections::HashMap;
use std::sync::Mutex;

use bevy::prelude::*;
use bevy_player::PlayerCamera;

/// What the page's buttons have asked for since the last frame.
static ASKED: Mutex<Vec<(String, f32)>> = Mutex::new(Vec::new());
/// What the page shows under them.
static STATUS: Mutex<String> = Mutex::new(String::new());

/// A name and a number each: see each demo's header.
#[derive(Resource, Default)]
pub struct Knobs(HashMap<String, f32>);

impl Knobs {
    pub fn get(&self, name: &str) -> f32 {
        self.or(name, 0.0)
    }

    pub fn or(&self, name: &str, without: f32) -> f32 {
        self.0.get(name).copied().unwrap_or(without)
    }

    pub fn on(&self, name: &str) -> bool {
        self.get(name) > 0.0
    }

    pub fn set(&mut self, name: &str, value: f32) {
        self.0.insert(name.into(), value);
    }
}

/// Tell the page something, as JSON.
pub fn say(status: String) {
    *STATUS.lock().unwrap() = status;
}

/// The page's side: `demo.set('snow', 1)` and `demo.status()`.
#[cfg(target_arch = "wasm32")]
mod page {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub fn set(name: String, value: f32) {
        super::ASKED.lock().unwrap().push((name, value));
    }

    #[wasm_bindgen]
    pub fn status() -> String {
        super::STATUS.lock().unwrap().clone()
    }
}

fn asked(mut knobs: ResMut<Knobs>) {
    let new = std::mem::take(&mut *ASKED.lock().unwrap());
    for (name, value) in new {
        knobs.set(&name, value);
    }
}

/// On a phone held upright, see as far to the sides as a screen does.
fn widen(windows: Query<&Window>, mut cams: Query<&mut Projection, Without<PlayerCamera>>) {
    let Ok(w) = windows.single() else { return };
    let aspect = w.width() / w.height().max(1.0);
    for mut p in &mut cams {
        let Projection::Perspective(now) = &*p else {
            continue;
        };
        let across: f32 = 0.9;
        let fov = (2.0 * ((across / 2.0).tan() / aspect).atan()).clamp(0.785, 1.6);
        if (now.fov - fov).abs() > 1e-3 {
            if let Projection::Perspective(now) = &mut *p {
                now.fov = fov;
            }
        }
    }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    let all = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    let all = std::env::args().skip(1).collect::<Vec<_>>().join("&");
    let mut knobs = Knobs::default();
    let mut page = String::new();
    for kv in all.trim_start_matches('?').split('&') {
        match kv.split_once('=') {
            Some(("page", v)) => page = v.into(),
            Some((k, v)) => {
                if let Ok(v) = v.parse() {
                    knobs.set(k, v);
                }
            }
            None => {}
        }
    }

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "prosvibe-kit".into(),
                    canvas: Some("#game".into()),
                    fit_canvas_to_parent: true,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                meta_check: bevy::asset::AssetMetaCheck::Never,
                ..default()
            }),
    )
    .insert_resource(knobs)
    .add_systems(PreUpdate, asked)
    .add_systems(Update, widen);
    #[cfg(feature = "hud")]
    match page.as_str() {
        "menu" => menu::plugin(&mut app),
        _ => hud::plugin(&mut app),
    }
    #[cfg(not(feature = "hud"))]
    match page.as_str() {
        "yard" => yard::plugin(&mut app),
        "field" => field::plugin(&mut app),
        "run" => run::plugin(&mut app),
        _ => pops::plugin(&mut app),
    }
    #[cfg(feature = "shot")]
    app.add_systems(Update, shot);
    app.run();
}

/// Save demo.png and quit.
#[cfg(feature = "shot")]
fn shot(mut commands: Commands, mut frame: Local<u32>, mut exit: MessageWriter<AppExit>) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    *frame += 1;
    if *frame == 120 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("demo.png"));
    } else if *frame == 160 {
        exit.write(AppExit::Success);
    }
}
