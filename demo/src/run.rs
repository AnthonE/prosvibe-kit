//! `bevy_player` on a course that has one of everything: stairs, slopes, a
//! lift, a raft, a merry-go-round, a low tunnel, a jump pad. With the rest of
//! the kit's dust, sounds and walls.
//!
//! Knobs: `kind` (0 shooter, 1 survival, 2 platformer), `first=1` through its
//! eyes, `motion` is how much the camera moves by itself, `x`, `y`, `z` and
//! `yaw` put it somewhere, `go=1` runs it ahead by itself `hop=1` jumps and
//! `low=1` crouches.

use bevy::prelude::*;
use bevy_player::*;
use bevy_popfx::{Pop, PopFx, PopFxPlugin, Throw};
use bevy_weathered::{Edges, Weathered, WeatheredPlugin};
use bevy_worklet_audio::{Audio, Clip, Ear, Sound, WorkletAudioPlugin};

use crate::{say, Knobs};

pub fn plugin(app: &mut App) {
    app.add_plugins((
        PlayerPlugin,
        WeatheredPlugin,
        PopFxPlugin::default(),
        WorkletAudioPlugin::default(),
    ))
    .insert_resource(ClearColor(Color::srgb(0.60, 0.72, 0.84)))
    .init_resource::<Extra>()
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (
            choose, by_itself, rides, pads, feet, fall, shoot, heard, tell,
        ),
    );
}

/// More for [`tell`] to say.
#[derive(Resource, Default)]
pub struct Extra(pub String);

#[derive(Resource)]
struct Sounds {
    step: Vec<Handle<Clip>>,
    jump: Vec<Handle<Clip>>,
    twice: Vec<Handle<Clip>>,
    land: Vec<Handle<Clip>>,
    shot: Vec<Handle<Clip>>,
}

/// Goes from here to there and back, and round.
#[derive(Component)]
struct Ride {
    from: Vec3,
    to: Vec3,
    secs: f32,
    spin: f32,
}

/// Throws whoever steps on it.
#[derive(Component)]
struct Pad(Vec3);

/// A foot, its side, and a hand.
#[derive(Component)]
struct Foot(f32);
#[derive(Component)]
struct Hand(f32);
/// All of it but the feet.
#[derive(Component)]
struct Torso;
#[derive(Component)]
struct Blaster;

pub const START: Vec3 = Vec3::new(0.0, 0.0, 7.0);

