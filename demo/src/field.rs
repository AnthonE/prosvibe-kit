//! `bevy_meadow`, with the rest of the kit in it: hills, a path, a hut, a
//! ball that rolls a trail. Click the ground for a blast, drag to look round.
//!
//! Knobs: `kind` (0 a meadow, 1 a lawn, 2 savanna), `wind` 0 to 1, `flowers`,
//! `distance` it is drawn to, `bare=1` with no grass, `view=1` and `view=2` stand lower, `still=1` holds
//! the ball, `tread` is how wide it treads, `prepass=1` lays depth, normals and motion first, `bang=1` sets
//! one off every few seconds.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_meadow::{Meadow, MeadowPlugin, NoGrass, Treads, Wind};
use bevy_popfx::{Pop, PopFx, PopFxPlugin, Throw};
use bevy_weathered::{Weathered, WeatheredPlugin};
use bevy_worklet_audio::{Audio, Clip, Ear, Sound, WorkletAudioPlugin};

use crate::yard::{look, Orbit};
use crate::Knobs;

const SIZE: f32 = 160.0;
const CUTS: u32 = 120;

/// The lie of the land.
fn height(x: f32, z: f32) -> f32 {
    let far = (Vec2::new(x, z).length() / 60.0).min(1.5);
    let hills =
        (x * 0.055 + 1.0).sin() * (z * 0.047).cos() * 2.4 + (x * 0.021 - z * 0.033).sin() * 2.6;
    hills * far + (x * 0.16).sin() * (z * 0.13 + 2.0).sin() * 0.22
}

/// How far from the middle of the path.
fn off_path(x: f32, z: f32) -> f32 {
    (x - 3.0 - (z * 0.13).sin() * 2.2).abs()
}

