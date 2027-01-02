//! Who you are: a robot, the camera behind it, and the dust it raises.
//!
//! To use a model of your own, see [`spawn`].

use bevy::prelude::*;
use bevy_meadow::{Treads, Wind};
use bevy_player::*;
use bevy_popfx::{Pop, PopFx, PopFxPlugin, Throw};

use crate::world::{SKY, START};
use crate::Stage;

pub fn plugin(app: &mut App) {
    app.add_plugins((PlayerPlugin, PopFxPlugin::default()))
        .add_systems(Startup, spawn)
        .add_systems(OnEnter(Stage::Play), to_start)
        .add_systems(Update, (lens, limbs, dust, tread, swim))
        .add_systems(Update, look_round.run_if(in_state(Stage::Title)));
}

/// The one who is playing. Ask for `With<You>` and not `With<Player>`: another
/// walker of yours may be a `Player` too.
#[derive(Component)]
pub struct You;

/// It fell in the sea. Another file can read this too: see `sounds.rs`.
#[derive(Message)]
pub struct Splashed(pub Vec3);

/// What moves: all but the feet, or a hand or a foot and its side. −1 is left.
#[derive(Component)]
enum Limb {
    Torso,
    Foot(f32),
    Hand(f32),
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // `Player::shooter()` and `Player::survival()` are two other feels, and every
    // number is a field: `Player { jump: 4.0, ..Player::platformer() }`.
    let player = commands
        .spawn((
            You,
            Player::platformer(),
            Transform::from_translation(START),
            Treads::default(),
        ))
        .id();

    commands.spawn((
        Camera3d::default(),
        PlayerCamera::third_person(),
        bevy_worklet_audio::Ear,
        AmbientLight {
            color: Color::srgb(0.75, 0.85, 1.0),
            brightness: 480.0,
            ..default()
        },
        DistanceFog {
            color: SKY,
            falloff: FogFalloff::Linear {
                start: 45.0,
                end: 160.0,
            },
            ..default()
        },
    ));

    // What it looks like: a child with a `Figure`, which leans and squashes it. For
    // a model, spawn it here in place of the shapes. A glTF faces the other way, so
    // turn it: `Transform::from_rotation(Quat::from_rotation_y(PI))`.
    // This one bends by itself ([`limbs`]), so it is only half squashed in a crouch.
    let figure = commands
        .spawn((
            Figure {
                duck: 0.5,
                ..default()
            },
            ChildOf(player),
        ))
        .id();
    let torso = commands
        .spawn((
            Limb::Torso,
            Transform::default(),
            Visibility::default(),
            ChildOf(figure),
        ))
        .id();
    let mut paint = |r, g, b| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.6,
            ..default()
        })
    };
    let (orange, cream, dark) = (
        paint(0.95, 0.45, 0.12),
        paint(0.93, 0.90, 0.84),
        paint(0.06, 0.07, 0.09),
    );
    let glow = materials.add(StandardMaterial {
        emissive: LinearRgba::rgb(0.3, 2.6, 3.2),
        ..default()
    });
    let mut part = |shape: Mesh, paint: &Handle<StandardMaterial>, at: Transform, on: Entity| {
        commands
            .spawn((
                Mesh3d(meshes.add(shape)),
                MeshMaterial3d(paint.clone()),
                at,
                ChildOf(on),
            ))
            .id()
    };
    let at = Transform::from_xyz;
    part(
        Capsule3d::new(0.31, 0.46).into(),
        &orange,
        at(0.0, 0.80, 0.0),
        torso,
    );
    part(
        Capsule3d::new(0.28, 0.07).into(),
        &cream,
        at(0.0, 1.45, 0.0),
        torso,
    );
    let visor = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    part(
        Capsule3d::new(0.11, 0.24).into(),
        &dark,
        at(0.0, 1.48, -0.20).with_rotation(visor),
        torso,
    );
    part(
        Cuboid::new(0.36, 0.42, 0.18).into(),
        &dark,
        at(0.0, 0.98, 0.33),
        torso,
    );
    for side in [-1.0, 1.0] {
        part(
            Sphere::new(0.038).into(),
            &glow,
            at(side * 0.085, 1.49, -0.295).with_scale(Vec3::new(1.0, 1.5, 0.5)),
            torso,
        );
    }
    let feet = [-1.0, 1.0].map(|side| {
        let foot = Capsule3d::new(0.105, 0.14).into();
        (
            part(foot, &dark, Transform::IDENTITY, figure),
            Limb::Foot(side),
        )
    });
    let hands = [-1.0, 1.0].map(|side| {
        let hand = Sphere::new(0.105).into();
        (
            part(hand, &cream, Transform::IDENTITY, torso),
            Limb::Hand(side),
        )
    });
    for (e, limb) in feet.into_iter().chain(hands) {
        commands.entity(e).insert(limb);
    }
}

