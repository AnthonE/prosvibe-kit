use std::time::Duration;

use bevy::camera::NormalizedRenderTarget;
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_player::*;

/// An app with no window, 60 frames a second.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        TransformPlugin,
        bevy::mesh::MeshPlugin,
        PlayerPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_micros(
        16_667,
    )));
    app.finish();
    app.cleanup();
    app.update();
    app
}

fn mesh(app: &mut App, m: impl Into<Mesh>) -> Mesh3d {
    Mesh3d(app.world_mut().resource_mut::<Assets<Mesh>>().add(m.into()))
}

fn floor(app: &mut App) -> Entity {
    let m = mesh(app, Plane3d::default().mesh().size(60.0, 60.0));
    app.world_mut().spawn((m, Solid)).id()
}

fn bot() -> Player {
    Player {
        controlled: false,
        ..Player::shooter()
    }
}

fn frames(app: &mut App, n: usize) {
    for _ in 0..n {
        app.update();
    }
}

fn at(app: &App, e: Entity) -> Vec3 {
    app.world().get::<Transform>(e).unwrap().translation
}

#[test]
fn the_keys_walk_it_the_way_it_looks() {
    let mut app = app();
    floor(&mut app);
    let p = app.world_mut().spawn(Player::shooter()).id();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    frames(&mut app, 60);
    assert!(at(&app, p).z < -4.0);
    app.world_mut().get_mut::<Look>(p).unwrap().yaw = std::f32::consts::FRAC_PI_2;
    frames(&mut app, 90);
    assert!(at(&app, p).x < -4.0, "a quarter to the left is −X");
    // And not while a menu is up.
    app.world_mut().resource_mut::<Controls>().enabled = false;
    frames(&mut app, 60);
    let was = at(&app, p);
    frames(&mut app, 30);
    assert_eq!(at(&app, p), was);
}

#[test]
fn a_player_waits_for_ground_that_is_loading() {
    let mut app = app();
    let handle = app.world().resource::<Assets<Mesh>>().reserve_handle();
    app.world_mut().spawn((Mesh3d(handle.clone()), Solid));
    let p = app
        .world_mut()
        .spawn((bot(), Transform::from_xyz(0.0, 0.5, 0.0)))
        .id();
    frames(&mut app, 120);
    assert_eq!(at(&app, p).y, 0.5);
    let _ = app.world_mut().resource_mut::<Assets<Mesh>>().insert(
        handle.id(),
        Plane3d::default().mesh().size(10.0, 10.0).into(),
    );
    frames(&mut app, 120);
    assert!(at(&app, p).y.abs() < 0.002, "{}", at(&app, p));
    assert!(app.world().get::<Body>(p).unwrap().grounded);
}

#[test]
fn a_scene_is_solid_by_its_root_and_a_part_of_it_need_not_be() {
    let mut app = app();
    floor(&mut app);
    let cube = mesh(&mut app, Cuboid::from_length(1.0));
    let root = app
        .world_mut()
        .spawn((
            Solid,
            Transform::from_xyz(5.0, 0.0, 0.0),
            Visibility::default(),
        ))
        .id();
    let limb = app
        .world_mut()
        .spawn((Transform::from_xyz(0.0, 1.0, 0.0), ChildOf(root)))
        .id();
    app.world_mut().spawn((
        cube.clone(),
        Transform::from_xyz(0.0, 1.0, 0.0).with_scale(Vec3::splat(2.0)),
        ChildOf(limb),
    ));
    let soft = app
        .world_mut()
        .spawn((
            cube,
            Transform::from_xyz(-3.0, 1.0, 0.0),
            NotSolid,
            ChildOf(limb),
        ))
        .id();
    frames(&mut app, 2);
    let ray = |app: &App, x: f32| {
        app.world()
            .resource::<Solids>()
            .ray(Vec3::new(x, 10.0, 0.0), Dir3::NEG_Y, 20.0)
            .unwrap()
            .at
            .y
    };
    assert!((ray(&app, 5.0) - 3.0).abs() < 1e-4);
    assert!(ray(&app, 2.0).abs() < 1e-4);
    app.world_mut().entity_mut(soft).remove::<NotSolid>();
    frames(&mut app, 2);
    assert!((ray(&app, 2.0) - 2.5).abs() < 1e-4);
    // Its root moved, and then no longer solid, and then gone.
    app.world_mut()
        .get_mut::<Transform>(root)
        .unwrap()
        .translation
        .x = 9.0;
    frames(&mut app, 2);
    assert!(ray(&app, 5.0).abs() < 1e-4);
    assert!((ray(&app, 9.0) - 3.0).abs() < 1e-4);
    app.world_mut().entity_mut(root).remove::<Solid>();
    frames(&mut app, 2);
    assert!(ray(&app, 9.0).abs() < 1e-4);
    app.world_mut().entity_mut(root).insert(Solid);
    frames(&mut app, 2);
    assert!((ray(&app, 9.0) - 3.0).abs() < 1e-4);
    app.world_mut().despawn(root);
    frames(&mut app, 2);
    assert!(ray(&app, 9.0).abs() < 1e-4);
}

