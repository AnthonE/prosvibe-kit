//! A game's whole UI made of `bevy_plates`: bars, orbs, a hotbar with
//! cooldowns, and a choice of three cards. Everything on it works.
//!
//! Knobs: `skin` 0 to 3, `still=1` stops the fight, `health`, `mana`, `boss`,
//! `picked` and `cool` (the hotbar part way through its waits) hold it so, `head` and `foot` are how
//! much of the screen's top and bottom the page's own buttons cover.

use bevy::asset::RenderAssetUsages;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Activate, Button};
use bevy_plates::{Cooldown, Gauge, Metal, Plate, PlatesPlugin, Rule};
use bevy_weathered::WeatheredPlugin;

use crate::{yard, Knobs};

pub fn plugin(app: &mut App) {
    app.add_plugins((PlatesPlugin, WeatheredPlugin))
        .insert_resource(ClearColor(Color::srgb(0.62, 0.71, 0.8)))
        .insert_resource(bevy::pbr::DefaultOpaqueRendererMethod::forward())
        .init_resource::<Fight>()
        .add_systems(Startup, (art, yard::setup))
        .add_systems(Update, (yard::dress, build, fight, keys, show).chain());
}

/// A look for the lot.
struct Skin {
    metal: Metal,
    slab: Option<Color>,
    accent: Color,
    ink: Color,
    round: bool,
    neon: bool,
}

fn skin(n: usize) -> Skin {
    match n {
        1 => Skin {
            metal: Metal::SILVER,
            slab: Some(Color::srgb(0.10, 0.17, 0.27)),
            accent: Color::srgb(0.45, 0.78, 1.0),
            ink: Color::srgb(0.90, 0.95, 1.0),
            round: false,
            neon: false,
        },
        2 => Skin {
            metal: Color::srgb(0.25, 0.95, 0.90).into(),
            slab: Some(Color::srgba(0.03, 0.06, 0.09, 0.97)),
            accent: Color::srgb(1.0, 0.25, 0.62),
            ink: Color::srgb(0.85, 1.0, 0.98),
            round: false,
            neon: true,
        },
        3 => Skin {
            metal: Metal {
                lit: Color::srgb(1.0, 0.93, 0.85),
                shade: Color::srgb(0.80, 0.52, 0.62),
            },
            slab: Some(Color::srgb(0.42, 0.25, 0.55)),
            accent: Color::srgb(1.0, 0.72, 0.25),
            ink: Color::WHITE,
            round: true,
            neon: false,
        },
        _ => Skin {
            metal: Metal::BRONZE,
            slab: None,
            accent: Color::srgb(1.0, 0.72, 0.32),
            ink: Color::srgb(0.95, 0.90, 0.80),
            round: false,
            neon: false,
        },
    }
}

impl Skin {
    /// A plate in this skin.
    fn of(&self, mut p: Plate) -> Plate {
        p = p.metal(self.metal);
        if let (Some(slab), true) = (self.slab, p.top.alpha() > 0.0) {
            p = p.slab(slab);
        }
        if self.round {
            p = p.rounded();
            p.veins = 0.0;
            p.grain = 0.0;
            p.inlay = 0.0;
            p.lip = 0.5;
        }
        if self.neon {
            p.rim = p.rim.min(1.5);
            p.veins = 0.0;
            p.grain = 0.0;
            p.gem = 0.0;
            p = p.glow(self.metal.lit.with_alpha(0.16));
        }
        p
    }

    /// The button to press now.
    fn call(&self) -> Plate {
        let p = self.of(Plate::call());
        let c = self.accent.to_linear();
        p.slab(Color::linear_rgb(
            c.red * 0.30,
            c.green * 0.30,
            c.blue * 0.30,
        ))
        .glow(self.accent.with_alpha(0.25))
    }
}

#[derive(Resource)]
struct Art {
    title: Handle<Font>,
    plain: Handle<Font>,
    icons: Vec<Handle<Image>>,
}

const FIRE: usize = 0;
const ICE: usize = 1;
const BOLT: usize = 2;
const SHIELD: usize = 3;
const POTION: usize = 4;
const HELM: usize = 5;

