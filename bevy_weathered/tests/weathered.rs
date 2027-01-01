use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy_weathered::{Weathered, WeatheredMaterial, WeatheredPlugin, WeatheredScene};

type Plain = MeshMaterial3d<StandardMaterial>;
type Worn = MeshMaterial3d<WeatheredMaterial>;

/// An app with assets and no window or GPU.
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
        WeatheredPlugin,
    ));
    app.finish();
    app.cleanup();
    app
}

fn box_and_paint(app: &mut App) -> (Mesh3d, Plain) {
    let mesh = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Cuboid::from_length(1.0));
    let paint = app
        .world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .add(Color::WHITE);
    (Mesh3d(mesh), MeshMaterial3d(paint))
}

fn worn(app: &App, e: Entity) -> Option<AssetId<WeatheredMaterial>> {
    app.world().get::<Worn>(e).map(|m| m.0.id())
}

#[test]
fn boxes_alike_share_a_material_and_get_their_own_back() {
    let mut app = app();
    let b = box_and_paint(&mut app);
    let at = Transform::from_xyz;
    let w = Weathered::concrete();
    let one = app.world_mut().spawn((b.clone(), w)).id();
    let two = app
        .world_mut()
        .spawn((b.clone(), w, at(3.0, 0.0, 0.0)))
        .id();
    let other = app.world_mut().spawn((b.clone(), Weathered::metal())).id();
    app.update();
    assert!(worn(&app, one).is_some());
    assert_eq!(worn(&app, one), worn(&app, two));
    assert_ne!(worn(&app, one), worn(&app, other));
    assert!(app.world().get::<Plain>(one).is_none());

    // Changed while it runs.
    *app.world_mut().get_mut::<Weathered>(two).unwrap() = Weathered::metal();
    app.update();
    assert_eq!(worn(&app, two), worn(&app, other));

    // Taken off.
    app.world_mut().entity_mut(one).remove::<Weathered>();
    app.update();
    assert_eq!(worn(&app, one), None);
    assert_eq!(app.world().get::<Plain>(one).unwrap().0, b.1 .0);
}

#[test]
fn a_scene_hands_it_down_whichever_comes_first() {
    let mut app = app();
    let b = box_and_paint(&mut app);
    let scene = app
        .world_mut()
        .spawn((Transform::default(), WeatheredScene(Weathered::paint())))
        .id();
    app.update();
    let late = app.world_mut().spawn((b.clone(), ChildOf(scene))).id();
    let own = app
        .world_mut()
        .spawn((b.clone(), Weathered::rock(), ChildOf(scene)))
        .id();

    let plain = app.world_mut().spawn(Transform::default()).id();
    let early = app.world_mut().spawn((b.clone(), ChildOf(plain))).id();
    let stray = app.world_mut().spawn(b).id();
    app.update();
    app.world_mut()
        .entity_mut(plain)
        .insert(WeatheredScene(Weathered::paint()));
    app.update();
    app.update();
    assert!(worn(&app, late).is_some());
    assert_eq!(worn(&app, late), worn(&app, early));
    assert_ne!(worn(&app, late), worn(&app, own));
    assert_eq!(worn(&app, stray), None);
}

#[test]
fn it_follows_the_plain_material_and_takes_a_new_one() {
    let mut app = app();
    let b = box_and_paint(&mut app);
    let e = app.world_mut().spawn((b.clone(), Weathered::paint())).id();
    app.update();
    app.world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .get_mut(&b.1 .0)
        .unwrap()
        .base_color = Color::BLACK;
    app.update();
    app.update();
    let color = |app: &App| {
        let id = worn(app, e).unwrap();
        let all = app.world().resource::<Assets<WeatheredMaterial>>();
        all.get(id).unwrap().base.base_color
    };
    assert_eq!(color(&app), Color::BLACK);

    let red = app
        .world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .add(Color::srgb(1.0, 0.0, 0.0));
    app.world_mut().entity_mut(e).insert(MeshMaterial3d(red));
    app.update();
    assert_eq!(color(&app), Color::srgb(1.0, 0.0, 0.0));
    assert!(app.world().get::<Plain>(e).is_none());
}