/// To move a player, write its `Transform`.
fn to_start(mut player: Single<(&mut Transform, &mut Look, &mut Body), With<You>>) {
    let (place, look, body) = &mut *player;
    place.translation = START;
    **look = Look {
        yaw: 0.0,
        pitch: -0.1,
    };
    body.velocity = Vec3::ZERO;
}

/// Behind the title the view goes slowly round.
fn look_round(time: Res<Time<Real>>, mut look: Single<&mut Look, With<You>>) {
    look.yaw = (time.elapsed_secs() * 0.05).sin() * 0.7;
    look.pitch = -0.12;
}

/// How much the camera sees: more up and down on a phone held upright, or it sees
/// too little to the sides.
fn lens(window: Single<&Window>, mut lens: Single<&mut Projection, With<PlayerCamera>>) {
    let upright = window.width() < window.height();
    let want = if upright { 1.35 } else { 1.0 };
    if let Projection::Perspective(now) = &**lens {
        if now.fov != want {
            **lens = Projection::Perspective(PerspectiveProjection {
                fov: want,
                near: 0.05,
                ..now.clone()
            });
        }
    }
}

/// Its feet and hands go with its steps.
fn limbs(
    time: Res<Time>,
    body: Single<&Body, With<You>>,
    mut limbs: Query<(&Limb, &mut Transform)>,
    // How much it is running, and how much it is in the air, 0 to 1.
    mut run: Local<f32>,
    mut air: Local<f32>,
) {
    let ease = 1.0 - (-12.0 * time.delta_secs()).exp();
    let (running, flying) = if body.grounded {
        ((body.speed() / 4.0).min(1.0), 0.0)
    } else {
        (0.0, 1.0)
    };
    *run += (running - *run) * ease;
    *air += (flying - *air) * ease;
    for (limb, mut t) in &mut limbs {
        // `stride` counts steps, so a foot is down at each whole one.
        let phase =
            |side: f32| (body.stride + if side < 0.0 { 0.0 } else { 1.0 }) * std::f32::consts::PI;
        match limb {
            // Down between its feet in a crouch, and bent forward.
            Limb::Torso => {
                t.translation = Vec3::new(0.0, -0.26, 0.06) * body.duck;
                t.rotation = Quat::from_rotation_x(-0.22 * body.duck);
            }
            Limb::Foot(side) => {
                let (up, ahead) = ((-phase(*side).sin()).max(0.0), phase(*side).cos());
                t.translation = Vec3::new(
                    side * (0.16 + 0.12 * body.duck),
                    0.1 + up * 0.24 * *run + *air * 0.16,
                    -ahead * 0.34 * *run + *air * side * 0.14,
                );
                t.rotation = Quat::from_rotation_x(
                    std::f32::consts::FRAC_PI_2 - up * 0.9 * *run - *air * 0.5,
                );
            }
            Limb::Hand(side) => {
                let ahead = phase(-side).cos();
                t.translation = Vec3::new(
                    side * (0.44 + *air * 0.12),
                    0.85 + *air * 0.38,
                    -ahead * 0.30 * *run - 0.04,
                );
            }
        }
    }
}

/// Dust under its feet, and a ring through the grass when it lands hard.
fn dust(
    mut steps: MessageReader<Footstep>,
    mut lands: MessageReader<Landed>,
    mut fx: ResMut<PopFx>,
    mut wind: ResMut<Wind>,
) {
    let soil = Color::srgb(0.55, 0.50, 0.38);
    for s in steps.read().filter(|s| s.speed > 4.0) {
        fx.throw(
            Pop::Dust,
            Throw::at(s.at + Vec3::Y * 0.05).tinted(soil).scaled(0.35),
        );
    }
    for l in lands.read().filter(|l| l.speed > 5.0) {
        fx.throw(
            Pop::Dust,
            Throw::at(l.at + Vec3::Y * 0.06)
                .tinted(soil)
                .scaled((l.speed * 0.1).min(1.5)),
        );
        wind.blast(l.at, (l.speed * 0.04).min(0.7));
    }
}

/// It flattens the grass only while it is on the ground.
fn tread(mut commands: Commands, player: Single<(Entity, &Body, Has<Treads>), With<You>>) {
    let (e, body, treads) = *player;
    if body.grounded && !treads {
        commands.entity(e).insert(Treads::default());
    } else if !body.grounded && treads {
        commands.entity(e).remove::<Treads>();
    }
}

/// It can't. Back to the start.
fn swim(
    mut player: Single<(&mut Transform, &mut Body), With<You>>,
    mut fx: ResMut<PopFx>,
    mut splashed: MessageWriter<Splashed>,
) {
    let (place, body) = &mut *player;
    if place.translation.y < -0.7 {
        let at = place.translation.with_y(0.1);
        fx.throw(Pop::Splash, Throw::at(at).scaled(2.0));
        splashed.write(Splashed(at));
        place.translation = START;
        body.velocity = Vec3::ZERO;
    }
}
