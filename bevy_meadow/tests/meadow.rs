use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy_meadow::{Meadow, MeadowMaterial, MeadowPlugin, NoGrass, Treads, Wind};

/// An app with assets and no window or GPU, a camera at the middle.
fn app() -> (App, Entity) {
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
        MeadowPlugin,
    ));
    app.finish();
    app.cleanup();
    let eye = app
        .world_mut()
        .spawn((Camera3d::default(), Transform::from_xyz(0.0, 2.0, 0.0)))
        .id();
    (app, eye)
}

fn ground(app: &mut App, size: f32, m: Meadow) -> Entity {
    let mesh = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Plane3d::default().mesh().size(size, size));
    app.world_mut().spawn((Mesh3d(mesh), m)).id()
}

/// Each block's place: its mesh's first vertex, in the world.
fn blocks(app: &mut App) -> Vec<(Entity, Vec3)> {
    let mut out = Vec::new();
    let all: Vec<_> = app
        .world_mut()
        .query_filtered::<(Entity, &Mesh3d, &GlobalTransform), With<MeshMaterial3d<MeadowMaterial>>>()
        .iter(app.world())
        .map(|(e, m, g)| (e, m.0.clone(), *g))
        .collect();
    let meshes = app.world().resource::<Assets<Mesh>>();
    for (e, m, g) in all {
        use bevy::mesh::VertexAttributeValues::Float32x3;
        if let Some(Ok(Float32x3(p))) = meshes
            .get(&m)
            .map(|m| m.try_attribute(Mesh::ATTRIBUTE_POSITION))
        {
            out.push((e, g.transform_point(Vec3::from(p[0]))));
        }
    }
    out
}

#[test]
fn it_grows_round_the_camera_and_follows_it() {
    let (mut app, eye) = app();
    ground(&mut app, 2000.0, Meadow::default());
    app.update();
    let near = |app: &mut App, x: f32| {
        let b = blocks(app);
        assert!((30..=110).contains(&b.len()), "{}", b.len());
        for (_, p) in b {
            assert!(Vec2::new(p.x - x, p.z).length() < 48.0 + 40.0, "{p}");
        }
    };
    near(&mut app, 0.0);
    app.world_mut()
        .get_mut::<Transform>(eye)
        .unwrap()
        .translation
        .x = 700.0;
    for _ in 0..40 {
        app.update();
    }
    near(&mut app, 700.0);
}

#[test]
fn it_goes_with_the_ground_and_with_the_component() {
    let (mut app, _) = app();
    let g = ground(&mut app, 60.0, Meadow::default());
    app.update();
    assert!(!blocks(&mut app).is_empty());
    // Carried off, the same grass is where the ground is now.
    app.world_mut()
        .get_mut::<Transform>(g)
        .unwrap()
        .translation
        .y = 9.0;
    app.update();
    assert!(blocks(&mut app)
        .iter()
        .all(|(_, p)| (p.y - 9.0).abs() < 1.0));

    let before: Vec<_> = blocks(&mut app).iter().map(|b| b.0).collect();
    app.world_mut().get_mut::<Meadow>(g).unwrap().height = 1.0;
    app.update();
    let after: Vec<_> = blocks(&mut app).iter().map(|b| b.0).collect();
    assert!(!after.is_empty() && after.iter().all(|e| !before.contains(e)));

    app.world_mut().entity_mut(g).remove::<Meadow>();
    app.update();
    app.update();
    assert!(blocks(&mut app).is_empty());

    app.world_mut().entity_mut(g).insert(Meadow::lawn());
    app.update();
    assert!(!blocks(&mut app).is_empty());
    app.world_mut().despawn(g);
    app.update();
    assert!(blocks(&mut app).is_empty());
}

#[test]
fn a_clearing_comes_and_goes() {
    let (mut app, _) = app();
    ground(&mut app, 30.0, Meadow::default());
    app.update();
    assert!(!blocks(&mut app).is_empty());
    let hut = app
        .world_mut()
        .spawn((Transform::default(), NoGrass::circle(40.0)))
        .id();
    app.update();
    app.update();
    assert!(blocks(&mut app).is_empty());
    app.world_mut().despawn(hut);
    for _ in 0..4 {
        app.update();
    }
    assert!(!blocks(&mut app).is_empty());
}

#[test]
fn a_ground_still_loading_is_sown_when_it_lands() {
    let (mut app, _) = app();
    let late = app.world().resource::<Assets<Mesh>>().reserve_handle();
    app.world_mut()
        .spawn((Mesh3d(late.clone()), Meadow::default()));
    for _ in 0..3 {
        app.update();
    }
    assert!(blocks(&mut app).is_empty());
    app.world_mut()
        .resource_mut::<Assets<Mesh>>()
        .insert(late.id(), Plane3d::default().mesh().size(50.0, 50.0).into())
        .unwrap();
    app.update();
    assert!(!blocks(&mut app).is_empty());
}

#[test]
fn nothing_odd_is_fatal() {
    let (mut app, eye) = app();
    for m in [
        Meadow::default().density(0.0),
        Meadow::default().density(f32::NAN),
        Meadow::default().height(0.0),
        Meadow::default().height(f32::NAN),
        Meadow {
            distance: 0.0,
            ..default()
        },
    ] {
        ground(&mut app, 20.0, m);
    }
    ground(&mut app, 0.0, Meadow::default());
    app.world_mut().spawn((
        Transform::from_translation(Vec3::NAN),
        Treads { radius: 1.0 },
        NoGrass::circle(f32::NAN),
    ));
    let mut wind = app.world_mut().resource_mut::<Wind>();
    wind.direction = Vec2::ZERO;
    wind.recovery = 0.0;
    wind.blast(Vec3::NAN, 1.0);
    for _ in 0..3 {
        app.update();
    }
    app.world_mut().despawn(eye);
    app.update();
}

#[test]
fn the_wind_can_be_written_out() {
    let w = Wind {
        strength: 0.9,
        ..default()
    };
    assert_eq!(w.strength, 0.9);
}
