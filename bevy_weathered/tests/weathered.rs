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