#[test]
fn what_hangs_on_a_solid_mesh_is_not_solid() {
    let mut app = app();
    let ground = floor(&mut app);
    let blade = mesh(&mut app, Cuboid::new(1.0, 1.0, 1.0));
    app.world_mut().spawn((
        blade.clone(),
        Transform::from_xyz(0.0, 0.5, 0.0),
        ChildOf(ground),
    ));
    // Unless it says so itself.
    app.world_mut().spawn((
        blade,
        Solid,
        Transform::from_xyz(5.0, 0.5, 0.0),
        ChildOf(ground),
    ));
    frames(&mut app, 2);
    let ray = |x: f32| {
        app.world()
            .resource::<Solids>()
            .ray(Vec3::new(x, 10.0, 0.0), Dir3::NEG_Y, 20.0)
            .unwrap()
    };
    assert!(ray(0.0).at.y.abs() < 1e-4 && ray(0.0).entity == ground);
    assert!((ray(5.0).at.y - 1.0).abs() < 1e-4);
}

fn touch(app: &mut App, phase: TouchPhase) {
    app.world_mut().write_message(TouchInput {
        phase,
        position: Vec2::new(900.0, 400.0),
        window: Entity::PLACEHOLDER,
        force: None,
        id: 7,
    });
}

/// Whether a tap on the right jumps.
fn tap_jumps(app: &mut App, p: Entity, on: Option<Entity>) -> bool {
    touch(app, TouchPhase::Started);
    app.update();
    if let Some(entity) = on {
        let at = Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        };
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: Pointer::new(PointerId::Touch(7), at),
            button: PointerButton::Primary,
            hit: HitData::new(entity, 0.0, None, None),
            count: 1,
        });
    }
    frames(app, 3);
    touch(app, TouchPhase::Ended);
    // As a menu's Play does: it closes as the finger lifts.
    app.world_mut().resource_mut::<Controls>().enabled = true;
    let mut jumped = false;
    for _ in 0..5 {
        app.update();
        jumped |= app.world().get::<Steer>(p).unwrap().jump;
    }
    frames(app, 120);
    jumped
}

#[test]
fn a_finger_on_a_button_or_a_menu_does_not_jump() {
    let mut app = app();
    floor(&mut app);
    let p = app.world_mut().spawn(Player::shooter()).id();
    let button = app.world_mut().spawn(TouchButton).id();
    let word = app.world_mut().spawn(ChildOf(button)).id();
    let other = app.world_mut().spawn_empty().id();
    frames(&mut app, 30);
    assert!(tap_jumps(&mut app, p, None));
    assert!(tap_jumps(&mut app, p, Some(other)));
    assert!(!tap_jumps(&mut app, p, Some(button)));
    assert!(!tap_jumps(&mut app, p, Some(word)));
    assert!(tap_jumps(&mut app, p, None), "and the next one does");
    app.world_mut().resource_mut::<Controls>().enabled = false;
    assert!(!tap_jumps(&mut app, p, None));
    assert!(tap_jumps(&mut app, p, None));
}

#[derive(Component)]
struct Lift(Vec3);

