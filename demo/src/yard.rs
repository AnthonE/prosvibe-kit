//! A yard of plain boxes wearing `bevy_weathered`. Drag to look round.
//!
//! Knobs: `plain=1` takes the weather off, `amount` is how worn (1 as made),
//! `snow=1` is winter, `view=1` and `view=2` stand closer, `deferred=1` draws
//! it that way.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy_weathered::{Edges, Weathered, WeatheredPlugin};

use crate::Knobs;

/// What a thing wears when the weather is on.
#[derive(Component)]
pub struct Wears(pub Weathered);

/// The crate that slides to and fro.
#[derive(Component)]
struct Slides;

/// The camera, going round what it looks at.
#[derive(Component)]
pub struct Orbit {
    look: Vec3,
    far: f32,
    turn: f32,
    tilt: f32,
}

impl Orbit {
    pub fn from(eye: Vec3, look: Vec3) -> Self {
        let d = eye - look;
        Self {
            look,
            far: d.length(),
            turn: d.x.atan2(d.z),
            tilt: (d.y / d.length()).asin(),
        }
    }

    pub fn place(&self) -> Transform {
        let way = Quat::from_rotation_y(self.turn) * Quat::from_rotation_x(-self.tilt) * Vec3::Z;
        Transform::from_translation(self.look + way * self.far).looking_at(self.look, Vec3::Y)
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(WeatheredPlugin)
        .insert_resource(ClearColor(Color::srgb(0.62, 0.71, 0.8)))
        .insert_resource(bevy::pbr::DefaultOpaqueRendererMethod::forward())
        .add_systems(Startup, setup)
        .add_systems(Update, (dress, slide, look));
}

pub fn setup(
    mut commands: Commands,
    knobs: Res<Knobs>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (eye, look) = match knobs.get("view") as u8 {
        1 => (Vec3::new(-3.2, 1.6, 3.4), Vec3::new(-5.0, 1.2, -1.5)),
        2 => (Vec3::new(3.4, 1.6, 4.4), Vec3::new(4.4, 0.9, 0.0)),
        _ => (Vec3::new(0.0, 2.3, 10.5), Vec3::new(0.0, 1.5, -1.0)),
    };
    let mut eye_is = commands.spawn((
        Camera3d::default(),
        Orbit::from(eye, look).place(),
        Orbit::from(eye, look),
        AmbientLight {
            color: Color::srgb(0.75, 0.84, 1.0),
            brightness: 420.0,
            ..default()
        },
    ));
    if knobs.on("deferred") {
        eye_is.insert((
            bevy::core_pipeline::prepass::DepthPrepass,
            bevy::core_pipeline::prepass::DeferredPrepass,
            Msaa::Off,
        ));
        commands.insert_resource(bevy::pbr::DefaultOpaqueRendererMethod::deferred());
    }
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            color: Color::srgb(1.0, 0.95, 0.86),
            shadow_maps_enabled: true,
            ..default()
        },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 24.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-5.0, 6.5, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let mut paint = |r, g, b, metallic, rough| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            metallic,
            perceptual_roughness: rough,
            ..default()
        })
    };
    let concrete = paint(0.6, 0.59, 0.56, 0.0, 0.85);
    let brick = paint(0.55, 0.29, 0.22, 0.0, 0.9);
    let stone = paint(0.62, 0.57, 0.48, 0.0, 0.9);
    let wood = paint(0.5, 0.36, 0.23, 0.0, 0.8);
    let steel = paint(0.5, 0.52, 0.54, 0.6, 0.5);
    let blue = paint(0.13, 0.31, 0.45, 0.0, 0.55);
    let red = paint(0.55, 0.16, 0.11, 0.0, 0.55);
    let rock = paint(0.47, 0.43, 0.38, 0.0, 0.95);
    let soil = paint(0.36, 0.33, 0.27, 0.0, 1.0);

    let mut put = |mesh: Mesh, m: &Handle<StandardMaterial>, at: Transform, w: Weathered| {
        commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(m.clone()),
                at,
                Wears(w),
            ))
            .id()
    };
    let at = Transform::from_xyz;
    let block = |x, y, z| Mesh::from(Cuboid::new(x, y, z));

    // The ground wears it too: a mottle and grit.
    put(
        Plane3d::default().mesh().size(60.0, 60.0).into(),
        &soil,
        at(0.0, 0.0, 0.0),
        Weathered {
            dust: 0.3,
            grime: 0.0,
            relief: 1.3,
            ..Weathered::rock()
        },
    );
    // A wall of bricks between two stone piers, a concrete wall behind.
    put(
        block(4.6, 2.6, 0.35),
        &brick,
        at(-4.6, 1.3, -2.0),
        Weathered::bricks(),
    );
    put(
        block(0.8, 3.2, 0.8),
        &stone,
        at(-7.2, 1.6, -2.0),
        Weathered::stone(),
    );
    put(
        block(0.8, 3.2, 0.8),
        &stone,
        at(-2.0, 1.6, -2.0),
        Weathered::stone(),
    );
    put(
        block(9.0, 3.8, 0.5),
        &concrete,
        at(3.4, 1.9, -3.4),
        Weathered::panels(),
    );
    // Crates: one on two, and one that slides.
    put(
        block(1.1, 1.1, 1.1),
        &wood,
        at(-3.9, 0.55, 0.4).with_rotation(Quat::from_rotation_y(0.2)),
        Weathered::planks(),
    );
    put(
        block(1.1, 1.1, 1.1),
        &wood,
        at(-5.2, 0.55, 0.0).with_rotation(Quat::from_rotation_y(-0.3)),
        Weathered::planks(),
    );
    put(
        block(1.0, 1.0, 1.0),
        &red,
        at(-4.5, 1.6, 0.2).with_rotation(Quat::from_rotation_y(0.5)),
        Weathered::paint().ground(0.0),
    );
    let slider = put(
        block(0.9, 0.9, 0.9),
        &red,
        at(0.0, 0.45, 2.2),
        Weathered::paint().moving(),
    );
    // A container, a steel post, a tank, a stone drum and a rock.
    put(
        block(3.6, 1.7, 1.6),
        &blue,
        at(4.6, 0.85, -0.6).with_rotation(Quat::from_rotation_y(-0.25)),
        Weathered::container(),
    );
    put(
        block(1.0, 0.7, 1.0),
        &steel,
        at(1.5, 0.35, 0.4).with_rotation(Quat::from_rotation_y(0.4)),
        Weathered::metal(),
    );
    put(
        Cylinder::new(0.6, 1.5).into(),
        &steel,
        at(1.2, 0.75, -1.7),
        Weathered::metal().edges(Edges::Cylinder),
    );
    put(
        Cylinder::new(0.8, 1.0).into(),
        &stone,
        at(6.9, 0.5, 1.4),
        Weathered::stone().edges(Edges::Cylinder),
    );
    put(
        Sphere::new(1.0).mesh().ico(2).unwrap(),
        &rock,
        at(-1.2, 0.15, 0.3).with_scale(Vec3::new(1.0, 0.75, 0.8)),
        Weathered::rock(),
    );
    commands.entity(slider).insert(Slides);
}

