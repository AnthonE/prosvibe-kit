use std::time::Duration;

use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{CursorGrabMode, CursorOptions};
use bevy_menus::*;

#[derive(Resource, Default)]
struct Heard(Vec<String>, Vec<MenuBeat>);

/// An app with a window nobody sees, 20 frames a second, and nothing kept.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins.set(RenderPlugin {
            render_creation: bevy::render::settings::WgpuSettings {
                backends: None,
                ..default()
            }
            .into(),
            ..default()
        }),
        MenuPlugin::new("")
            .menu(
                "title",
                Menu::title("A Game")
                    .close("Play", "play")
                    .open("Settings", "settings")
                    .ask("Erase", "erase", "Erase it all?")
                    .quit("Quit"),
            )
            .menu(
                "pause",
                Menu::new("Paused")
                    .pauses()
                    .close("Resume", "resume")
                    .open("Settings", "settings"),
            )
            .menu(
                "settings",
                Menu::new("Settings")
                    .label("Sound")
                    .slider("Volume", "volume", 0.0..=1.0, 0.8)
                    .toggle("Shake", "shake", true)
                    .choice("Look", "look", ["A", "B", "C"], 0)
                    .label("Keys")
                    .key("Jump", "jump", KeyCode::Space)
                    .key("Duck", "duck", KeyCode::KeyC)
                    .reset("Reset"),
            )
            .start("title")
            .pause("pause")
            .takes_mouse(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        50,
    )))
    .init_resource::<Heard>()
    .add_systems(
        Update,
        |mut h: ResMut<Heard>,
         mut p: MessageReader<MenuPressed>,
         mut b: MessageReader<MenuBeat>| {
            h.0.extend(p.read().map(|p| p.id.clone()));
            h.1.extend(b.read().copied());
        },
    );
    app.finish();
    app.cleanup();
    app.world_mut().spawn(Camera2d);
    app.update();
    app
}

fn key(app: &mut App, k: KeyCode, state: ButtonState) {
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<Window>>()
        .single(app.world())
        .unwrap();
    app.world_mut().write_message(KeyboardInput {
        key_code: k,
        logical_key: Key::Unidentified(NativeKey::Unidentified),
        state,
        text: None,
        repeat: false,
        window,
    });
}

/// Press one and let go.
fn tap(app: &mut App, k: KeyCode) {
    key(app, k, ButtonState::Pressed);
    app.update();
    key(app, k, ButtonState::Released);
    app.update();
}

fn taps(app: &mut App, all: &[KeyCode]) {
    for k in all {
        tap(app, *k);
    }
}

fn now(app: &App) -> Option<String> {
    app.world().resource::<Menus>().current().map(Into::into)
}

fn set(app: &App) -> &Settings {
    app.world().resource::<Settings>()
}

fn words(app: &mut App) -> Vec<String> {
    app.world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|t| t.0.clone())
        .collect()
}

use KeyCode::{
    ArrowDown as Down, ArrowLeft as Left, ArrowRight as Right, ArrowUp as Up, Enter, Escape,
};

#[test]
fn there_and_back_by_keys() {
    let mut app = app();
    assert_eq!(now(&app).as_deref(), Some("title"));
    tap(&mut app, Escape);
    assert_eq!(
        now(&app).as_deref(),
        Some("title"),
        "there is no way back from it"
    );
    taps(&mut app, &[Down, Enter]);
    assert_eq!(now(&app).as_deref(), Some("settings"));
    assert!(words(&mut app).contains(&"Back".into()), "given a way out");
    // Up from the first is the last: Back.
    taps(&mut app, &[Up, Enter]);
    assert_eq!(now(&app).as_deref(), Some("title"));
    assert!(words(&mut app).contains(&"A Game".into()));
    // On the button it came from, and Play is over that.
    taps(&mut app, &[Up, Enter]);
    assert_eq!(now(&app), None);
    assert_eq!(app.world().resource::<Heard>().0, ["play"]);
    assert!(words(&mut app).is_empty(), "nothing is left on the screen");
}

