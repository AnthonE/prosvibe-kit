//! A small game to start from: an island, and eight sparks to find.
//!
//! - `world.rs`: the island and what stands on it
//! - `player.rs`: who you are
//! - `goal.rs`: the sparks, the clock and winning. **Your game goes here.**
//! - `hud.rs`: what is on the screen while you play
//! - `menus.rs`: title, pause, settings
//! - `sounds.rs`: every sound

mod goal;
mod hud;
mod menus;
mod player;
mod sounds;
mod world;

use bevy::prelude::*;

/// The game's name, on the title screen, the window and the web page.
pub const TITLE: &str = "Eight Sparks";

/// Where the game is. Run a system in one with `.run_if(in_state(Stage::Play))`,
/// or as it starts with `OnEnter(Stage::Play)`.
#[derive(States, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Stage {
    #[default]
    Title,
    Play,
    Won,
}

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: TITLE.into(),
                        // The web page's, and as big as it.
                        canvas: Some("#game".into()),
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    // Or a web host's "not found" page is read as one.
                    meta_check: bevy::asset::AssetMetaCheck::Never,
                    ..default()
                }),
            game,
        ))
        .run();
}

fn game(app: &mut App) {
    app.init_state::<Stage>().add_plugins((
        world::plugin,
        player::plugin,
        goal::plugin,
        hud::plugin,
        menus::plugin,
        sounds::plugin,
    ));
}

/// The whole game, run with no window and nothing drawn.
#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::render::{settings::WgpuSettings, RenderPlugin};
    use bevy::time::TimeUpdateStrategy;
    use bevy_menus::{MenuPressed, Menus};
    use bevy_player::{Body, Look, Player, Solids, Steer};

    use super::*;

    fn stage(app: &App) -> Stage {
        *app.world().resource::<State<Stage>>().get()
    }

    fn frames(app: &mut App, n: usize) {
        for _ in 0..n {
            app.update();
        }
    }

    fn press(app: &mut App, id: &str) {
        app.world_mut().resource_mut::<Menus>().close();
        app.world_mut()
            .write_message(MenuPressed { id: id.to_string() });
        frames(app, 3);
    }

    /// The title screen of a new game, 60 frames a second however fast they really
    /// go. Its window is 1280 by 720, as far as the UI knows.
    fn new_game() -> App {
        let mut app = App::new();
        app.add_plugins((
            DefaultPlugins
                .set(RenderPlugin {
                    render_creation: WgpuSettings {
                        backends: None,
                        ..default()
                    }
                    .into(),
                    ..default()
                })
                .disable::<bevy::winit::WinitPlugin>(),
            game,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_micros(
            16_667,
        )));
        app.finish();
        app.cleanup();
        frames(&mut app, 3);
        assert_eq!(app.world().resource::<Menus>().current(), Some("title"));
        app
    }

    #[test]
    fn it_can_be_won_and_played_again() {
        let mut app = new_game();
        for _ in 0..2 {
            press(&mut app, "play");
            assert_eq!(stage(&app), Stage::Play);
            let run = app.world().resource::<goal::Run>();
            assert_eq!((run.found, run.of), (0, goal::places().count()));
            // It lands on the island, and stays there.
            frames(&mut app, 90);
            let body = app
                .world_mut()
                .query::<&Body>()
                .single(app.world())
                .unwrap();
            assert!(body.grounded, "{body:?}");

            for (i, spark) in goal::places().enumerate() {
                // Put over it, it comes down past it onto something to stand on.
                app.world_mut()
                    .query_filtered::<&mut Transform, With<player::You>>()
                    .single_mut(app.world_mut())
                    .unwrap()
                    .translation = spark + Vec3::new(0.0, 0.3, 0.0);
                frames(&mut app, 60);
                let body = app
                    .world_mut()
                    .query::<&Body>()
                    .single(app.world())
                    .unwrap();
                assert!(
                    body.grounded && body.feet.distance(spark) < 2.0,
                    "nothing to stand on by spark {i}, at {spark}: {}",
                    body.feet
                );
                assert_eq!(app.world().resource::<goal::Run>().found, i + 1);
            }
            assert_eq!(stage(&app), Stage::Won);
            assert_eq!(app.world().resource::<Menus>().current(), Some("won"));
        }
        press(&mut app, "leave");
        assert_eq!(stage(&app), Stage::Title);
        assert_eq!(app.world().resource::<Menus>().current(), Some("title"));
    }

    #[test]
    fn the_land_is_as_high_as_it_says() {
        let mut app = new_game();
        frames(&mut app, 30);
        let solids = app.world().resource::<Solids>();
        for (x, z) in [(5.0, 14.0), (-4.0, 18.0), (18.0, -6.0), (-20.0, 8.0)] {
            let hit = solids
                .ray(Vec3::new(x, 30.0, z), Dir3::NEG_Y, 60.0)
                .expect("there is land here");
            let off = hit.at.y - world::height(x, z);
            assert!(off.abs() < 0.1, "{off} off at {x}, {z}");
        }
    }

    /// Walked at from either side and not quite straight, with nothing held but the
    /// way, it ducks by itself: a phone has no crouch.
    #[test]
    fn the_arch_is_walked_under() {
        let mut app = new_game();
        press(&mut app, "play");
        let e = app
            .world_mut()
            .query_filtered::<Entity, With<player::You>>()
            .single(app.world())
            .unwrap();
        for (from, to) in [(9.0, 17.0), (17.0, 9.0)] {
            for aside in [-1.0, 0.0, 1.0] {
                let start = Vec3::new(12.0 + aside, world::height(12.0, from) + 0.1, from);
                let mut me = app.world_mut().entity_mut(e);
                me.get_mut::<Player>().unwrap().controlled = false;
                me.get_mut::<Transform>().unwrap().translation = start;
                *me.get_mut::<Look>().unwrap() =
                    Look::toward(start, Vec3::new(12.0, start.y, 13.0));
                *me.get_mut::<Steer>().unwrap() = Steer {
                    walk: Vec2::Y,
                    ..default()
                };
                frames(&mut app, 150);
                let body = app.world().get::<Body>(e).unwrap();
                let past = (body.feet.z - 13.0) * (to - 13.0f32).signum();
                assert!(
                    past > 2.0 && !body.crouched,
                    "{from} {aside}: {}",
                    body.feet
                );
            }
        }
    }
}