#[test]
fn what_it_stands_on_carries_it() {
    for way in [
        Vec3::X,
        Vec3::Y,
        Vec3::NEG_Y * 0.7,
        Vec3::new(1.0, 0.5, -1.0),
    ] {
        let mut app = app();
        let m = mesh(&mut app, Cuboid::new(3.0, 0.5, 3.0));
        let lift = app
            .world_mut()
            .spawn((m, Solid, Lift(way), Transform::from_xyz(0.0, 4.75, 0.0)))
            .id();
        let p = app
            .world_mut()
            .spawn((bot(), Transform::from_xyz(0.5, 5.0, 0.5)))
            .id();
        frames(&mut app, 20);
        app.add_systems(
            Update,
            |time: Res<Time>, mut q: Query<(&Lift, &mut Transform)>| {
                for (l, mut t) in &mut q {
                    t.translation += l.0 * 3.0 * time.delta_secs();
                    t.rotate_y(0.5 * time.delta_secs());
                }
            },
        );
        for _ in 0..90 {
            app.update();
            assert!(app.world().get::<Body>(p).unwrap().grounded, "{way}");
        }
        // Where it was on it, turned with it.
        let on = app
            .world()
            .get::<Transform>(lift)
            .unwrap()
            .to_matrix()
            .inverse()
            .transform_point3(at(&app, p));
        assert!(on.distance(Vec3::new(0.5, 0.25, 0.5)) < 0.03, "{way}: {on}");
        assert!((app.world().get::<Look>(p).unwrap().yaw - 0.75).abs() < 0.02);
    }
}

#[test]
fn it_goes_where_it_is_put() {
    let mut app = app();
    floor(&mut app);
    let p = app.world_mut().spawn(bot()).id();
    frames(&mut app, 30);
    app.world_mut().get_mut::<Transform>(p).unwrap().translation = Vec3::new(9.0, 3.0, 9.0);
    app.update();
    let now = at(&app, p);
    assert!(now.distance(Vec3::new(9.0, 3.0, 9.0)) < 0.1, "{now}");
    frames(&mut app, 120);
    assert!(at(&app, p).distance(Vec3::new(9.0, 0.0, 9.0)) < 0.01);
    // A jump pad.
    app.world_mut()
        .get_mut::<Body>(p)
        .unwrap()
        .push(Vec3::new(0.0, 12.0, 0.0));
    frames(&mut app, 30);
    assert!(at(&app, p).y > 3.0);
}

#[derive(Resource, Default)]
struct Heard(usize, usize, usize);

#[test]
fn steps_jumps_and_landings_are_told() {
    let mut app = app();
    let ground = floor(&mut app);
    app.init_resource::<Heard>().add_systems(
        Update,
        move |mut h: ResMut<Heard>,
              mut s: MessageReader<Footstep>,
              mut j: MessageReader<Jumped>,
              mut l: MessageReader<Landed>| {
            for s in s.read() {
                assert_eq!(s.on, Some(ground));
                h.0 += 1;
            }
            h.1 += j.read().count();
            h.2 += l.read().inspect(|l| assert!(l.speed > 7.0)).count();
        },
    );
    let p = app.world_mut().spawn(bot()).id();
    frames(&mut app, 30);
    *app.world_mut().get_mut::<Steer>(p).unwrap() = Steer {
        walk: Vec2::Y,
        ..default()
    };
    frames(&mut app, 60);
    *app.world_mut().get_mut::<Steer>(p).unwrap() = Steer {
        jump: true,
        ..default()
    };
    app.update();
    *app.world_mut().get_mut::<Steer>(p).unwrap() = Steer::default();
    frames(&mut app, 120);
    let h = app.world().resource::<Heard>();
    assert!(
        (2..6).contains(&h.0) && h.1 == 1 && h.2 == 1,
        "{} {} {}",
        h.0,
        h.1,
        h.2
    );
}

