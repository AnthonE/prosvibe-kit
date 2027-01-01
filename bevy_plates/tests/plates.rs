use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy_plates::{
    Cooldown, CooldownMaterial, Gauge, GaugeMaterial, Plate, PlateMaterial, PlateStates,
    PlatesPlugin, Rule, RuleMaterial,
};

/// An app with a UI and no window or GPU.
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
        PlatesPlugin,
    ));
    app.finish();
    app.cleanup();
    app.world_mut().spawn(Camera2d);
    app
}

fn worn(app: &App, e: Entity) -> Option<AssetId<PlateMaterial>> {
    app.world()
        .get::<MaterialNode<PlateMaterial>>(e)
        .map(|m| m.0.id())
}

#[test]
fn alike_plates_share_a_material() {
    let mut app = app();
    let all: Vec<_> = [Plate::panel(), Plate::panel(), Plate::button()]
        .map(|p| app.world_mut().spawn(p).id())
        .into();
    app.update();
    let of: Vec<_> = all.iter().map(|e| worn(&app, *e).unwrap()).collect();
    assert_eq!(of[0], of[1]);
    assert_ne!(of[0], of[2]);
}

#[test]
fn a_button_lights_sinks_and_greys() {
    let mut app = app();
    let b = app
        .world_mut()
        .spawn((bevy::ui_widgets::Button, Plate::button()))
        .id();
    app.update();
    let still = worn(&app, b);
    assert!(
        app.world().get::<Hovered>(b).is_some(),
        "a button is told when the pointer is over it"
    );
    // The pointer itself is Bevy's; what it says is put here by hand, in the
    // same frame, before its own systems look again.
    let show = |app: &mut App| {
        app.world_mut().run_schedule(PostUpdate);
        worn(app, b)
    };
    app.world_mut().entity_mut(b).insert(Hovered(true));
    let lit = show(&mut app);
    app.world_mut().entity_mut(b).insert(Pressed);
    let sunk = show(&mut app);
    app.world_mut().entity_mut(b).insert(InteractionDisabled);
    let off = show(&mut app);
    let mut seen = vec![still, lit, sunk, off];
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 4);
    app.world_mut()
        .entity_mut(b)
        .remove::<(Pressed, InteractionDisabled)>()
        .insert(Hovered(false));
    assert_eq!(show(&mut app), still);
    // By hand.
    app.world_mut().entity_mut(b).insert((
        Hovered(true),
        PlateStates {
            hovered: Some(Plate::call()),
            ..default()
        },
    ));
    let hand = show(&mut app);
    assert_ne!(hand, lit);
    app.world_mut().entity_mut(b).remove::<PlateStates>();
    assert_eq!(show(&mut app), lit, "and worked out again without it");
}

#[test]
#[allow(deprecated)]
fn the_old_buttons_work_too() {
    let mut app = app();
    let b = app
        .world_mut()
        .spawn((Interaction::None, Plate::button()))
        .id();
    app.world_mut().run_schedule(PostUpdate);
    let still = worn(&app, b);
    app.world_mut().entity_mut(b).insert(Interaction::Pressed);
    app.world_mut().run_schedule(PostUpdate);
    assert_ne!(worn(&app, b), still);
}

#[test]
fn an_animated_plate_leaves_nothing_behind() {
    let mut app = app();
    let e = app.world_mut().spawn(Plate::panel()).id();
    for i in 0..400 {
        app.world_mut().get_mut::<Plate>(e).unwrap().head = i as f32 * 0.001;
        app.update();
    }
    let n = app.world().resource::<Assets<PlateMaterial>>().len();
    assert!(n < 140, "{n} materials for one plate");
}

#[test]
fn it_all_comes_off() {
    let mut app = app();
    let e = app.world_mut().spawn(Plate::panel()).id();
    let g = app.world_mut().spawn(Gauge::health(0.5)).id();
    let c = app.world_mut().spawn(Cooldown::new(1.0)).id();
    let r = app.world_mut().spawn(Rule::gem()).id();
    app.update();
    let has = |app: &App| {
        [
            worn(app, e).is_some(),
            app.world().get::<MaterialNode<GaugeMaterial>>(g).is_some(),
            app.world()
                .get::<MaterialNode<CooldownMaterial>>(c)
                .is_some(),
            app.world().get::<MaterialNode<RuleMaterial>>(r).is_some(),
        ]
    };
    assert_eq!(has(&app), [true; 4]);
    app.world_mut().entity_mut(e).remove::<Plate>();
    app.world_mut().entity_mut(g).remove::<Gauge>();
    app.world_mut().entity_mut(c).remove::<Cooldown>();
    app.world_mut().entity_mut(r).remove::<Rule>();
    app.update();
    assert_eq!(has(&app), [false; 4]);
    // And despawning one is quiet.
    for e in [e, g, c, r] {
        app.world_mut().despawn(e);
    }
    app.update();
}

#[test]
fn odd_numbers_are_not_fatal() {
    let mut app = app();
    for v in [f32::NAN, f32::INFINITY, -3.0, 7.0] {
        app.world_mut().spawn(Gauge {
            shield: v,
            tick: v,
            ..Gauge::health(v)
        });
        app.world_mut().spawn(Cooldown {
            left: v,
            ..Cooldown::new(v)
        });
    }
    for _ in 0..3 {
        app.update();
    }
}
