//! The title, the pause and the settings, and what each setting does.
//!
//! To add a setting: a line in the "settings" menu, and a line in [`apply`].

use bevy::prelude::*;
use bevy_menus::*;
use bevy_player::{Controls, PlayerCamera};
use bevy_worklet_audio::Audio;

use crate::{Stage, TITLE};

pub fn plugin(app: &mut App) {
    app.add_plugins(
        // What the player sets is kept under this name.
        MenuPlugin::new(env!("CARGO_PKG_NAME"))
            .menu(
                "title",
                Menu::title(TITLE)
                    .under("They fell last night. Find them all.")
                    .close("Play", "play")
                    .open("Settings", "settings")
                    .open("How to play", "how")
                    .quit("Quit"),
            )
            .menu(
                "pause",
                Menu::new("Paused")
                    .pauses()
                    .close("Resume", "resume")
                    .open("Settings", "settings")
                    .open("How to play", "how")
                    .ask("Leave", "leave", "Back to the title?"),
            )
            .menu(
                "settings",
                Menu::new("Settings")
                    .choice("View", "view", ["Behind", "First person"], 0)
                    .slider("Volume", "volume", 0.0..=1.0, 0.8)
                    .slider("Mouse speed", "mouse", 0.1..=3.0, 1.0)
                    .toggle("Look up by pulling back", "invert", false)
                    .slider("Camera shake", "shake", 0.0..=1.0, 1.0)
                    .note("Down to nothing if it makes you ill")
                    .label("Keys")
                    .key("Forward", "forward", KeyCode::KeyW)
                    .key("Backward", "backward", KeyCode::KeyS)
                    .key("Left", "left", KeyCode::KeyA)
                    .key("Right", "right", KeyCode::KeyD)
                    .key("Jump", "jump", KeyCode::Space)
                    .key("Crouch", "crouch", KeyCode::KeyC)
                    .key("Sprint", "sprint", KeyCode::ShiftLeft)
                    .back("Back")
                    .reset("Reset"),
            )
            .menu(
                "how",
                Menu::new("How to play")
                    .text("Find all eight sparks as quickly as you can. You can't swim.")
                    .text("Keys: WASD, Space to jump and again in the air, Shift to sprint. You duck under low things by yourself.")
                    .text("Phone: your left thumb walks. On the right, drag to look and tap to jump."),
            )
            .start("title")
            .pause("pause")
            .takes_mouse(),
    )
    .add_systems(Startup, skin)
    .add_systems(
        Update,
        (
            apply.run_if(resource_changed::<Settings>),
            stand_still,
            pressed,
        ),
    );
}

/// `frost()`, `neon()` and `candy()` are the other looks. Or your own colours.
fn skin(mut skin: ResMut<MenuSkin>, assets: Res<AssetServer>) {
    *skin = MenuSkin::forge().fonts(
        assets.load("fonts/Cinzel-Bold.ttf"),
        assets.load("fonts/RobotoCondensed-Bold.ttf"),
    );
}

/// Once at the start, and again whenever one changes.
fn apply(
    settings: Res<Settings>,
    mut controls: ResMut<Controls>,
    mut camera: Single<&mut PlayerCamera>,
    mut audio: ResMut<Audio>,
) {
    **camera = PlayerCamera {
        motion: settings.number("shake"),
        ..match settings.pick("view") {
            1 => PlayerCamera::first_person(),
            _ => PlayerCamera::third_person(),
        }
    };
    audio.set_volume(settings.number("volume"));
    controls.mouse = Controls::default().mouse * settings.number("mouse");
    controls.invert = settings.on("invert");
    controls.ahead = vec![settings.key("forward")];
    controls.back = vec![settings.key("backward")];
    controls.left = vec![settings.key("left")];
    controls.right = vec![settings.key("right")];
    controls.jump = vec![settings.key("jump")];
    controls.crouch = vec![settings.key("crouch")];
    controls.sprint = vec![settings.key("sprint")];
}

/// The player doesn't walk while a menu is up.
fn stand_still(menus: Res<Menus>, mut controls: ResMut<Controls>) {
    let play = !menus.is_open();
    if controls.enabled != play {
        controls.enabled = play;
    }
}

/// The buttons that do more than open a menu.
fn pressed(
    mut presses: MessageReader<MenuPressed>,
    mut menus: ResMut<Menus>,
    mut next: ResMut<NextState<Stage>>,
) {
    for p in presses.read() {
        match p.id.as_str() {
            "play" => next.set(Stage::Play),
            "leave" => {
                next.set(Stage::Title);
                menus.close();
                menus.open("title");
            }
            _ => {}
        }
    }
}