/// The icons are drawn here too: a shape, a light in it, a dark ground.
fn icon(kind: usize) -> Image {
    const N: usize = 96;
    let circle = |p: Vec2, at: Vec2, r: f32| p.distance(at) - r;
    let boxy = |p: Vec2, at: Vec2, h: Vec2| {
        let q = (p - at).abs() - h;
        q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
    };
    // A polygon: inside is less than nothing.
    let poly = |p: Vec2, v: &[Vec2]| {
        let (mut d, mut s) = (f32::MAX, 1.0);
        for i in 0..v.len() {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            let (e, w) = (b - a, p - a);
            d = d.min((w - e * (w.dot(e) / e.length_squared()).clamp(0.0, 1.0)).length());
            let c = [p.y >= a.y, p.y < b.y, e.x * w.y > e.y * w.x];
            if c == [true; 3] || c == [false; 3] {
                s = -s;
            }
        }
        d * s
    };
    let shape = |p: Vec2| -> f32 {
        let v = Vec2::new;
        match kind {
            FIRE => {
                let q = v(p.x + 0.12 * (p.y * 6.0).sin() * (0.4 - p.y), p.y);
                // Wide at the foot, drawn up to a point.
                let up = ((0.30 - q.y) / 1.06).clamp(0.0, 1.0);
                let body = (q.x.abs() - 0.44 * (1.0 - up).powf(0.8)).max(q.y - 0.30);
                body.max(-0.76 - q.y).min(circle(q, v(0.0, 0.28), 0.44))
            }
            ICE => {
                let a = (p.y.atan2(p.x) / (std::f32::consts::PI / 3.0)).round()
                    * (std::f32::consts::PI / 3.0);
                let q = Vec2::from_angle(-a).rotate(p);
                let arm = boxy(q, v(0.32, 0.0), v(0.36, 0.05));
                let fork = |x: f32| {
                    let w = Vec2::from_angle(-0.9).rotate(v(q.x - x, q.y.abs()));
                    boxy(w, v(0.11, 0.0), v(0.12, 0.04))
                };
                arm.min(fork(0.28)).min(fork(0.48))
            }
            BOLT => poly(
                p,
                &[
                    v(0.16, -0.78),
                    v(-0.44, 0.10),
                    v(-0.06, 0.10),
                    v(-0.18, 0.78),
                    v(0.46, -0.16),
                    v(0.06, -0.16),
                ],
            ),
            SHIELD => poly(
                p,
                &[
                    v(0.0, -0.72),
                    v(0.56, -0.50),
                    v(0.52, 0.12),
                    v(0.30, 0.48),
                    v(0.0, 0.74),
                    v(-0.30, 0.48),
                    v(-0.52, 0.12),
                    v(-0.56, -0.50),
                ],
            ),
            POTION => circle(p, v(0.0, 0.22), 0.46)
                .min(boxy(p, v(0.0, -0.38), v(0.14, 0.24)))
                .min(boxy(p, v(0.0, -0.62), v(0.22, 0.06))),
            _ => {
                let dome = circle(p, v(0.0, -0.10), 0.56).max(p.y - 0.05);
                let jaw = poly(
                    p,
                    &[
                        v(-0.56, 0.0),
                        v(0.56, 0.0),
                        v(0.42, 0.66),
                        v(0.0, 0.80),
                        v(-0.42, 0.66),
                    ],
                );
                let slit = boxy(p, v(0.0, 0.02), v(0.40, 0.055)).min(boxy(
                    p,
                    v(0.0, 0.36),
                    v(0.045, 0.32),
                ));
                dome.min(jaw).max(-slit)
            }
        }
    };
    let (ground, low, high) = [
        ([0.20, 0.05, 0.02], [0.95, 0.25, 0.05], [1.0, 0.88, 0.35]),
        ([0.03, 0.09, 0.19], [0.25, 0.62, 0.95], [0.92, 0.99, 1.0]),
        ([0.10, 0.05, 0.20], [0.72, 0.42, 1.0], [1.0, 0.95, 0.75]),
        ([0.06, 0.09, 0.11], [0.35, 0.46, 0.55], [0.90, 0.95, 1.0]),
        ([0.05, 0.13, 0.06], [0.78, 0.10, 0.20], [1.0, 0.62, 0.55]),
        ([0.10, 0.08, 0.07], [0.33, 0.31, 0.32], [0.88, 0.84, 0.78]),
    ][kind.min(5)];
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| -> [f32; 3] {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
    };
    let mut data = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
            let d = shape(p);
            let light = (1.0 - p.length() * 0.65).max(0.0);
            let mut c = mix(ground, low, 0.34 * light * light);
            // A glow round it, then the thing, lit from the top left.
            c = mix(c, low, 0.45 * (-d.max(0.0) * 7.0).exp());
            let on = (0.5 - d * N as f32 * 0.5).clamp(0.0, 1.0);
            let k = (0.62 - p.y * 0.55 - p.x * 0.25).clamp(0.0, 1.0);
            let edge = (1.0 + d * 11.0).clamp(0.0, 1.0);
            c = mix(c, mix(mix(low, high, k), high, edge * 0.45 * k), on);
            data.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            data.push(255);
        }
    }
    let size = Extent3d {
        width: N as u32,
        height: N as u32,
        depth_or_array_layers: 1,
    };
    Image::new(
        size,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn art(mut commands: Commands, files: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Art {
        title: files.load("Cinzel-Bold.ttf"),
        plain: files.load("RobotoCondensed-Bold.ttf"),
        icons: (0..6).map(|k| images.add(icon(k))).collect(),
    });
}