#[test]
fn a_scene_can_be_changed_taken_off_and_have_one_taken_out() {
    let mut app = app();
    let b = box_and_paint(&mut app);
    let scene = app
        .world_mut()
        .spawn((Transform::default(), WeatheredScene(Weathered::paint())))
        .id();
    let wall = app.world_mut().spawn((b.clone(), ChildOf(scene))).id();
    let window = app.world_mut().spawn((b.clone(), ChildOf(scene))).id();
    app.update();
    let first = worn(&app, wall).unwrap();

    app.world_mut().entity_mut(window).remove::<Weathered>();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(worn(&app, window), None);
    assert!(app.world().get::<Plain>(window).is_some());

    app.world_mut().get_mut::<WeatheredScene>(scene).unwrap().0 = Weathered::rock();
    app.update();
    assert_ne!(worn(&app, wall).unwrap(), first);
    assert_eq!(worn(&app, window), None);

    app.world_mut().entity_mut(scene).remove::<WeatheredScene>();
    app.update();
    app.update();
    assert_eq!(worn(&app, wall), None);
    assert!(app.world().get::<Plain>(wall).is_some());
}

#[test]
fn a_new_material_given_as_it_is_taken_off_is_kept() {
    let mut app = app();
    let b = box_and_paint(&mut app);
    let e = app.world_mut().spawn((b.clone(), Weathered::paint())).id();
    app.update();
    let new = box_and_paint(&mut app).1;
    app.world_mut()
        .entity_mut(e)
        .remove::<Weathered>()
        .insert(new.clone());
    app.update();
    assert_eq!(app.world().get::<Plain>(e).unwrap().0, new.0);
    assert_eq!(worn(&app, e), None);
}

#[test]
fn a_mesh_that_loads_later_is_measured_when_it_does() {
    let mut app = app();
    let b = box_and_paint(&mut app);
    let e = app.world_mut().spawn((b, Weathered::paint())).id();
    app.update();
    let small = worn(&app, e).unwrap();
    let late = app.world().resource::<Assets<Mesh>>().reserve_handle();
    app.world_mut().get_mut::<Mesh3d>(e).unwrap().0 = late.clone();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(worn(&app, e).unwrap(), small);
    app.world_mut()
        .resource_mut::<Assets<Mesh>>()
        .insert(late.id(), Cuboid::from_length(5.0).into())
        .unwrap();
    app.update();
    let big = worn(&app, e).unwrap();
    assert_ne!(big, small);

    // And one edited in place.
    *app.world_mut()
        .resource_mut::<Assets<Mesh>>()
        .get_mut(&late)
        .unwrap() = Cuboid::from_length(9.0).into();
    app.update();
    app.update();
    assert_ne!(worn(&app, e).unwrap(), big);
}

/// Spawned while the game runs, before anything has worked out where they
/// are.
#[test]
fn no_two_get_the_same_number() {
    use bevy::mesh::MeshTag;
    let mut app = app();
    let b = box_and_paint(&mut app);
    app.add_systems(
        Update,
        move |mut commands: Commands, mut done: Local<bool>| {
            if !std::mem::replace(&mut *done, true) {
                for x in 0..8 {
                    commands.spawn((
                        b.clone(),
                        Weathered::paint(),
                        Transform::from_xyz(x as f32, 0.0, 0.0),
                    ));
                }
            }
        },
    );
    app.update();
    let tags: std::collections::HashSet<u32> = app
        .world_mut()
        .query::<&MeshTag>()
        .iter(app.world())
        .map(|t| t.value)
        .collect();
    assert_eq!(tags.len(), 8);
}
