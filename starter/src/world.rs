//! The island, the sea and what stands on it. Nothing here is a file: shapes in
//! flat colours, and `Weathered` makes them stone, brick and wood.

use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use bevy_meadow::{Meadow, MeadowPlugin, NoGrass, Wind};
use bevy_player::Solid;
use bevy_weathered::{Edges, Weathered, WeatheredPlugin};

/// Where the player starts. The sea is at a height of 0.
pub const START: Vec3 = Vec3::new(0.0, 4.5, 14.0);

pub const SKY: Color = Color::srgb(0.60, 0.74, 0.88);

pub fn plugin(app: &mut App) {
    app.add_plugins((MeadowPlugin, WeatheredPlugin))
        .insert_resource(ClearColor(SKY))
        .add_systems(Startup, (light, land, ruins))
        .add_systems(Update, rides);
}

/// How high the land is. Everything stands on this: change it, and the island
/// changes.
pub fn height(x: f32, z: f32) -> f32 {
    let r = Vec2::new(x, z).length() + (x * 0.21).sin() * 1.6 + (z * 0.17).cos() * 1.6;
    let shore = ((36.0 - r) / 12.0).clamp(0.0, 1.0);
    let shore = shore * shore * (3.0 - 2.0 * shore);
    let rolls = (x * 0.16).sin() * (z * 0.13 + 1.0).cos() * 0.7;
    let hill = 5.0 * (-Vec2::new(x + 15.0, z + 9.0).length_squared() / 70.0).exp();
    -3.0 + shore * (5.6 + rolls + hill)
}

/// On the land at a place.
fn on(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, height(x, z), z)
}

fn light(mut commands: Commands, mut wind: ResMut<Wind>) {
    wind.strength = 0.35;
    commands.spawn((
        DirectionalLight {
            illuminance: 10_000.0,
            color: Color::srgb(1.0, 0.95, 0.85),
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 12.0,
            maximum_distance: 50.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-6.0, 9.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn land(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // A flat grid, lifted to the land's height and coloured by it.
    const SIDE: f32 = 90.0;
    let mut mesh = Mesh::from(Plane3d::default().mesh().size(SIDE, SIDE).subdivisions(118));
    let mut colors = Vec::new();
    if let Ok(bevy::mesh::VertexAttributeValues::Float32x3(places)) =
        mesh.try_attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in places {
            p[1] = height(p[0], p[2]);
            let grass = ((p[1] - 0.9) / 0.6).clamp(0.0, 1.0);
            let c = Vec3::new(0.50, 0.41, 0.26).lerp(Vec3::new(0.085, 0.118, 0.030), grass);
            colors.push([c.x, c.y, c.z, 1.0]);
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.compute_smooth_normals();
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 1.0,
            ..default()
        })),
        Solid,
        Meadow {
            distance: 38.0,
            ..default()
        }
        .flowers(0.10)
        // None on the sand.
        .only_where(|at, _| ((at.y - 1.1) / 0.8).clamp(0.0, 1.0)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(600.0, 600.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.10, 0.34, 0.46, 0.86),
            perceptual_roughness: 0.25,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
    ));
}

/// Goes from one place to another and back, and carries who stands on it.
#[derive(Component)]
struct Ride {
    from: Vec3,
    to: Vec3,
    secs: f32,
}

fn rides(time: Res<Time>, mut rides: Query<(&Ride, &mut Transform)>) {
    for (r, mut t) in &mut rides {
        let k = time.elapsed_secs() / r.secs * std::f32::consts::TAU;
        t.translation = r.from.lerp(r.to, 0.5 - 0.5 * k.cos());
    }
}

fn ruins(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |r, g, b| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.85,
            ..default()
        })
    };
    let stone = paint(0.62, 0.57, 0.48);
    let brick = paint(0.55, 0.29, 0.22);
    let wood = paint(0.50, 0.36, 0.23);

    // Anything solid, in one line each.
    let mut put =
        |shape: Mesh, paint: &Handle<StandardMaterial>, at: Transform, look: Weathered| {
            commands
                .spawn((
                    Mesh3d(meshes.add(shape)),
                    MeshMaterial3d(paint.clone()),
                    at,
                    look,
                    Solid,
                ))
                .id()
        };
    let block = |x, y, z| Mesh::from(Cuboid::new(x, y, z));

    // A tower in the middle, its foot in the ground, and stairs up it.
    let foot = height(0.0, -4.0) - 1.0;
    let tower = put(
        block(6.0, 6.0, 6.0),
        &brick,
        Transform::from_xyz(0.0, foot + 3.0, -4.0),
        Weathered::bricks(),
    );
    let top = foot + 6.0;
    for i in 0..14 {
        let h = (i + 1) as f32 * 6.0 / 14.0;
        put(
            block(0.5, h, 2.0),
            &stone,
            Transform::from_xyz(3.0 + 0.5 * (13 - i) as f32 + 0.25, foot + h * 0.5, -4.0),
            Weathered::stone(),
        );
    }
    for (x, z) in [(-2.6, -6.6), (2.6, -6.6), (-2.6, -1.4)] {
        put(
            block(0.8, 1.5, 0.8),
            &stone,
            Transform::from_xyz(x, top + 0.75, z),
            Weathered::stone(),
        );
    }
    // A raft from the tower to a pillar by the hill.
    let pillar = on(-15.0, -4.0);
    put(
        Cylinder::new(1.5, 12.0).into(),
        &stone,
        Transform::from_xyz(pillar.x, top - 6.0, pillar.z),
        Weathered::stone().edges(Edges::Cylinder),
    );
    let raft = put(
        block(2.4, 0.3, 2.4),
        &wood,
        Transform::from_xyz(-4.5, top - 0.15, -4.0),
        Weathered::planks().moving(),
    );
    // Posts that step out into the sea.
    for i in 0..5 {
        let h = 1.4 + 0.5 * i as f32;
        put(
            Cylinder::new(0.9, h + 5.0).into(),
            &stone,
            Transform::from_xyz(
                27.0 + 3.1 * i as f32,
                h - (h + 5.0) * 0.5,
                6.0 + (i % 2) as f32 * 1.6,
            ),
            Weathered::stone().edges(Edges::Cylinder),
        );
    }
    // A low arch. The player ducks under it by itself (`Player::ducks`).
    let arch = on(12.0, 13.0);
    for x in [-1.6, 1.6] {
        put(
            block(0.7, 3.0, 3.0),
            &stone,
            Transform::from_translation(arch + Vec3::new(x, 0.0, 0.0)),
            Weathered::stone(),
        );
    }
    put(
        block(4.4, 0.6, 3.0),
        &stone,
        Transform::from_translation(arch + Vec3::new(0.0, 1.8, 0.0)),
        Weathered::stone(),
    );
    // Crates to climb.
    for (x, z, up, turn) in [
        (-9.0, 11.0, 0.0, 0.2),
        (-10.3, 11.6, 0.0, 0.9),
        (-9.5, 11.2, 1.1, 0.5),
    ] {
        put(
            block(1.2, 1.2, 1.2),
            &wood,
            Transform::from_translation(on(x, z) + Vec3::Y * (0.5 + up))
                .with_rotation(Quat::from_rotation_y(turn)),
            Weathered::planks(),
        );
    }

    commands.entity(tower).insert(NoGrass::rect(6.0, 6.0));
    commands.entity(raft).insert(Ride {
        from: Vec3::new(-4.5, top - 0.15, -4.0),
        to: Vec3::new(pillar.x + 2.9, top - 0.15, -4.0),
        secs: 8.0,
    });
}