/// How the fight stands.
#[derive(Resource)]
struct Fight {
    health: f32,
    shield: f32,
    mana: f32,
    boss: f32,
    next: f32,
    picked: Option<usize>,
    level: u32,
    xp: f32,
}

impl Default for Fight {
    fn default() -> Self {
        Self {
            health: 0.86,
            shield: 0.0,
            mana: 0.74,
            boss: 0.92,
            next: 2.0,
            picked: None,
            level: 7,
            xp: 0.35,
        }
    }
}

#[derive(Component)]
struct Root;
#[derive(Component, Clone, Copy)]
enum Shows {
    Health,
    Mana,
    Boss,
    Xp,
    Danger,
}
#[derive(Component)]
struct Card(usize);
#[derive(Component)]
struct Take;
#[derive(Component)]
struct Level;
/// A slot's spell: its number, what it costs.
#[derive(Component, Clone, Copy)]
struct Slot(usize);

/// Seconds to wait, mana, name.
const SPELLS: [(f32, f32); 5] = [
    (1.5, 0.10),
    (4.0, 0.14),
    (7.0, 0.20),
    (9.0, 0.16),
    (12.0, 0.0),
];

/// The whole of it, again when the skin or the screen's shape changes.
fn build(
    mut commands: Commands,
    knobs: Res<Knobs>,
    art: Res<Art>,
    fight: Res<Fight>,
    windows: Query<&Window>,
    old: Query<Entity, With<Root>>,
    mut ui: ResMut<UiScale>,
    mut was: Local<Option<(usize, bool, i32, i32)>>,
) {
    let Ok(w) = windows.single() else { return };
    let small = w.width() < 700.0;
    let (head, foot) = (knobs.or("head", 14.0), knobs.or("foot", 14.0));
    // Smaller on a short screen, so that it all fits between the page's own.
    let need = if small { 440.0 } else { 620.0 };
    let fit = ((w.height() - head - foot) / need).clamp(0.3, 1.0);
    if (ui.0 - fit).abs() > 1e-3 {
        ui.0 = fit;
    }
    let (head, foot) = (head / fit, foot / fit);
    let now = (knobs.get("skin") as usize, small, head as i32, foot as i32);
    if *was == Some(now) {
        return;
    }
    *was = Some(now);
    for e in &old {
        commands.entity(e).despawn();
    }
    let s = skin(now.0);
    let words = |text: &str, size: f32, color: Color, title: bool| {
        (
            Text::new(text),
            TextFont {
                font: if title { &art.title } else { &art.plain }.clone().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            Pickable::IGNORE,
        )
    };
    let dim = s.ink.mix(&Color::BLACK, 0.28);
    let round = |px_: f32| {
        if s.round {
            BorderRadius::all(px(px_))
        } else {
            BorderRadius::ZERO
        }
    };
    let bar = |height: f32| Node {
        width: percent(100),
        height: px(height),
        border_radius: round(height / 2.0),
        ..default()
    };
    let cut = if s.round { 0.0 } else { 4.0 };
    let row = |gap: f32| Node {
        align_items: AlignItems::Center,
        column_gap: px(gap),
        ..default()
    };
    let column = |gap: f32| Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(gap),
        ..default()
    };

    commands
        .spawn((
            Root,
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect {
                    left: px(14),
                    right: px(14),
                    top: px(head),
                    bottom: px(foot),
                },
                ..column(8.0)
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            // Red round the screen's edge while health is low.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    left: px(0),
                    top: px(0),
                    ..default()
                },
                Shows::Danger,
                Pickable::IGNORE,
            ));

            // You, and what you are fighting.
            root.spawn(Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                column_gap: px(10),
                ..default()
            })
            .with_children(|top| {
                let side = if small { 52.0 } else { 76.0 };
                top.spawn((
                    Node {
                        padding: UiRect::all(px(if small { 8.0 } else { 11.0 })),
                        border_radius: round(18.0),
                        ..row(10.0)
                    },
                    s.of(Plate::soft()),
                ))
                .with_children(|you| {
                    you.spawn((
                        Node {
                            width: px(side),
                            height: px(side),
                            border_radius: round(14.0),
                            ..default()
                        },
                        ImageNode::new(art.icons[HELM].clone()),
                        s.of(Plate::frame()).runner(0.5),
                    ));
                    you.spawn(Node {
                        width: px(if small { 104.0 } else { 220.0 }),
                        align_items: AlignItems::FlexStart,
                        ..column(5.0)
                    })
                    .with_children(|c| {
                        c.spawn((Node {
                            width: percent(100),
                            justify_content: JustifyContent::SpaceBetween,
                            ..row(6.0)
                        },))
                            .with_children(|c| {
                                c.spawn(words(
                                    if small { "Rowan" } else { "Rowan Ashdown" },
                                    if small { 14.0 } else { 18.0 },
                                    s.ink,
                                    true,
                                ));
                                c.spawn((
                                    Level,
                                    words(&fight.level.to_string(), 15.0, s.accent, false),
                                ));
                            });
                        c.spawn((
                            bar(if small { 15.0 } else { 20.0 }),
                            Gauge {
                                shield: fight.shield,
                                ..Gauge::health(fight.health)
                            }
                            .cut(cut),
                            Shows::Health,
                        ));
                        c.spawn((
                            bar(if small { 8.0 } else { 11.0 }),
                            Gauge::mana(fight.mana).cut(cut * 0.6),
                            Shows::Mana,
                        ));
                    });
                });
                top.spawn((
                    Node {
                        width: px(if small { 130.0 } else { 400.0 }),
                        padding: UiRect::all(px(if small { 9.0 } else { 12.0 })),
                        border_radius: round(18.0),
                        ..column(6.0)
                    },
                    s.of(Plate::soft()),
                ))
                .with_children(|boss| {
                    boss.spawn(words(
                        if small {
                            "The Warden"
                        } else {
                            "The Warden of the Yard"
                        },
                        if small { 14.0 } else { 18.0 },
                        s.ink,
                        true,
                    ));
                    boss.spawn((
                        bar(if small { 13.0 } else { 18.0 }),
                        Gauge::enemy(fight.boss).ticks(0.25, 9).cut(cut),
                        Shows::Boss,
                    ));
                });
            });

            // Three cards, one to take.
            root.spawn((
                Node {
                    padding: UiRect::axes(
                        px(if small { 14.0 } else { 26.0 }),
                        px(if small { 12.0 } else { 18.0 }),
                    ),
                    border_radius: round(26.0),
                    ..column(if small { 8.0 } else { 10.0 })
                },
                s.of(Plate::panel()),
            ))
            .with_children(|panel| {
                panel.spawn(words(
                    "Choose a gift",
                    if small { 20.0 } else { 26.0 },
                    s.ink,
                    true,
                ));
                panel.spawn((
                    Node {
                        width: percent(86),
                        height: px(15),
                        ..default()
                    },
                    Rule::gem().metal(s.metal),
                ));
                panel
                    .spawn(row(if small { 8.0 } else { 16.0 }))
                    .with_children(|cards| {
                        for (i, (name, kind, what, metal)) in [
                            ("Cinder", FIRE, "Fire burns twice", Metal::SILVER),
                            ("Rime", ICE, "Ice holds longer", Metal::GOLD),
                            (
                                "Storm",
                                BOLT,
                                "Bolts leap to three",
                                Metal {
                                    lit: Color::srgb(0.96, 0.70, 1.0),
                                    shade: Color::srgb(0.30, 0.12, 0.46),
                                },
                            ),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let look = card(&s, i, metal, false, small);
                            cards
                                .spawn((
                                    Node {
                                        width: px(if small { 102.0 } else { 158.0 }),
                                        height: px(if small { 156.0 } else { 220.0 }),
                                        padding: UiRect {
                                            top: px(if small { 9.0 } else { 12.0 }),
                                            ..UiRect::all(px(10))
                                        },
                                        border_radius: round(16.0),
                                        ..column(if small { 10.0 } else { 16.0 })
                                    },
                                    Button,
                                    Card(i),
                                    look,
                                ))
                                .observe(move |_: On<Activate>, mut fight: ResMut<Fight>| {
                                    fight.picked = Some(i)
                                })
                                .with_children(|c| {
                                    c.spawn(words(
                                        name,
                                        if small { 15.0 } else { 18.0 },
                                        metal.lit,
                                        true,
                                    ));
                                    let side = if small { 54.0 } else { 84.0 };
                                    c.spawn((
                                        Node {
                                            width: px(side),
                                            height: px(side),
                                            margin: UiRect::top(px(4)),
                                            border_radius: round(side / 2.0),
                                            ..default()
                                        },
                                        ImageNode::new(art.icons[kind].clone()),
                                        s.of(Plate::frame()).metal(metal),
                                        Pickable::IGNORE,
                                    ));
                                    c.spawn((
                                        words(what, if small { 13.0 } else { 15.0 }, dim, false),
                                        TextLayout::justify(Justify::Center),
                                    ));
                                });
                        }
                    });
                panel
                    .spawn((
                        Node {
                            padding: UiRect::axes(px(34), px(if small { 9.0 } else { 11.0 })),
                            margin: UiRect::top(px(4)),
                            border_radius: round(22.0),
                            ..default()
                        },
                        Button,
                        Take,
                        s.call(),
                        InteractionDisabled,
                    ))
                    .observe(|_: On<Activate>, mut fight: ResMut<Fight>| {
                        if fight.picked.take().is_some() {
                            fight.xp += 0.4;
                            fight.health = (fight.health + 0.15).min(1.0);
                        }
                    })
                    .with_child(words(
                        "Take it",
                        if small { 16.0 } else { 18.0 },
                        s.ink,
                        true,
                    ));
            });

            // The hotbar between two orbs.
            root.spawn(Node {
                align_items: AlignItems::FlexEnd,
                ..row(if small { 7.0 } else { 16.0 })
            })
            .with_children(|bottom| {
                let orb = if small { 62.0 } else { 104.0 };
                let ball = || Node {
                    width: px(orb),
                    height: px(orb),
                    border_radius: BorderRadius::MAX,
                    padding: UiRect::all(px(if small { 3.0 } else { 5.0 })),
                    ..default()
                };
                let liquid = || Node {
                    width: percent(100),
                    height: percent(100),
                    border_radius: BorderRadius::MAX,
                    ..default()
                };
                let ring = Plate {
                    rim: if small { 4.0 } else { 6.0 },
                    ..Plate::frame()
                }
                .metal(s.metal);
                bottom.spawn((ball(), ring)).with_child((
                    liquid(),
                    Gauge::enemy(fight.health).upright(),
                    Shows::Health,
                ));
                bottom
                    .spawn((
                        Node {
                            padding: UiRect::all(px(if small { 7.0 } else { 11.0 })),
                            border_radius: round(18.0),
                            ..column(7.0)
                        },
                        {
                            let mut p = s.of(Plate::panel()).gem(0.0);
                            p.inlay = 0.0;
                            p
                        },
                    ))
                    .with_children(|dock| {
                        dock.spawn(row(if small { 5.0 } else { 8.0 }))
                            .with_children(|slots| {
                                let side = if small { 35.0 } else { 58.0 };
                                for i in 0..5 {
                                    slots
                                        .spawn((
                                            Node {
                                                width: px(side),
                                                height: px(side),
                                                border_radius: round(12.0),
                                                ..default()
                                            },
                                            ImageNode::new(art.icons[i].clone()),
                                            s.of(Plate::frame()),
                                            Button,
                                            Slot(i),
                                        ))
                                        .observe(cast)
                                        .with_children(|c| {
                                            c.spawn((
                                                Node {
                                                    position_type: PositionType::Absolute,
                                                    left: px(3),
                                                    top: px(3),
                                                    width: px(side - 6.0),
                                                    height: px(side - 6.0),
                                                    border_radius: round(9.0),
                                                    ..default()
                                                },
                                                Cooldown::new(SPELLS[i].0),
                                                Pickable::IGNORE,
                                            ));
                                            if !small {
                                                c.spawn((
                                                    Node {
                                                        position_type: PositionType::Absolute,
                                                        right: px(7),
                                                        bottom: px(4),
                                                        ..default()
                                                    },
                                                    Pickable::IGNORE,
                                                ))
                                                .with_child((
                                                    words(
                                                        &(i + 1).to_string(),
                                                        14.0,
                                                        Color::WHITE,
                                                        false,
                                                    ),
                                                    TextShadow {
                                                        offset: Vec2::splat(1.0),
                                                        color: Color::BLACK,
                                                    },
                                                ));
                                            }
                                        });
                                }
                            });
                        dock.spawn((bar(7.0), Gauge::progress(fight.xp), Shows::Xp));
                    });
                bottom.spawn((ball(), ring)).with_child((
                    liquid(),
                    Gauge::mana(fight.mana).upright(),
                    Shows::Mana,
                ));
            });
        });
}