fn land() -> Mesh {
    let mut pos = Vec::new();
    let mut nor = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();
    let step = SIZE / CUTS as f32;
    for j in 0..=CUTS {
        for i in 0..=CUTS {
            let (x, z) = (i as f32 * step - SIZE * 0.5, j as f32 * step - SIZE * 0.5);
            pos.push([x, height(x, z), z]);
            let d = 0.2;
            nor.push(
                Vec3::new(
                    height(x - d, z) - height(x + d, z),
                    2.0 * d,
                    height(x, z - d) - height(x, z + d),
                )
                .normalize()
                .to_array(),
            );
            let t = ((off_path(x, z) - 0.7) / 0.9).clamp(0.0, 1.0);
            let c = Vec3::new(0.20, 0.145, 0.085).lerp(Vec3::new(0.085, 0.118, 0.030), t);
            col.push([c.x, c.y, c.z, 1.0]);
        }
    }
    for j in 0..CUTS {
        for i in 0..CUTS {
            let a = j * (CUTS + 1) + i;
            let b = a + CUTS + 1;
            idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(bevy::mesh::Indices::U32(idx))
}

fn grass(knobs: &Knobs) -> Meadow {
    let m = match knobs.get("kind") as u8 {
        1 => Meadow::lawn(),
        2 => Meadow::savanna(),
        _ => Meadow::default(),
    };
    let flowers = knobs.or("flowers", m.flowers);
    let m = Meadow {
        distance: knobs.or("distance", m.distance),
        ..m
    };
    m.flowers(flowers).only_where(|at, _| {
        // Ragged at the path's edge, not a line.
        ((off_path(at.x, at.z) - 0.75) / 0.7).clamp(0.0, 1.0)
    })
}

#[derive(Component)]
struct Land;

#[derive(Component)]
struct Ball;

#[derive(Resource)]
struct Soil(Handle<StandardMaterial>);

#[derive(Resource)]
struct Boom(Handle<Clip>);

pub fn plugin(app: &mut App) {
    app.add_plugins((
        MeadowPlugin,
        WeatheredPlugin,
        PopFxPlugin::default(),
        WorkletAudioPlugin::default(),
    ))
    .insert_resource(ClearColor(Color::srgb(0.60, 0.72, 0.84)))
    .add_systems(Startup, setup)
    .add_systems(Update, (grow, roll, blast, look));
}

fn setup(
    mut commands: Commands,
    knobs: Res<Knobs>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Boom(assets.load("boom.wav")));
    let (eye, at) = match knobs.get("view") as u8 {
        1 => (Vec3::new(-2.0, 0.9, 8.0), Vec3::new(-1.0, 0.6, 0.0)),
        2 => (Vec3::new(-6.0, 7.0, 9.0), Vec3::new(0.0, 0.0, 0.0)),
        _ => (Vec3::new(-3.5, 2.3, 10.5), Vec3::new(0.0, 0.9, 0.0)),
    };
    let orbit = Orbit::from(eye, at);
    let mut eye_is = commands.spawn((
        Camera3d::default(),
        Ear,
        orbit.place(),
        orbit,
        AmbientLight {
            color: Color::srgb(0.75, 0.86, 1.0),
            brightness: 600.0,
            ..default()
        },
        DistanceFog {
            color: Color::srgb(0.60, 0.72, 0.84),
            falloff: FogFalloff::from_visibility_colors(
                150.0,
                Color::srgb(0.58, 0.66, 0.72),
                Color::srgb(0.60, 0.72, 0.84),
            ),
            ..default()
        },
    ));
    if knobs.on("prepass") {
        eye_is.insert((
            bevy::core_pipeline::prepass::DepthPrepass,
            bevy::core_pipeline::prepass::NormalPrepass,
            bevy::core_pipeline::prepass::MotionVectorPrepass,
        ));
    }
    commands.spawn((
        DirectionalLight {
            illuminance: 10_000.0,
            color: Color::srgb(1.0, 0.94, 0.82),
            shadow_maps_enabled: true,
            ..default()
        },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 40.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-6.0, 6.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let soil = materials.add(StandardMaterial {
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    commands.insert_resource(Soil(soil.clone()));
    commands.spawn((
        Land,
        Mesh3d(meshes.add(land())),
        MeshMaterial3d(soil),
        // Mottled and gritty under the grass.
        Weathered {
            dust: 0.0,
            grime: 0.0,
            streaks: 0.0,
            relief: 1.5,
            mottle: 0.3,
            ..Weathered::rock()
        },
    ));
    let mut paint = |r, g, b| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.9,
            ..default()
        })
    };
    let (stone, wood, rock, red) = (
        paint(0.62, 0.57, 0.48),
        paint(0.5, 0.36, 0.23),
        paint(0.47, 0.43, 0.38),
        paint(0.66, 0.14, 0.10),
    );
    let on = |x: f32, z: f32, up: f32| Vec3::new(x, height(x, z) + up, z);
    // A ruined wall and its doorway, a crate, some rocks.
    for (x, z, w, h) in [(-5.2, -4.0, 2.6, 2.4), (-1.6, -4.0, 2.2, 1.5)] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(w, h + 0.6, 0.5))),
            MeshMaterial3d(stone.clone()),
            Transform::from_translation(on(x, z, h * 0.5 - 0.3)),
            Weathered::stone(),
            NoGrass::rect(w + 0.1, 0.6),
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_length(0.9))),
        MeshMaterial3d(wood),
        Transform::from_translation(on(-3.3, -2.0, 0.42)).with_rotation(Quat::from_rotation_y(0.5)),
        Weathered::planks(),
        NoGrass::rect(0.95, 0.95),
    ));
    for (x, z, s) in [(6.3, -2.0, 1.0), (7.3, -1.2, 0.6), (-8.0, 2.5, 0.7)] {
        commands.spawn((
            Mesh3d(meshes.add(Sphere::new(1.0).mesh().ico(3).unwrap())),
            MeshMaterial3d(rock.clone()),
            Transform::from_translation(on(x, z, 0.1)).with_scale(Vec3::new(1.2, 0.75, 0.9) * s),
            Weathered::rock(),
            NoGrass::circle(s * 0.8),
        ));
    }
    commands.spawn((
        Ball,
        Mesh3d(meshes.add(Sphere::new(0.45))),
        MeshMaterial3d(red),
        Transform::from_translation(on(0.0, 2.0, 0.45)),
        Weathered::paint().moving(),
        Treads {
            radius: knobs.or("tread", 0.8),
        },
    ));
}