/// Put the weather on, off, or otherwise when a knob moves.
pub fn dress(
    mut commands: Commands,
    knobs: Res<Knobs>,
    mut was: Local<Option<(bool, bool, f32)>>,
    q: Query<(Entity, &Wears)>,
) {
    let now = (knobs.on("plain"), knobs.on("snow"), knobs.or("amount", 1.0));
    if *was == Some(now) || q.is_empty() {
        return;
    }
    *was = Some(now);
    let (plain, snow, amount) = now;
    for (e, w) in &q {
        if plain {
            commands.entity(e).remove::<Weathered>();
            continue;
        }
        let w = w.0.amount(amount);
        commands.entity(e).insert(if snow { w.snowy() } else { w });
    }
}

/// Drag to look round, with a mouse or one finger.
pub fn look(
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    touches: Res<Touches>,
    mut cam: Single<(&mut Orbit, &mut Transform)>,
) {
    let mut drag = Vec2::ZERO;
    if buttons.pressed(MouseButton::Left) {
        drag += mouse.delta;
    }
    if let Some(t) = touches.iter().next() {
        drag += t.delta();
    }
    if drag == Vec2::ZERO {
        return;
    }
    let (orbit, at) = &mut *cam;
    orbit.turn = (orbit.turn - drag.x * 0.005).clamp(-1.3, 1.3);
    orbit.tilt = (orbit.tilt + drag.y * 0.005).clamp(0.03, 1.2);
    **at = orbit.place();
}

fn slide(time: Res<Time>, mut q: Query<&mut Transform, With<Slides>>) {
    for mut t in &mut q {
        t.translation.x = (time.elapsed_secs() * 0.4).sin() * 1.2;
    }
}