fn card(s: &Skin, i: usize, metal: Metal, picked: bool, small: bool) -> Plate {
    let mut p = s
        .of(Plate::card())
        .metal(metal)
        .band(if small { 27.0 } else { 36.0 });
    if s.round {
        p = p.metal(metal);
    }
    p = p.glow(metal.lit.with_alpha(if picked { 0.20 } else { 0.08 }));
    p.runner = if picked { 1.0 } else { 0.0 };
    if i == 2 {
        p = p.prism();
    }
    p
}

fn cast(
    on: On<Activate>,
    slots: Query<(&Slot, &Children)>,
    mut clocks: Query<&mut Cooldown>,
    mut fight: ResMut<Fight>,
) {
    let Ok((slot, children)) = slots.get(on.entity) else {
        return;
    };
    for c in children {
        let Ok(mut clock) = clocks.get_mut(*c) else {
            continue;
        };
        let cost = SPELLS[slot.0].1;
        if !clock.ready() || fight.mana < cost {
            return;
        }
        clock.start();
        fight.mana -= cost;
        match slot.0 {
            FIRE => fight.boss -= 0.09,
            ICE => fight.boss -= 0.14,
            BOLT => fight.boss -= 0.24,
            SHIELD => fight.shield = 0.25,
            _ => fight.health = (fight.health + 0.45).min(1.0),
        }
    }
}

