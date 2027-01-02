//! The whole kit in one small game: `bevy_menus` over the course in `run.rs`. A
//! title, a pause, settings that do something and are kept.
//!
//! Knobs: `skin` 0 to 3 is how it looks at first, `up=2` opens the settings,
//! `up=1` the pause and `up=0` none.

use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy_menus::*;
use bevy_player::{Controls, Look, Player};
use bevy_worklet_audio::{Audio, Clip, Sound};

use crate::run::{self, Extra, START};
use crate::Knobs;

pub fn plugin(app: &mut App) {
    run::plugin(app);
    let first = app.world().resource::<Knobs>().get("skin") as usize;
    app.add_plugins(
        MenuPlugin::new("prosvibe-kit")
            .menu(
                "title",
                Menu::title("Tin Errand")
                    .under("A small game with the whole kit in it")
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
                    .label("The look")
                    .choice("Menus", "skin", ["Forge", "Frost", "Neon", "Candy"], first)
                    .choice("View", "view", ["Third person", "First person"], 0)
                    .label("The feel")
                    .choice("Moves", "moves", ["Shooter", "Survival", "Platformer"], 2)
                    .slider("Mouse speed", "mouse", 0.1..=3.0, 1.0)
                    .toggle("Look up by pulling back", "invert", false)
                    .slider("Camera shake", "shake", 0.0..=1.0, 1.0)
                    .note("Down to nothing if it makes you ill")
                    .label("The sound")
                    .slider("Volume", "volume", 0.0..=1.0, 0.8)
                    .label("The keys")
                    .key("Forward", "ahead", KeyCode::KeyW)
                    .key("Backward", "back", KeyCode::KeyS)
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
                    .text("Keys: walk, jump twice, and you duck under the low roof by yourself. Esc is this menu.")
                    .text(
                        "Phone: the left thumb walks. On the right, drag to look and tap to jump.",
                    )
                    .text("Pad: the sticks, A to jump, B to crouch.")
                    .text("Get to the top of the brick tower. There is more than one way."),
            )
            .start("title")
            .pause("pause")
            .takes_mouse(),
    )
    .add_systems(Startup, (load, open))
    .add_systems(
        Update,
        (
            apply.run_if(resource_changed::<Settings>),
            gate,
            presses,
            beats,
            idle,
            places,
        ),
    );
}

#[derive(Resource)]
struct Ours {
    title: Handle<Font>,
    plain: Handle<Font>,
    sounds: [Handle<Clip>; 4],
}

fn load(mut commands: Commands, files: Res<AssetServer>) {
    commands.insert_resource(Ours {
        title: files.load("Cinzel-Bold.ttf"),
        plain: files.load("RobotoCondensed-Bold.ttf"),
        sounds: ["hover", "click", "open", "close"].map(|n| files.load(format!("sounds/{n}.mp3"))),
    });
}

/// For a picture.
fn open(knobs: Res<Knobs>, mut menus: ResMut<Menus>) {
    let up = knobs.or("up", -1.0);
    if up >= 0.0 {
        menus.close();
    }
    if up >= 1.0 {
        menus.open("pause");
    }
    if up >= 2.0 {
        menus.open("settings");
    }
}

/// Every setting, put to work.
fn apply(
    s: Res<Settings>,
    ours: Res<Ours>,
    mut skin: ResMut<MenuSkin>,
    mut knobs: ResMut<Knobs>,
    mut controls: ResMut<Controls>,
    mut audio: ResMut<Audio>,
) {
    let look = match s.pick("skin") {
        1 => MenuSkin::frost(),
        2 => MenuSkin::neon(),
        3 => MenuSkin::candy(),
        _ => MenuSkin::forge(),
    };
    skin.set_if_neq(look.fonts(ours.title.clone(), ours.plain.clone()));
    knobs.set("kind", s.pick("moves") as f32);
    knobs.set("first", s.pick("view") as f32);
    knobs.set("motion", s.number("shake"));
    audio.set_volume(s.number("volume"));
    let fresh = Controls::default();
    *controls = Controls {
        enabled: controls.enabled,
        mouse: fresh.mouse * s.number("mouse"),
        invert: s.on("invert"),
        ahead: vec![s.key("ahead")],
        back: vec![s.key("back")],
        left: vec![s.key("left")],
        right: vec![s.key("right")],
        jump: vec![s.key("jump")],
        crouch: vec![s.key("crouch")],
        sprint: vec![s.key("sprint")],
        ..fresh
    };
}

/// The player stands while a menu is up.
fn gate(menus: Res<Menus>, mut controls: ResMut<Controls>) {
    let on = !menus.is_open();
    if controls.enabled != on {
        controls.enabled = on;
    }
}

fn presses(
    mut presses: MessageReader<MenuPressed>,
    mut menus: ResMut<Menus>,
    mut player: Query<(&mut Transform, &mut Look), With<Player>>,
) {
    for p in presses.read() {
        match p.id.as_str() {
            "play" => {
                for (_, mut l) in &mut player {
                    *l = Look {
                        yaw: 0.0,
                        pitch: -0.08,
                    };
                }
            }
            "leave" => {
                for (mut t, _) in &mut player {
                    t.translation = START;
                }
                menus.close();
                menus.open("title");
            }
            _ => {}
        }
    }
}

fn beats(mut beats: MessageReader<MenuBeat>, ours: Res<Ours>, mut audio: ResMut<Audio>) {
    for b in beats.read() {
        let (which, volume) = match b {
            MenuBeat::Moved => (0, 0.25),
            MenuBeat::Changed => (0, 0.4),
            MenuBeat::Pressed => (1, 0.5),
            MenuBeat::Opened => (2, 0.4),
            MenuBeat::Back => (3, 0.4),
        };
        audio.play(&ours.sounds[which], Sound::default().volume(volume));
    }
}

/// Behind the title the view goes slowly round.
fn idle(time: Res<Time<Real>>, menus: Res<Menus>, mut looks: Query<&mut Look, With<Player>>) {
    if menus.current() == Some("title") {
        for mut l in &mut looks {
            l.yaw = (time.elapsed_secs() * 0.05).sin() * 0.55;
            l.pitch = -0.10;
        }
    }
}

/// For the page's own test: what is up, and where its words are.
fn places(
    menus: Res<Menus>,
    settings: Res<Settings>,
    windows: Query<&Window>,
    words: Query<(&Text, &UiGlobalTransform)>,
    mut extra: ResMut<Extra>,
) {
    let dots = windows.single().map_or(1.0, |w| w.scale_factor());
    let at: Vec<String> = words
        .iter()
        .filter(|(t, _)| !t.0.contains(['"', '\\']))
        .map(|(t, p)| {
            let p = p.translation / dots;
            format!("\"{}\":[{:.0},{:.0}]", t.0, p.x, p.y)
        })
        .collect();
    extra.0 = format!(
        ",\"menu\":\"{}\",\"volume\":{},\"jump\":\"{}\",\"words\":{{{}}}",
        menus.current().unwrap_or(""),
        settings.number("volume"),
        key_name(settings.key("jump")),
        at.join(",")
    );
}