/// Sow it, and again when a knob moves.
fn grow(
    mut commands: Commands,
    knobs: Res<Knobs>,
    mut wind: ResMut<Wind>,
    mut was: Local<Option<(f32, f32, bool, f32)>>,
    land: Query<Entity, With<Land>>,
    soil: Res<Soil>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    wind.strength = knobs.or("wind", 0.4);
    let now = (
        knobs.get("kind"),
        knobs.or("flowers", -1.0),
        knobs.on("bare"),
        knobs.get("distance"),
    );
    let Ok(e) = land.single() else { return };
    if *was == Some(now) {
        return;
    }
    *was = Some(now);
    // Dry ground under dry grass.
    if let Some(mut m) = materials.get_mut(&soil.0) {
        m.base_color = if now.0 == 2.0 {
            Color::linear_rgb(1.35, 1.12, 1.3)
        } else {
            Color::WHITE
        };
    }
    if now.2 {
        commands.entity(e).remove::<Meadow>();
    } else {
        commands.entity(e).insert(grass(&knobs));
    }
}

/// Round and about, wandering, rolling as it goes.
fn roll(time: Res<Time>, knobs: Res<Knobs>, mut q: Query<&mut Transform, With<Ball>>) {
    let t = if knobs.on("still") {
        0.0
    } else {
        time.elapsed_secs() * 0.42
    };
    let (x, z) = (-1.2 + (t * 1.0).sin() * 4.2, 1.6 + (t * 1.7).sin() * 2.4);
    for mut at in &mut q {
        let to = Vec3::new(x, height(x, z) + 0.45, z);
        let way = to - at.translation;
        if let Some(axis) = Vec3::Y.cross(way).try_normalize() {
            at.rotate(Quat::from_axis_angle(axis, way.length() / 0.45));
        }
        at.translation = to;
    }
}

/// A click that isn't a drag: a blast where it lands.
fn blast(
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    window: Single<&Window, With<PrimaryWindow>>,
    cam: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    boom: Res<Boom>,
    time: Res<Time>,
    knobs: Res<Knobs>,
    mut next: Local<f32>,
    mut from: Local<Option<Vec2>>,
    (mut fx, mut wind, mut audio): (ResMut<PopFx>, ResMut<Wind>, ResMut<Audio>),
) {
    if knobs.on("bang") && time.elapsed_secs() > *next {
        *next = time.elapsed_secs() + 4.0;
        wind.blast(Vec3::new(-0.5, 0.0, 3.5), 1.0);
        fx.throw(
            Pop::Plume,
            Throw::at(Vec3::new(-0.5, height(-0.5, 3.5), 3.5)).scaled(1.5),
        );
    }
    let here = window.cursor_position();
    if mouse.just_pressed(MouseButton::Left) {
        *from = here;
    }
    let click = (mouse.just_released(MouseButton::Left))
        .then(|| here.zip(from.take()))
        .flatten()
        .filter(|(a, b)| a.distance(*b) < 6.0)
        .map(|(a, _)| a);
    let taps = touches
        .iter_just_released()
        .filter(|t| t.position().distance(t.start_position()) < 10.0)
        .map(|t| t.position());
    for p in click.into_iter().chain(taps) {
        let Ok(ray) = cam.0.viewport_to_world(cam.1, p) else {
            continue;
        };
        // Step along it till it is under the ground.
        let Some(at) = (1..400)
            .map(|i| ray.get_point(i as f32 * 0.15))
            .find(|p| p.y < height(p.x, p.z))
        else {
            continue;
        };
        fx.throw(Pop::Explosion, Throw::at(at + Vec3::Y * 0.9).scaled(1.4));
        fx.throw(
            Pop::Plume,
            Throw::at(at)
                .scaled(1.5)
                .tinted(Color::srgb(0.45, 0.38, 0.28)),
        );
        wind.blast(at, 1.0);
        audio.play(&boom.0, Sound::at(at).range(8.0, 90.0));
    }
}