fn keys(keys: Res<ButtonInput<KeyCode>>, slots: Query<(Entity, &Slot)>, mut commands: Commands) {
    const ALL: [KeyCode; 5] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
    ];
    for (entity, slot) in &slots {
        if keys.just_pressed(ALL[slot.0]) {
            commands.trigger(Activate { entity });
        }
    }
}

/// It hits back.
fn fight(
    time: Res<Time>,
    knobs: Res<Knobs>,
    mut f: ResMut<Fight>,
    mut clocks: Query<&mut Cooldown>,
) {
    for (name, v) in [("health", 0), ("mana", 1), ("boss", 2)] {
        let to = knobs.or(name, -1.0);
        if to >= 0.0 {
            match v {
                0 => f.health = to,
                1 => f.mana = to,
                _ => f.boss = to,
            }
        }
    }
    if knobs.or("picked", -1.0) >= 0.0 {
        f.picked = Some(knobs.get("picked") as usize);
    }
    if knobs.on("cool") {
        for (i, mut c) in clocks.iter_mut().enumerate() {
            c.left = c.secs * [0.0, 0.35, 0.8, 0.0, 0.6][i % 5];
        }
    }
    if knobs.on("still") {
        return;
    }
    let dt = time.delta_secs();
    f.mana = (f.mana + 0.035 * dt).min(1.0);
    f.next -= dt;
    if f.next <= 0.0 {
        f.next = 2.6;
        let hit = 0.13;
        let held = f.shield.min(hit);
        f.shield -= held;
        f.health -= hit - held;
        if f.health <= 0.0 {
            f.health = 1.0;
        }
    }
    if f.boss <= 0.0 {
        f.boss = 1.0;
        f.xp += 0.3;
    }
    if f.xp >= 1.0 {
        f.xp -= 1.0;
        f.level += 1;
    }
}