fn setup(
    mut commands: Commands,
    knobs: Res<Knobs>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let some = |name: &str, n: usize| -> Vec<Handle<Clip>> {
        (1..=n)
            .map(|i| assets.load(format!("sounds/{name}_{i}.mp3")))
            .collect()
    };
    commands.insert_resource(Sounds {
        step: some("step", 5),
        jump: some("jump", 3),
        twice: some("jump_double", 2),
        land: some("land", 3),
        shot: some("laser", 3),
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            color: Color::srgb(1.0, 0.95, 0.86),
            shadow_maps_enabled: true,
            ..default()
        },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 12.0,
            maximum_distance: 45.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-5.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let mut paint = |r, g, b| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.85,
            ..default()
        })
    };
    let concrete = paint(0.6, 0.59, 0.56);
    let brick = paint(0.55, 0.29, 0.22);
    let stone = paint(0.62, 0.57, 0.48);
    let wood = paint(0.5, 0.36, 0.23);
    let blue = paint(0.13, 0.31, 0.45);
    let red = paint(0.55, 0.16, 0.11);
    let soil = paint(0.36, 0.33, 0.27);
    let orange = paint(0.95, 0.45, 0.12);
    let dark = paint(0.06, 0.07, 0.09);
    let cream = paint(0.93, 0.90, 0.84);
    let glow = materials.add(StandardMaterial {
        base_color: Color::srgb(0.1, 0.5, 0.6),
        emissive: LinearRgba::rgb(0.2, 2.4, 3.0),
        ..default()
    });

    let mut put = |mesh: Mesh, m: &Handle<StandardMaterial>, at: Transform, w: Weathered| {
        commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(m.clone()),
                at,
                w,
                Solid,
            ))
            .id()
    };
    let at = Transform::from_xyz;
    let block = |x, y, z| Mesh::from(Cuboid::new(x, y, z));
    put(
        Plane3d::default().mesh().size(90.0, 90.0).into(),
        &soil,
        at(0.0, 0.0, 0.0),
        Weathered {
            dust: 0.3,
            grime: 0.0,
            relief: 1.3,
            ..Weathered::rock()
        },
    );
    // Stairs on the left, up to a deck.
    for i in 0..10 {
        let h = 0.3 * (i + 1) as f32;
        put(
            block(3.0, h, 0.42),
            &stone,
            at(-7.0, h * 0.5, 1.0 - 0.42 * i as f32),
            Weathered::stone(),
        );
    }
    put(
        block(5.0, 3.0, 4.0),
        &brick,
        at(-7.0, 1.5, -5.0),
        Weathered::bricks(),
    );
    // A raft from it to the deck on the right, and a slope down from that.
    let raft = put(
        block(2.6, 0.3, 2.6),
        &wood,
        at(-3.0, 2.85, -5.0),
        Weathered::planks().moving(),
    );
    put(
        block(5.0, 3.0, 4.0),
        &concrete,
        at(7.0, 1.5, -5.0),
        Weathered::panels(),
    );
    let (long, deg) = (7.0f32, 24.0f32);
    let tip = deg.to_radians();
    put(
        block(3.0, 0.3, long),
        &concrete,
        at(
            7.0,
            3.0 - 0.5 * long * tip.sin() - 0.15 * tip.cos(),
            -3.0 + 0.5 * long * tip.cos() - 0.15 * tip.sin(),
        )
        .with_rotation(Quat::from_rotation_x(tip)),
        Weathered::concrete(),
    );
    // A face too steep to walk up.
    put(
        block(3.0, 0.4, 6.0),
        &stone,
        at(13.0, 1.9, -3.0).with_rotation(Quat::from_rotation_x(0.95)),
        Weathered::stone(),
    );
    // A tunnel to crouch through, under a wall.
    for x in [-1.55, 1.55] {
        put(
            block(0.5, 1.45, 4.0),
            &stone,
            at(x, 0.725, -5.0),
            Weathered::stone(),
        );
    }
    put(
        block(3.6, 0.5, 4.0),
        &concrete,
        at(0.0, 1.7, -5.0),
        Weathered::concrete(),
    );
    // Posts to hop along.
    for (i, h) in [0.8, 1.5, 2.2, 2.9].into_iter().enumerate() {
        put(
            Cylinder::new(0.7, h).into(),
            &stone,
            at(-12.0 - (i % 2) as f32 * 1.2, h * 0.5, 2.0 - 2.9 * i as f32),
            Weathered::stone().edges(Edges::Cylinder),
        );
    }
    // A tower with a lift, and a pad that throws you onto it.
    put(
        block(5.0, 6.0, 4.0),
        &brick,
        at(0.0, 3.0, -16.0),
        Weathered::bricks(),
    );
    let lift = put(
        block(2.4, 0.3, 2.4),
        &blue,
        at(4.0, 0.2, -16.0),
        Weathered::paint().moving(),
    );
    // And a merry-go-round.
    let round = put(
        Cylinder::new(2.6, 0.4).into(),
        &red,
        at(-6.0, 0.2, 9.0),
        Weathered::paint().edges(Edges::Cylinder).moving(),
    );
    for (x, z, s) in [(4.0, 3.0, 1.0), (5.3, 3.4, 1.0), (4.6, 3.1, 0.9)] {
        let y = if s < 1.0 { 1.45 } else { s * 0.5 };
        put(
            block(s, s, s),
            &wood,
            at(x, y, z).with_rotation(Quat::from_rotation_y(x)),
            Weathered::planks(),
        );
    }
    commands.entity(raft).insert(Ride {
        from: Vec3::new(-3.0, 2.85, -5.0),
        to: Vec3::new(3.0, 2.85, -5.0),
        secs: 7.0,
        spin: 0.0,
    });
    commands.entity(lift).insert(Ride {
        from: Vec3::new(4.0, 0.15, -16.0),
        to: Vec3::new(4.0, 5.85, -16.0),
        secs: 8.0,
        spin: 0.0,
    });
    commands.entity(round).insert(Ride {
        from: Vec3::new(-6.0, 0.2, 9.0),
        to: Vec3::new(-6.0, 0.2, 9.0),
        secs: 1.0,
        spin: 0.9,
    });
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.9, 0.12))),
        MeshMaterial3d(glow.clone()),
        at(0.0, 0.06, -10.0),
        Solid,
        Pad(Vec3::new(0.0, 13.0, -4.2)),
    ));

    // The player, and a robot for it to be.
    let player = commands
        .spawn((
            kind(&knobs),
            Transform::from_translation(Vec3::new(
                knobs.or("x", START.x),
                knobs.or("y", START.y),
                knobs.or("z", START.z),
            )),
            Look {
                yaw: knobs.get("yaw"),
                pitch: -0.08,
            },
        ))
        .id();
    let figure = commands
        .spawn((
            // It bends by itself, in `feet`.
            Figure {
                duck: 0.5,
                ..default()
            },
            ChildOf(player),
        ))
        .id();
    let torso = commands
        .spawn((
            Torso,
            Transform::default(),
            Visibility::default(),
            ChildOf(figure),
        ))
        .id();
    let mut part = |m: Mesh, c: &Handle<StandardMaterial>, t: Transform| {
        commands
            .spawn((
                Mesh3d(meshes.add(m)),
                MeshMaterial3d(c.clone()),
                t,
                ChildOf(torso),
            ))
            .id()
    };
    part(
        Capsule3d::new(0.31, 0.46).into(),
        &orange,
        at(0.0, 0.80, 0.0),
    );
    part(
        Capsule3d::new(0.28, 0.07).into(),
        &cream,
        at(0.0, 1.45, 0.0),
    );
    part(
        Capsule3d::new(0.11, 0.24).into(),
        &dark,
        at(0.0, 1.48, -0.20).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
    );
    for x in [-0.085, 0.085] {
        part(
            Sphere::new(0.038).into(),
            &glow,
            at(x, 1.49, -0.295).with_scale(Vec3::new(1.0, 1.5, 0.5)),
        );
    }
    part(
        Cuboid::new(0.36, 0.42, 0.18).into(),
        &dark,
        at(0.0, 0.98, 0.33),
    );
    let feet: Vec<(Entity, f32)> = [-1.0, 1.0]
        .map(|s| {
            (
                part(
                    Capsule3d::new(0.105, 0.14).into(),
                    &dark,
                    at(s * 0.16, 0.1, 0.0),
                ),
                s,
            )
        })
        .into();
    let hands: Vec<(Entity, f32)> = [-1.0, 1.0]
        .map(|s| {
            (
                part(Sphere::new(0.105).into(), &cream, at(s * 0.44, 0.85, 0.0)),
                s,
            )
        })
        .into();
    for (e, s) in feet {
        commands.entity(e).insert((Foot(s), ChildOf(figure)));
    }
    for (e, s) in hands {
        commands.entity(e).insert(Hand(s));
    }

    let camera = commands
        .spawn((
            Camera3d::default(),
            view(&knobs),
            Ear,
            AmbientLight {
                color: Color::srgb(0.75, 0.84, 1.0),
                brightness: 420.0,
                ..default()
            },
            DistanceFog {
                color: Color::srgb(0.60, 0.72, 0.84),
                falloff: FogFalloff::Linear {
                    start: 30.0,
                    end: 70.0,
                },
                ..default()
            },
        ))
        .id();
    let gun = commands
        .spawn((
            Blaster,
            Held::default(),
            at(0.21, -0.19, -0.52).with_scale(Vec3::splat(0.85)),
            Visibility::Hidden,
            ChildOf(camera),
        ))
        .id();
    for (m, c, t) in [
        (block(0.055, 0.085, 0.34), &cream, at(0.0, 0.0, 0.0)),
        (block(0.045, 0.045, 0.16), &dark, at(0.0, 0.008, -0.23)),
        (
            block(0.045, 0.14, 0.06),
            &dark,
            at(0.0, -0.10, 0.09).with_rotation(Quat::from_rotation_x(-0.3)),
        ),
        (block(0.06, 0.02, 0.2), &orange, at(0.0, 0.03, -0.03)),
        (block(0.02, 0.02, 0.05), &glow, at(0.0, 0.055, 0.1)),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(m)),
            MeshMaterial3d(c.clone()),
            t,
            bevy::light::NotShadowCaster,
            ChildOf(gun),
        ));
    }
}