#[test]
fn a_pause_stops_the_clock_and_gives_the_mouse_back() {
    let mut app = app();
    let grab = |app: &mut App| {
        app.world_mut()
            .query::<&CursorOptions>()
            .single(app.world())
            .unwrap()
            .grab_mode
    };
    assert_eq!(grab(&mut app), CursorGrabMode::None);
    tap(&mut app, Enter);
    assert_eq!(
        grab(&mut app),
        CursorGrabMode::Locked,
        "the game's, once it starts"
    );
    tap(&mut app, Escape);
    assert_eq!(now(&app).as_deref(), Some("pause"));
    assert_eq!(grab(&mut app), CursorGrabMode::None);
    assert!(app.world().resource::<Time<Virtual>>().is_paused());
    // Still, a page further in.
    taps(&mut app, &[Down, Enter]);
    assert_eq!(now(&app).as_deref(), Some("settings"));
    assert!(app.world().resource::<Time<Virtual>>().is_paused());
    taps(&mut app, &[Escape, Escape]);
    assert_eq!(now(&app), None);
    assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    assert_eq!(grab(&mut app), CursorGrabMode::Locked);
}

#[test]
fn settings_move_and_say_so() {
    let mut app = app();
    taps(&mut app, &[Down, Enter]);
    app.world_mut().resource_mut::<Heard>().1.clear();
    taps(&mut app, &[Left, Left]);
    assert_eq!(set(&app).number("volume"), 0.7);
    assert!(words(&mut app).contains(&"70%".into()));
    taps(&mut app, &[Down, Enter]);
    assert!(!set(&app).on("shake"));
    taps(&mut app, &[Right, Right]);
    assert!(set(&app).on("shake"));
    taps(&mut app, &[Down, Left]);
    assert_eq!(set(&app).pick("look"), 2, "round the end");
    tap(&mut app, Enter);
    assert_eq!(set(&app).pick("look"), 0);
    let changes = app
        .world()
        .resource::<Heard>()
        .1
        .iter()
        .filter(|b| **b == MenuBeat::Changed)
        .count();
    assert_eq!(changes, 6, "one for each that did something");
    // Held to the end, it stops there.
    taps(&mut app, &[Up, Up]);
    key(&mut app, Left, ButtonState::Pressed);
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(set(&app).number("volume"), 0.0);
}

#[test]
fn a_key_is_changed_or_left_or_swapped() {
    let mut app = app();
    taps(&mut app, &[Down, Enter, Down, Down, Down, Enter]);
    assert!(words(&mut app).contains(&"Press a key".into()));
    tap(&mut app, Escape);
    assert_eq!(
        now(&app).as_deref(),
        Some("settings"),
        "Esc leaves it as it was"
    );
    assert_eq!(set(&app).key("jump"), KeyCode::Space);
    taps(&mut app, &[Enter, KeyCode::KeyC]);
    assert_eq!(set(&app).key("jump"), KeyCode::KeyC);
    assert_eq!(set(&app).key("duck"), KeyCode::Space);
    // One that means something to the menu, too.
    taps(&mut app, &[Enter, Enter]);
    assert_eq!(set(&app).key("jump"), Enter);
    assert!(!words(&mut app).contains(&"Press a key".into()));
}

#[test]
fn what_cannot_be_undone_asks_and_no_is_first() {
    let mut app = app();
    taps(&mut app, &[Down, Down, Enter]);
    assert!(words(&mut app).contains(&"Erase it all?".into()));
    tap(&mut app, Enter);
    assert_eq!(now(&app).as_deref(), Some("title"));
    assert!(app.world().resource::<Heard>().0.is_empty());
    taps(&mut app, &[Enter, Up, Enter]);
    assert_eq!(app.world().resource::<Heard>().0, ["erase"]);
    assert_eq!(now(&app).as_deref(), Some("title"));
    // And a reset.
    taps(&mut app, &[Up, Enter, Left]);
    assert_eq!(set(&app).number("volume"), 0.75);
    taps(&mut app, &[Up, Up, Enter, Up, Enter]);
    assert_eq!(set(&app).number("volume"), 0.8);
    assert_eq!(now(&app).as_deref(), Some("settings"));
}

#[test]
fn the_skin_changes_while_it_is_up() {
    let mut app = app();
    *app.world_mut().resource_mut::<MenuSkin>() = MenuSkin::candy();
    app.update();
    app.update();
    let n = words(&mut app).iter().filter(|w| *w == "A Game").count();
    assert_eq!(n, 1);
}

#[test]
fn a_missing_menu_is_a_warning() {
    let mut app = app();
    app.world_mut().resource_mut::<Menus>().open("nowhere");
    app.update();
    assert_eq!(now(&app).as_deref(), Some("title"));
}
