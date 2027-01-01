//! What is on the screen while you play. Ordinary Bevy UI, with `Plate` and
//! `Gauge` to dress it.

use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy_menus::MenuSkin;
use bevy_plates::{Gauge, Plate};
use bevy_player::TouchStick;

use crate::goal::{time, Run};
use crate::Stage;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Stage::Play), (show, stick))
        .add_systems(Update, (update, follow_thumb).run_if(in_state(Stage::Play)));
}

#[derive(Component)]
struct Count;
#[derive(Component)]
struct Clock;

fn show(mut commands: Commands, skin: Res<MenuSkin>) {
    let words = |size: f32, color: Color| {
        (
            Text::default(),
            TextFont {
                font: skin.font.clone().unwrap_or_default().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        )
    };
    commands
        .spawn((
            // Gone when the go is over.
            DespawnOnExit(Stage::Play),
            Node {
                position_type: PositionType::Absolute,
                left: px(14),
                top: px(14),
                width: px(190),
                padding: UiRect::axes(px(14), px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            },
            skin.plate(Plate::soft()),
            // Clicks go through it, to the game.
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn((words(18.0, skin.ink), Count));
                    row.spawn((words(18.0, skin.dim), Clock));
                });
            panel.spawn((
                Node {
                    width: percent(100),
                    height: px(10),
                    ..default()
                },
                Gauge::progress(0.0).cut(3.0),
                Pickable::IGNORE,
            ));
        });
}

fn update(
    run: Res<Run>,
    mut count: Query<&mut Text, (With<Count>, Without<Clock>)>,
    mut clock: Query<&mut Text, With<Clock>>,
    mut bars: Query<&mut Gauge>,
) {
    for mut t in &mut count {
        t.0 = format!("{} of {}", run.found, run.of);
    }
    for mut t in &mut clock {
        t.0 = time(run.secs);
    }
    for mut g in &mut bars {
        g.value = run.found as f32 / run.of.max(1) as f32;
    }
}

/// On a phone, a stick under the left thumb. `bevy_player` reads the thumb: this
/// only draws it.
#[derive(Component)]
enum Stick {
    Ring,
    Thumb,
}

fn stick(mut commands: Commands) {
    for (part, size, fill) in [(Stick::Ring, 112.0, 0.10), (Stick::Thumb, 46.0, 0.55)] {
        commands.spawn((
            DespawnOnExit(Stage::Play),
            part,
            Node {
                position_type: PositionType::Absolute,
                width: px(size),
                height: px(size),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, fill)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.4)),
            Visibility::Hidden,
            Pickable::IGNORE,
        ));
    }
}

fn follow_thumb(touch: Res<TouchStick>, mut parts: Query<(&Stick, &mut Node, &mut Visibility)>) {
    for (part, mut node, mut seen) in &mut parts {
        let Some(from) = touch.from else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (at, half) = match part {
            Stick::Ring => (from, 56.0),
            Stick::Thumb => (
                from + (touch.to - from).clamp_length_max(TouchStick::REACH),
                23.0,
            ),
        };
        node.left = px(at.x - half);
        node.top = px(at.y - half);
        seen.set_if_neq(Visibility::Inherited);
    }
}