#[test]
fn the_camera_is_in_its_head_or_behind_it_and_not_in_a_wall() {
    let mut app = app();
    floor(&mut app);
    let p = app.world_mut().spawn(Player::shooter()).id();
    let figure = app.world_mut().spawn((Figure::default(), ChildOf(p))).id();
    let cam = app.world_mut().spawn(PlayerCamera::first_person()).id();
    frames(&mut app, 60);
    assert!(at(&app, cam).distance(Vec3::new(0.0, 1.6, 0.0)) < 0.02);
    assert_eq!(
        app.world().get::<Visibility>(figure),
        Some(&Visibility::Hidden)
    );

    *app.world_mut().get_mut::<PlayerCamera>(cam).unwrap() = PlayerCamera::third_person();
    frames(&mut app, 120);
    let c = at(&app, cam);
    assert!((c.z - 4.2).abs() < 0.05 && c.x > 0.3, "{c}");
    assert_ne!(
        app.world().get::<Visibility>(figure),
        Some(&Visibility::Hidden)
    );
    // A wall 2 m behind.
    let m = mesh(&mut app, Cuboid::new(20.0, 20.0, 1.0));
    app.world_mut()
        .spawn((m, Solid, Transform::from_xyz(0.0, 0.0, 2.5)));
    frames(&mut app, 3);
    let c = at(&app, cam);
    assert!(c.z < 1.85 && c.z > 1.5, "{c}");
    // Shaken, and still again.
    let still = at(&app, cam);
    app.world_mut().write_message(Shake::at(Vec3::ZERO, 1.0));
    let mut most: f32 = 0.0;
    for _ in 0..30 {
        app.update();
        let r = app.world().get::<Transform>(cam).unwrap().rotation;
        most = most.max(r.angle_between(Quat::IDENTITY));
    }
    assert!((0.004..0.05).contains(&most), "{most}");
    frames(&mut app, 120);
    assert!(at(&app, cam).distance(still) < 1e-3);
}

#[test]
fn a_figure_keeps_its_own_size_and_comes_back_to_it() {
    let mut app = app();
    floor(&mut app);
    let p = app.world_mut().spawn(bot()).id();
    let f = app
        .world_mut()
        .spawn((
            Figure::default(),
            Transform::from_scale(Vec3::splat(0.01)),
            ChildOf(p),
        ))
        .id();
    frames(&mut app, 30);
    *app.world_mut().get_mut::<Steer>(p).unwrap() = Steer {
        jump: true,
        walk: Vec2::X,
        ..default()
    };
    app.update();
    *app.world_mut().get_mut::<Steer>(p).unwrap() = Steer::default();
    let (mut lo, mut hi) = (f32::MAX, 0.0f32);
    for _ in 0..200 {
        app.update();
        let s = app.world().get::<Transform>(f).unwrap().scale;
        assert!(
            (s.x * s.y * s.z / 1e-6 - 1.0).abs() < 1e-2,
            "as big as ever"
        );
        lo = lo.min(s.y);
        hi = hi.max(s.y);
    }
    assert!(hi > 0.0107 && lo < 0.0092, "{lo} {hi}");
    let s = app.world().get::<Transform>(f).unwrap().scale;
    assert!((s.y - 0.01).abs() < 1e-5, "{s}");
}

#[test]
fn a_thing_in_the_hand_kicks_and_settles() {
    let mut app = app();
    floor(&mut app);
    app.world_mut().spawn(Player::shooter());
    let cam = app.world_mut().spawn(PlayerCamera::first_person()).id();
    let rest = Transform::from_xyz(0.2, -0.2, -0.5);
    let gun = app
        .world_mut()
        .spawn((Held::default(), rest, ChildOf(cam)))
        .id();
    frames(&mut app, 60);
    app.world_mut().get_mut::<Held>(gun).unwrap().kick(1.0);
    let mut back: f32 = -1.0;
    for _ in 0..30 {
        app.update();
        back = back.max(at(&app, gun).z);
    }
    assert!((back + 0.46).abs() < 0.006, "{back}");
    frames(&mut app, 120);
    assert!(at(&app, gun).distance(rest.translation) < 0.005);
}

#[test]
fn a_figure_ducks_as_far_as_it_is_told() {
    for (duck, tall) in [(1.0, 1.15 / 1.8), (0.0, 1.0)] {
        let mut app = app();
        floor(&mut app);
        let p = app.world_mut().spawn(bot()).id();
        let figure = Figure { duck, ..default() };
        let f = app.world_mut().spawn((figure, ChildOf(p))).id();
        app.world_mut().spawn(Held {
            sway: 0.5,
            ..default()
        });
        frames(&mut app, 10);
        app.world_mut().get_mut::<Steer>(p).unwrap().crouch = true;
        frames(&mut app, 60);
        let now = app.world().get::<Transform>(f).unwrap().scale.y;
        assert!((now - tall).abs() < 0.01, "{now} for {tall}");
    }
}