fn show(
    mut commands: Commands,
    fight: Res<Fight>,
    knobs: Res<Knobs>,
    windows: Query<&Window>,
    mut gauges: Query<(&Shows, &mut Gauge)>,
    danger: Query<(Entity, &Shows, Has<Plate>)>,
    mut cards: Query<(&Card, &mut Plate)>,
    take: Query<(Entity, Has<InteractionDisabled>), With<Take>>,
    mut level: Query<&mut Text, With<Level>>,
    places: Query<(&UiGlobalTransform, Option<&Slot>, Option<&Card>, Has<Take>)>,
) {
    for (what, mut g) in &mut gauges {
        let (value, shield) = match what {
            Shows::Health => (fight.health, if g.upright { 0.0 } else { fight.shield }),
            Shows::Mana => (fight.mana, 0.0),
            Shows::Boss => (fight.boss, 0.0),
            _ => (fight.xp, 0.0),
        };
        if g.value != value || g.shield != shield {
            g.value = value;
            g.shield = shield;
        }
    }
    let low = fight.health < 0.25;
    for (e, what, on) in &danger {
        if matches!(what, Shows::Danger) && on != low {
            if low {
                commands.entity(e).insert(Plate::danger());
            } else {
                commands.entity(e).remove::<Plate>();
            }
        }
    }
    let s = skin(knobs.get("skin") as usize);
    let small = windows.single().is_ok_and(|w| w.width() < 700.0);
    for (c, mut p) in &mut cards {
        let want = card(&s, c.0, p.metal, fight.picked == Some(c.0), small);
        if *p != want {
            *p = want;
        }
    }
    for (e, off) in &take {
        if off && fight.picked.is_some() {
            commands.entity(e).remove::<InteractionDisabled>();
        } else if !off && fight.picked.is_none() {
            commands.entity(e).insert(InteractionDisabled);
        }
    }
    for mut t in &mut level {
        let now = fight.level.to_string();
        if t.0 != now {
            t.0 = now;
        }
    }
    // Where a few things are, for the page's own test.
    let mut at = Vec::new();
    let dots = windows.single().map_or(1.0, |w| w.scale_factor());
    for (place, slot, card, take) in &places {
        let name = match (slot, card, take) {
            (Some(Slot(ICE)), ..) => "ice",
            (_, Some(Card(1)), _) => "card",
            (.., true) => "take",
            _ => continue,
        };
        let p = place.translation / dots;
        at.push(format!("\"{name}\":[{:.0},{:.0}]", p.x, p.y));
    }
    let places = at.join(",");
    let picked = fight.picked.map_or(-1, |p| p as i32);
    crate::say(format!(
        "{{\"health\":{:.3},\"mana\":{:.3},\"boss\":{:.3},\"picked\":{picked},\"xp\":{:.3},\"level\":{},\"places\":{{{places}}}}}",
        fight.health, fight.mana, fight.boss, fight.xp, fight.level
    ));
}
