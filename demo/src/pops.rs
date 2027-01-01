//! `bevy_popfx` and `bevy_worklet_audio`: click or tap the ground to throw an
//! effect.
//!
//! Knobs: `effect` (its place in `Pop::ALL`), `stall` makes every frame that
//! many ms late, `auto=1` throws one of each in turn, `speed=0.1` is slow
//! motion, `bevy_audio=1` plays the hum through Bevy's own audio (only built
//! with the `compare` feature).

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_popfx::{Pop, PopFx, PopFxPlugin, Throw};
use bevy_worklet_audio::{Audio, Clip, Ear, LoopingSound, Sound, WorkletAudioPlugin};

use crate::{say, Knobs};

#[derive(Resource)]
struct Sounds {
    boom: Handle<Clip>,
    hit: Handle<Clip>,
    chime: Handle<Clip>,
    splash: Handle<Clip>,
}

/// The fire in the corner.
const FIRE: Vec3 = Vec3::new(-3.2, 0.15, -1.5);

pub fn plugin(app: &mut App) {
    app.add_plugins((PopFxPlugin::default(), WorkletAudioPlugin::default()))
        .insert_resource(ClearColor(Color::srgb(0.06, 0.07, 0.1)))
        .add_systems(Startup, setup)
        .add_systems(Update, (throw, burn, status, stall));
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    knobs: Res<Knobs>,
    mut time: ResMut<Time<Virtual>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if knobs.on("speed") {
        time.set_relative_speed(knobs.get("speed"));
    }
    commands.insert_resource(Sounds {
        boom: assets.load("boom.wav"),
        hit: assets.load("hit.wav"),
        chime: assets.load("chime.wav"),
        splash: assets.load("splash.wav"),
    });
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 2.6, 6.5).looking_at(Vec3::new(0.0, 0.8, 0.0), Vec3::Y),
        Ear,
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 5_000.0,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.27, 0.3),
            perceptual_roughness: 0.95,
            ..default()
        })),
    ));
    let cube = meshes.add(Cuboid::from_length(1.0));
    let paint = materials.add(Color::srgb(0.55, 0.42, 0.3));
    for (x, z, s) in [(2.8, -1.8, 1.2), (3.6, -0.4, 0.8), (-1.6, -3.5, 1.6)] {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(paint.clone()),
            Transform::from_xyz(x, s / 2.0, z).with_scale(Vec3::splat(s)),
        ));
    }
    #[cfg(feature = "compare")]
    if knobs.on("bevy_audio") {
        commands.spawn((
            AudioPlayer::new(assets.load("hum.wav")),
            PlaybackSettings::LOOP,
        ));
        return;
    }
    commands.spawn((
        Transform::from_translation(FIRE),
        LoopingSound::new(
            assets.load("hum.wav"),
            Sound::default().volume(0.15).range(8.0, 60.0),
        ),
    ));
}

fn throw(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    window: Single<&Window, With<PrimaryWindow>>,
    cam: Single<(&Camera, &GlobalTransform)>,
    sounds: Res<Sounds>,
    mut knobs: ResMut<Knobs>,
    (mut fx, mut audio): (ResMut<PopFx>, ResMut<Audio>),
    mut next: Local<f32>,
) {
    let mut places = Vec::new();
    if knobs.on("auto") {
        if time.elapsed_secs() < *next {
            return;
        }
        *next = time.elapsed_secs() + 0.8;
        let following = (knobs.get("effect") as usize + 1) % Pop::ALL.len();
        knobs.set("effect", following as f32);
        places.push(Vec3::new(0.0, 0.3, 0.5));
    }
    let pressed = mouse
        .just_pressed(MouseButton::Left)
        .then(|| window.cursor_position())
        .flatten();
    for at in pressed
        .into_iter()
        .chain(touches.iter_just_pressed().map(|t| t.position()))
    {
        let Ok(ray) = cam.0.viewport_to_world(cam.1, at) else {
            continue;
        };
        // The sky is far away.
        let t = ray
            .intersect_plane(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))
            .unwrap_or(25.0);
        places.push(ray.get_point(t.min(25.0)) + Vec3::Y * 0.1);
    }
    let what = Pop::ALL[knobs.get("effect") as usize % Pop::ALL.len()];
    let tint = match what {
        Pop::Pickup => Color::srgb(1.0, 0.8, 0.25),
        Pop::Magic => Color::srgb(0.45, 0.4, 1.0),
        _ => Color::srgb(0.66, 0.6, 0.5),
    };
    for at in places {
        // A big sprite at floor level is cut off where it meets the floor.
        let at = match what {
            Pop::Pickup | Pop::Magic | Pop::Explosion | Pop::Smoke => at + Vec3::Y * 1.1,
            _ => at,
        };
        // Life-size is right for a first-person game; this camera stands back.
        fx.throw(what, Throw::at(at).tinted(tint).scaled(2.0));
        let (clip, volume) = match what {
            Pop::Explosion => (&sounds.boom, 1.0),
            Pop::Plume => (&sounds.boom, 0.4),
            Pop::Splash | Pop::Blood | Pop::Leaves | Pop::Smoke | Pop::Fire => {
                (&sounds.splash, 0.5)
            }
            Pop::Pickup | Pop::Magic => (&sounds.chime, 0.5),
            _ => (&sounds.hit, 0.6),
        };
        let pitch = 0.92 + 0.16 * (time.elapsed_secs() * 7.3).fract();
        audio.play(
            clip,
            Sound::at(at).volume(volume).pitch(pitch).range(7.0, 60.0),
        );
    }
}

/// A flame that burns: a lick of fire and a wisp of smoke, over and over.
fn burn(time: Res<Time>, mut fx: ResMut<PopFx>, mut due: Local<(f32, f32)>) {
    let now = time.elapsed_secs();
    if now > due.0 {
        due.0 = now + 0.04;
        fx.throw(Pop::Fire, Throw::at(FIRE).scaled(2.0));
    }
    if now > due.1 {
        due.1 = now + 0.5;
        fx.throw(Pop::Smoke, Throw::at(FIRE + Vec3::Y * 0.7).scaled(0.6));
    }
}

fn status(fx: Res<PopFx>, audio: Res<Audio>, knobs: Res<Knobs>) {
    say(format!(
        r#"{{"particles":{},"sound":{},"effect":{}}}"#,
        fx.live(),
        audio.running(),
        knobs.get("effect") as usize,
    ));
}

/// Make the frame late, as a level loading or a big spawn does.
fn stall(knobs: Res<Knobs>) {
    let ms = f64::from(knobs.get("stall").clamp(0.0, 500.0));
    #[cfg(target_arch = "wasm32")]
    if ms > 0.0 {
        if let Some(p) = web_sys::window().and_then(|w| w.performance()) {
            let end = p.now() + ms;
            while p.now() < end {}
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    if ms > 0.0 {
        std::thread::sleep(std::time::Duration::from_secs_f64(ms / 1000.0));
    }
}