fn kind(knobs: &Knobs) -> Player {
    match knobs.get("kind") as u8 {
        1 => Player::survival(),
        2 => Player::platformer(),
        _ => Player::shooter(),
    }
}

fn view(knobs: &Knobs) -> PlayerCamera {
    PlayerCamera {
        motion: knobs.or("motion", 1.0),
        ..if knobs.on("first") {
            PlayerCamera::first_person()
        } else {
            PlayerCamera::third_person()
        }
    }
}

fn choose(
    knobs: Res<Knobs>,
    windows: Query<&Window>,
    mut player: Query<&mut Player>,
    mut camera: Query<(&mut PlayerCamera, &mut Projection)>,
    mut gun: Query<&mut Visibility, With<Blaster>>,
) {
    for mut p in &mut player {
        p.set_if_neq(kind(&knobs));
    }
    let tall = windows.single().is_ok_and(|w| w.width() < w.height());
    for (mut c, mut lens) in &mut camera {
        c.set_if_neq(view(&knobs));
        let want = match (knobs.on("first"), tall) {
            (true, false) => 1.15,
            (_, true) => 1.45,
            _ => 0.95,
        };
        if let Projection::Perspective(l) = &*lens {
            if l.fov != want {
                if let Projection::Perspective(l) = &mut *lens {
                    l.fov = want;
                    l.near = 0.05;
                }
            }
        }
    }
    for mut v in &mut gun {
        v.set_if_neq(if knobs.on("first") {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// For a picture, or a test.
fn by_itself(time: Res<Time>, knobs: Res<Knobs>, mut players: Query<&mut Steer>) {
    if !knobs.on("go") && !knobs.on("hop") && !knobs.on("low") {
        return;
    }
    for mut s in &mut players {
        s.walk.y = knobs.get("go").max(s.walk.y);
        s.crouch |= knobs.on("low");
        s.jump |= knobs.on("hop") && time.elapsed_secs() % 1.6 < 0.3;
    }
}

fn rides(time: Res<Time>, mut q: Query<(&Ride, &mut Transform)>) {
    for (r, mut t) in &mut q {
        let k = time.elapsed_secs() / r.secs * std::f32::consts::TAU;
        t.translation = r.from.lerp(r.to, 0.5 - 0.5 * k.cos());
        if r.spin != 0.0 {
            t.rotate_y(r.spin * time.delta_secs());
        }
    }
}

fn pads(
    pads: Query<(&Pad, &Transform)>,
    mut players: Query<&mut Body>,
    mut shakes: MessageWriter<Shake>,
    mut fx: ResMut<PopFx>,
) {
    for mut b in &mut players {
        for (pad, t) in &pads {
            let d = b.feet - t.translation;
            if b.grounded && d.xz().length() < 0.9 && d.y.abs() < 0.3 {
                b.velocity = Vec3::ZERO;
                b.push(pad.0);
                shakes.write(Shake::all(0.25));
                fx.throw(
                    Pop::Magic,
                    Throw::at(t.translation + Vec3::Y * 0.4).tinted(Color::srgb(0.2, 0.9, 1.0)),
                );
            }
        }
    }
}

/// Off the edge of the world: back to the start.
fn fall(mut players: Query<&mut Transform, With<Player>>) {
    for mut t in &mut players {
        if t.translation.y < -12.0 {
            t.translation = START;
        }
    }
}

/// The robot's feet and hands go with its steps.
fn feet(
    time: Res<Time>,
    players: Query<(&Body, &Player)>,
    mut feet: Query<(&Foot, &mut Transform), Without<Hand>>,
    mut hands: Query<(&Hand, &mut Transform), Without<Foot>>,
    mut torso: Query<&mut Transform, (With<Torso>, Without<Foot>, Without<Hand>)>,
    mut going: Local<f32>,
    mut air: Local<f32>,
) {
    let Ok((b, _)) = players.single() else { return };
    let k = 1.0 - (-12.0 * time.delta_secs()).exp();
    let to = if b.grounded {
        (b.speed() / 4.0).min(1.0)
    } else {
        0.0
    };
    *going += (to - *going) * k;
    *air += (f32::from(!b.grounded) - *air) * k;
    for mut t in &mut torso {
        t.translation = Vec3::new(0.0, -0.26, 0.06) * b.duck;
        t.rotation = Quat::from_rotation_x(-0.22 * b.duck);
    }
    for (f, mut t) in &mut feet {
        // It lands ahead, goes back along the ground, and swings through.
        let phase = (b.stride + if f.0 < 0.0 { 0.0 } else { 1.0 }) * std::f32::consts::PI;
        let swing = phase.cos();
        let up = (-phase.sin()).max(0.0);
        t.translation = Vec3::new(
            f.0 * (0.16 + 0.12 * b.duck),
            0.1 + up * 0.24 * *going + *air * 0.16,
            -swing * 0.34 * *going + *air * f.0 * 0.14,
        );
        t.rotation =
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 - up * 0.9 * *going - *air * 0.5);
    }
    for (h, mut t) in &mut hands {
        let phase = (b.stride + if h.0 < 0.0 { 1.0 } else { 0.0 }) * std::f32::consts::PI;
        t.translation = Vec3::new(
            h.0 * (0.44 + *air * 0.12),
            0.85 + *air * 0.38 + phase.sin().abs() * 0.06 * *going,
            -phase.cos() * 0.30 * *going - 0.04,
        );
    }
}

fn shoot(
    mouse: Res<ButtonInput<MouseButton>>,
    knobs: Res<Knobs>,
    cursor: Query<&bevy::window::CursorOptions>,
    camera: Query<&GlobalTransform, With<PlayerCamera>>,
    solids: Res<Solids>,
    mut gun: Query<(&mut Held, &GlobalTransform)>,
    mut fx: ResMut<PopFx>,
    mut audio: ResMut<Audio>,
    sounds: Res<Sounds>,
    mut had: Local<bool>,
    mut n: Local<usize>,
) {
    // Not with the click that takes the mouse.
    let locked = cursor
        .iter()
        .any(|c| c.grab_mode != bevy::window::CursorGrabMode::None);
    let was = std::mem::replace(&mut *had, locked);
    let asked = was && locked && mouse.just_pressed(MouseButton::Left);
    if !knobs.on("first") || !(asked || knobs.on("fire") && *n == 0) {
        return;
    }
    *n += 1;
    let (Ok(eye), Ok((mut held, at))) = (camera.single(), gun.single_mut()) else {
        return;
    };
    held.kick(1.0);
    fx.throw(
        Pop::Muzzle,
        Throw::at(at.transform_point(Vec3::new(0.0, 0.01, -0.34)))
            .toward(*eye.forward())
            .tinted(Color::srgb(0.3, 0.9, 1.0))
            .scaled(0.5),
    );
    audio.play(
        &sounds.shot[*n % sounds.shot.len()],
        Sound::default().volume(0.45),
    );
    if let Some(hit) = solids.ray(eye.translation(), eye.forward(), 80.0) {
        fx.throw(Pop::Sparks, Throw::at(hit.at).toward(hit.normal));
    }
}

/// Its steps, jumps and landings: dust and a sound each.
fn heard(
    mut steps: MessageReader<Footstep>,
    mut jumps: MessageReader<Jumped>,
    mut lands: MessageReader<Landed>,
    mut fx: ResMut<PopFx>,
    mut audio: ResMut<Audio>,
    sounds: Res<Sounds>,
    mut n: Local<usize>,
) {
    let dust = Color::srgb(0.60, 0.54, 0.44);
    let mut one = |of: &Vec<Handle<Clip>>, at: Vec3, volume: f32| {
        *n += 1;
        // Another each time, and never quite the same.
        let pitch = 0.94 + (*n * 7 % 13) as f32 * 0.01;
        audio.play(
            &of[*n * 3 % of.len()],
            Sound::at(at).volume(volume).pitch(pitch),
        );
    };
    for s in steps.read() {
        one(&sounds.step, s.at, 0.10 + 0.03 * s.speed.min(8.0));
        if s.speed > 4.0 {
            fx.throw(
                Pop::Dust,
                Throw::at(s.at + Vec3::Y * 0.05).tinted(dust).scaled(0.35),
            );
        }
    }
    for j in jumps.read() {
        one(
            if j.in_air {
                &sounds.twice
            } else {
                &sounds.jump
            },
            j.at,
            0.35,
        );
        if j.in_air {
            fx.throw(Pop::Dust, Throw::at(j.at).scaled(0.6));
        }
    }
    for l in lands.read() {
        one(&sounds.land, l.at, (l.speed * 0.06).min(0.8));
        if l.speed > 4.0 {
            fx.throw(
                Pop::Dust,
                Throw::at(l.at + Vec3::Y * 0.06)
                    .tinted(dust)
                    .scaled((l.speed * 0.11).min(1.6)),
            );
        }
    }
}

/// For the page: the thumb's stick to draw, and how it goes.
fn tell(
    players: Query<&Body>,
    stick: Res<TouchStick>,
    cursor: Query<&bevy::window::CursorOptions>,
    camera: Query<&Transform, With<PlayerCamera>>,
    extra: Res<Extra>,
    mut steps: MessageReader<Footstep>,
    mut n: Local<usize>,
) {
    *n += steps.read().count();
    let (Ok(b), Ok(c)) = (players.single(), camera.single()) else {
        return;
    };
    let locked = cursor
        .iter()
        .any(|c| c.grab_mode != bevy::window::CursorGrabMode::None);
    let thumb = stick.from.map_or("null".into(), |f| {
        format!(
            "[{:.0},{:.0},{:.0},{:.0}]",
            f.x, f.y, stick.to.x, stick.to.y
        )
    });
    let f = b.feet;
    say(format!(
        "{{\"at\":[{:.3},{:.3},{:.3}],\"speed\":{:.2},\"grounded\":{},\"crouched\":{},\"steps\":{},\"locked\":{locked},\"stick\":{thumb},\"eye\":[{:.2},{:.2},{:.2}]{}}}",
        f.x, f.y, f.z, b.speed(), b.grounded, b.crouched, *n,
        c.translation.x, c.translation.y, c.translation.z,
        extra.0
    ));
}
