//! The menus on the screen.

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::events::{PointerClick, PointerDrag, PointerMove, PointerOver, PointerPress};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::{UiGlobalTransform, Val2};
use bevy::window::PrimaryWindow;
use bevy_plates::{Gauge, Lit, Plate, Rule};

use crate::{key_name, Act, MenuSkin, Menus, Page, Row, Settings, Value, What};

/// A page on the screen, and how long it has been.
#[derive(Component)]
pub(crate) struct Root(f32);
/// What slides in.
#[derive(Component)]
pub(crate) struct Slides;
/// What scrolls.
#[derive(Component)]
pub(crate) struct Pane;
/// Beside it, and what shows where it is.
#[derive(Component)]
pub(crate) struct Rail;
#[derive(Component)]
pub(crate) struct Thumb;
/// A row, by its place.
#[derive(Component, Clone, Copy)]
pub(crate) struct Place(usize);
/// A settings row, lit from behind when it has the focus.
#[derive(Component)]
pub(crate) struct Lane;
/// What shows a setting: its words, its bar, its switch.
#[derive(Component, Clone, Copy)]
pub(crate) enum Shows {
    Words(usize),
    Bar(usize),
    Chip(usize),
}
#[derive(Component)]
pub(crate) struct PauseButton;

/// What the page was last built for.
#[derive(PartialEq, Clone)]
pub(crate) struct Built {
    turn: u32,
    size: [i32; 2],
    skin: MenuSkin,
    button: bool,
}

const WHITE: Color = Color::WHITE;

/// Makes the nodes, in the skin, `f` times their size.
struct Maker<'a> {
    skin: &'a MenuSkin,
    f: f32,
}

impl Maker<'_> {
    fn px(&self, v: f32) -> Val {
        px(v * self.f)
    }

    fn words(&self, text: &str, size: f32, color: Color, title: bool) -> impl Bundle {
        let font = if title {
            &self.skin.title_font
        } else {
            &self.skin.font
        };
        (
            Text::new(text),
            TextFont {
                font: font.clone().unwrap_or_default().into(),
                font_size: FontSize::Px(size * self.f),
                ..default()
            },
            TextColor(color),
            Pickable::IGNORE,
        )
    }

    fn round(&self, r: f32) -> BorderRadius {
        if self.skin.round {
            BorderRadius::all(self.px(r))
        } else {
            BorderRadius::ZERO
        }
    }

    fn column(&self, gap: f32) -> Node {
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: self.px(gap),
            ..default()
        }
    }

    fn button(&self, to: &mut ChildSpawnerCommands, i: usize, row: &Row, main: bool, wide: bool) {
        let plate = if main {
            self.skin.main()
        } else {
            self.skin.button()
        };
        let node = Node {
            width: if wide { percent(100) } else { auto() },
            min_width: self.px(if wide { 0.0 } else { 120.0 }),
            min_height: self.px(44.0),
            flex_shrink: 0.0,
            padding: UiRect::axes(self.px(20.0), self.px(8.0)),
            border_radius: self.round(22.0),
            justify_content: JustifyContent::Center,
            ..self.column(1.0)
        };
        to.spawn((node, plate, Place(i)))
            .observe(over)
            .observe(moved)
            .observe(click)
            .with_children(|b| {
                b.spawn((
                    self.words(&row.label, 18.0, self.skin.ink, true),
                    TextShadow {
                        offset: Vec2::new(0.0, 1.0),
                        color: Color::srgba(0.0, 0.0, 0.0, 0.75),
                    },
                ));
                if let Some(note) = &row.note {
                    b.spawn(self.words(note, 13.0, self.skin.dim, false));
                }
            });
    }

    fn setting(&self, to: &mut ChildSpawnerCommands, i: usize, row: &Row, narrow: bool) {
        let node = Node {
            width: percent(100),
            min_height: self.px(44.0),
            flex_shrink: 0.0,
            padding: UiRect::axes(self.px(12.0), self.px(6.0)),
            column_gap: self.px(12.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            border_radius: self.round(12.0),
            ..default()
        };
        to.spawn((node, self.skin.row(false), Place(i), Lane))
            .observe(over)
            .observe(moved)
            .observe(click)
            .with_children(|r| {
                r.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 1.0,
                        row_gap: self.px(1.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|n| {
                    n.spawn(self.words(&row.label, 17.0, self.skin.ink, false));
                    if let Some(note) = &row.note {
                        n.spawn(self.words(note, 13.0, self.skin.dim, false));
                    }
                });
                self.control(r, i, row, narrow);
            });
    }

    fn control(&self, r: &mut ChildSpawnerCommands, i: usize, row: &Row, narrow: bool) {
        let chip = |wide: f32| Node {
            min_width: self.px(wide),
            min_height: self.px(32.0),
            padding: UiRect::axes(self.px(10.0), self.px(4.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: self.round(16.0),
            ..default()
        };
        let line = Node {
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: self.px(8.0),
            ..default()
        };
        match &row.what {
            What::Slider { .. } => {
                r.spawn((line, Pickable::IGNORE)).with_children(|l| {
                    l.spawn((
                        Node {
                            min_width: self.px(46.0),
                            justify_content: JustifyContent::FlexEnd,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_child((self.words("", 16.0, self.skin.ink, false), Shows::Words(i)));
                    // Taller than the bar, for a thumb.
                    l.spawn((
                        Node {
                            width: self.px(if narrow { 128.0 } else { 210.0 }),
                            height: self.px(34.0),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Place(i),
                    ))
                    .observe(slide_press)
                    .observe(slide_drag)
                    .observe(|mut c: On<PointerClick>| c.propagate(false))
                    .with_child((
                        Node {
                            width: percent(100),
                            height: self.px(14.0),
                            border_radius: self.round(7.0),
                            ..default()
                        },
                        Gauge {
                            eased: false,
                            cut: if self.skin.round { 0.0 } else { 3.0 * self.f },
                            ..Gauge::new(self.skin.accent, 0.0)
                        },
                        Shows::Bar(i),
                        Pickable::IGNORE,
                    ));
                });
            }
            What::Choice { .. } => {
                r.spawn((line, Pickable::IGNORE)).with_children(|l| {
                    for (sign, by) in [("<", -1), (">", 1)] {
                        if by > 0 {
                            l.spawn((
                                Node {
                                    min_width: self.px(if narrow { 84.0 } else { 120.0 }),
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ))
                            .with_child((
                                self.words("", 16.0, self.skin.ink, false),
                                Shows::Words(i),
                            ));
                        }
                        l.spawn((chip(34.0), self.skin.chip(false)))
                            .observe(move |mut c: On<PointerClick>, mut m: ResMut<Menus>| {
                                c.propagate(false);
                                if m.dragged < SLIP {
                                    m.acts.push(Act::Adjust(i, by));
                                }
                            })
                            .with_child(self.words(sign, 16.0, self.skin.accent, false));
                    }
                });
            }
            _ => {
                r.spawn((
                    Node {
                        flex_shrink: 0.0,
                        ..chip(68.0)
                    },
                    self.skin.chip(false),
                    Shows::Chip(i),
                    Pickable::IGNORE,
                ))
                .with_child((self.words("", 16.0, self.skin.ink, false), Shows::Words(i)));
            }
        }
    }

    fn row(&self, to: &mut ChildSpawnerCommands, i: usize, row: &Row, page: &Page, narrow: bool) {
        match row.what {
            What::Label => {
                to.spawn((
                    Node {
                        width: percent(100),
                        flex_shrink: 0.0,
                        padding: UiRect::new(self.px(4.0), px(0), self.px(10.0), self.px(2.0)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_child(self.words(&row.label, 15.0, self.skin.accent, true));
            }
            What::Text => {
                to.spawn((
                    Node {
                        width: percent(100),
                        flex_shrink: 0.0,
                        padding: UiRect::axes(self.px(4.0), self.px(4.0)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_child(self.words(&row.label, 16.0, self.skin.dim, false));
            }
            _ if row.what.is_button() => {
                // The first is the one to press, and never a Yes.
                let first = page.menu.rows.iter().position(|r| r.what.is_button());
                let main = first == Some(i)
                    && page.yes.is_none()
                    && matches!(row.what, What::Button { .. });
                self.button(to, i, row, main, true);
            }
            _ => self.setting(to, i, row, narrow),
        }
    }

    fn page(&self, root: &mut ChildSpawnerCommands, page: &Page, size: Vec2) {
        let menu = &page.menu;
        let narrow = size.x < 560.0;
        let foot = menu.foot();
        let settings = foot > 0;
        let wide = if settings {
            620.0
        } else if menu.title {
            280.0
        } else {
            360.0
        };
        let width = px((wide * self.f).min(size.x * 0.94));
        let mut frame = root.spawn((
            Node {
                width,
                max_height: percent(94),
                padding: if menu.title {
                    UiRect::ZERO
                } else {
                    UiRect::axes(self.px(22.0), self.px(20.0))
                },
                border_radius: self.round(24.0),
                ..self.column(10.0)
            },
            Slides,
            UiTransform::default(),
        ));
        if !menu.title {
            frame.insert(self.skin.plate(Plate::panel()));
        }
        frame.with_children(|p| {
            if !menu.title {
                let size = if page.yes.is_some() { 20.0 } else { 26.0 };
                p.spawn((
                    self.words(&menu.heading, size, self.skin.ink, true),
                    TextLayout::justify(Justify::Center),
                ));
                if let Some(under) = &menu.under {
                    p.spawn((
                        self.words(under, 15.0, self.skin.dim, false),
                        TextLayout::justify(Justify::Center),
                    ));
                }
                p.spawn((
                    Node {
                        width: percent(86),
                        height: self.px(15.0),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Rule::gem().metal(self.skin.metal),
                    Pickable::IGNORE,
                ));
            }
            if settings {
                p.spawn((
                    Node {
                        width: percent(100),
                        min_height: px(0),
                        flex_shrink: 1.0,
                        column_gap: self.px(6.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|both| {
                    both.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            min_height: px(0),
                            overflow: Overflow::scroll_y(),
                            ..self.column(5.0)
                        },
                        ScrollPosition::default(),
                        Pane,
                    ))
                    .observe(drag_pane)
                    .with_children(|pane| {
                        for (i, row) in menu.rows[..foot].iter().enumerate() {
                            self.row(pane, i, row, page, narrow);
                        }
                    });
                    // How far down it is: no room is taken when it all fits.
                    both.spawn((
                        Node {
                            width: self.px(4.0),
                            display: Display::None,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
                        Rail,
                        Pickable::IGNORE,
                    ))
                    .with_child((
                        Node {
                            position_type: PositionType::Absolute,
                            width: percent(100),
                            ..default()
                        },
                        BackgroundColor(self.skin.accent.with_alpha(0.8)),
                        Thumb,
                        Pickable::IGNORE,
                    ));
                });
                p.spawn((
                    Node {
                        flex_wrap: FlexWrap::Wrap,
                        flex_shrink: 0.0,
                        justify_content: JustifyContent::Center,
                        column_gap: self.px(10.0),
                        row_gap: self.px(8.0),
                        margin: UiRect::top(self.px(4.0)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|f| {
                    for (i, row) in menu.rows.iter().enumerate().skip(foot) {
                        self.button(f, i, row, false, false);
                    }
                });
            } else {
                for (i, row) in menu.rows.iter().enumerate() {
                    self.row(p, i, row, page, narrow);
                }
            }
        });
    }
}

/// A finger that has gone this far was scrolling, not pressing.
const SLIP: f32 = 12.0;

fn over(e: On<PointerOver>, rows: Query<&Place>, mut m: ResMut<Menus>) {
    if let Ok(r) = rows.get(e.entity) {
        m.bypass_change_detection().acts.push(Act::Focus(r.0));
    }
}

/// So that the keys and the pointer can take turns with no row left between.
fn moved(e: On<PointerMove>, rows: Query<&Place>, mut m: ResMut<Menus>) {
    if let Ok(r) = rows.get(e.entity) {
        if e.delta != Vec2::ZERO {
            let m = m.bypass_change_detection();
            m.keyed = false;
            m.acts.push(Act::Focus(r.0));
        }
    }
}

fn click(mut e: On<PointerClick>, rows: Query<&Place>, mut m: ResMut<Menus>) {
    e.propagate(false);
    if let Ok(r) = rows.get(e.entity) {
        let m = m.bypass_change_detection();
        m.keyed = false;
        if m.dragged < SLIP {
            m.acts.push(Act::Press(r.0));
        }
    }
}

/// How far along a slider a place on the screen is.
fn along(
    at: Vec2,
    e: Entity,
    nodes: &Query<(&Place, &ComputedNode, &UiGlobalTransform)>,
    windows: &Query<&Window, With<PrimaryWindow>>,
) -> Option<Act> {
    let (row, node, t) = nodes.get(e).ok()?;
    let dots = windows.single().ok()?.scale_factor();
    let x = (at.x * dots - t.translation.x) / node.size().x.max(1.0) + 0.5;
    Some(Act::Slide(row.0, x))
}

fn slide_press(
    e: On<PointerPress>,
    nodes: Query<(&Place, &ComputedNode, &UiGlobalTransform)>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut m: ResMut<Menus>,
) {
    if let Some(a) = along(e.pointer.position, e.entity, &nodes, &windows) {
        m.bypass_change_detection().acts.push(a);
    }
}

fn slide_drag(
    mut e: On<PointerDrag>,
    nodes: Query<(&Place, &ComputedNode, &UiGlobalTransform)>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut m: ResMut<Menus>,
) {
    // Not the page under it too.
    e.propagate(false);
    if let Some(a) = along(e.pointer.position, e.entity, &nodes, &windows) {
        m.bypass_change_detection().acts.push(a);
    }
}

fn drag_pane(
    e: On<PointerDrag>,
    ui: Res<UiScale>,
    mut panes: Query<(&mut ScrollPosition, &ComputedNode), With<Pane>>,
    mut m: ResMut<Menus>,
) {
    let m = m.bypass_change_detection();
    m.dragged += e.delta.length();
    // A finger drags the page. A mouse has a wheel.
    if let (true, Ok((mut at, node))) = (m.touched, panes.single_mut()) {
        at.y = (at.y - e.delta.y / ui.0).clamp(0.0, most(node));
    }
}

/// How far a pane goes, in the UI's pixels.
fn most(n: &ComputedNode) -> f32 {
    (n.content_size.y - n.size.y).max(0.0) * n.inverse_scale_factor()
}

pub(crate) fn build(
    mut commands: Commands,
    mut menus: ResMut<Menus>,
    skin: Res<MenuSkin>,
    ui: Res<UiScale>,
    windows: Query<&Window, With<PrimaryWindow>>,
    roots: Query<(Entity, &Root)>,
    buttons: Query<Entity, With<PauseButton>>,
    mut was: Local<Option<Built>>,
) {
    let size = windows.single().map_or(Vec2::new(1280.0, 720.0), |w| {
        Vec2::new(w.width(), w.height())
    }) / ui.0.max(0.01);
    let m = menus.bypass_change_detection();
    let now = Built {
        turn: m.turn,
        size: [size.x as i32, size.y as i32],
        skin: skin.clone(),
        button: m.touched && !m.is_open() && m.pause_with.is_some(),
    };
    if was.as_ref() == Some(&now) {
        return;
    }
    // The same page in another size doesn't slide in again.
    let same = was.as_ref().is_some_and(|w| w.turn == now.turn);
    let age = roots.iter().next().map_or(0.0, |r| r.1 .0);
    for e in roots.iter().map(|r| r.0).chain(&buttons) {
        commands.entity(e).despawn();
    }
    let f = (size.x / 440.0).min(size.y / 620.0).clamp(0.62, 1.25) * skin.scale;
    let make = Maker { skin: &skin, f };
    if now.button {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: make.px(12.0),
                    top: make.px(12.0),
                    width: make.px(46.0),
                    height: make.px(46.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    column_gap: make.px(5.0),
                    border_radius: make.round(23.0),
                    ..default()
                },
                skin.chip(false),
                GlobalZIndex(90),
                PauseButton,
            ))
            .observe(|_: On<PointerClick>, mut m: ResMut<Menus>| {
                m.bypass_change_detection().acts.push(Act::Pause);
            })
            .with_children(|b| {
                for _ in 0..2 {
                    b.spawn((
                        Node {
                            width: make.px(5.0),
                            height: make.px(17.0),
                            ..default()
                        },
                        BackgroundColor(skin.ink),
                        Pickable::IGNORE,
                    ));
                }
            });
    }
    if let Some(page) = m.pages.last() {
        let mut root = commands.spawn((
            Root(if same { age } else { 0.0 }),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(make.px(10.0), make.px(8.0)),
                ..make.column(if page.menu.title { 34.0 } else { 0.0 })
            },
            BackgroundColor(Color::srgba(0.01, 0.015, 0.03, page.menu.shade)),
            GlobalZIndex(100),
        ));
        root.observe(|_: On<PointerPress>, mut m: ResMut<Menus>| {
            m.bypass_change_detection().dragged = 0.0;
        });
        root.with_children(|root| {
            if page.menu.title {
                root.spawn((
                    make.column(6.0),
                    Slides,
                    UiTransform::default(),
                    Pickable::IGNORE,
                ))
                .with_children(|t| {
                    // As large as the name has room for.
                    let long = page.menu.heading.chars().count().max(6) as f32;
                    let big = (size.x * 0.86 / (long * 0.68) / f).min(76.0);
                    t.spawn((
                        make.words(&page.menu.heading, big, skin.ink, true),
                        TextLayout::justify(Justify::Center),
                        TextShadow {
                            offset: Vec2::new(0.0, (3.0 * f).round()),
                            color: Color::srgba(0.0, 0.0, 0.0, 0.7),
                        },
                    ));
                    t.spawn((
                        Node {
                            width: make.px(300.0),
                            height: make.px(15.0),
                            ..default()
                        },
                        Rule::gem().metal(skin.metal),
                        Pickable::IGNORE,
                    ));
                    if let Some(under) = &page.menu.under {
                        t.spawn((
                            make.words(under, 18.0, skin.ink, false),
                            TextLayout::justify(Justify::Center),
                            TextShadow {
                                offset: Vec2::new(0.0, 1.0),
                                color: Color::srgba(0.0, 0.0, 0.0, 0.8),
                            },
                        ));
                    }
                });
            }
            make.page(root, page, size);
        });
    }
    *was = Some(now);
}

/// A number as a player reads it.
fn number(v: f32, lo: f32, hi: f32) -> String {
    if lo == 0.0 && hi == 1.0 {
        return format!("{:.0}%", v * 100.0);
    }
    let span = hi - lo;
    if span >= 20.0 {
        format!("{v:.0}")
    } else if span >= 2.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// What they show, and where the focus is.
pub(crate) fn refresh(
    mut commands: Commands,
    time: Res<Time<Real>>,
    menus: Res<Menus>,
    settings: Res<Settings>,
    skin: Res<MenuSkin>,
    mut roots: Query<&mut Root>,
    mut slides: Query<&mut UiTransform, With<Slides>>,
    mut lanes: Query<(&Place, &mut Plate), (With<Lane>, Without<Shows>)>,
    buttons: Query<(Entity, &Place, Has<Lit>), (With<Plate>, Without<Lane>)>,
    mut words: Query<(&Shows, &mut Text, &mut TextColor)>,
    mut bars: Query<(&Shows, &mut Gauge)>,
    mut chips: Query<(&Shows, &mut Plate), Without<Lane>>,
) {
    let Some(page) = menus.pages.last() else {
        return;
    };
    for mut r in &mut roots {
        if r.0 < 1.0 {
            r.0 += time.delta_secs().min(0.05) / 0.16;
            // Up, and to its size, quick and then slow.
            let k = 1.0 - (1.0 - r.0.min(1.0)).powi(3);
            for mut t in &mut slides {
                t.translation = Val2::px(0.0, (1.0 - k) * 14.0);
                t.scale = Vec2::splat(0.965 + 0.035 * k);
            }
        }
    }
    for (row, mut plate) in &mut lanes {
        plate.set_if_neq(skin.row(row.0 == page.focus));
    }
    for (e, row, lit) in &buttons {
        // With a finger there is none till it is down.
        let here = row.0 == page.focus && !menus.touched;
        if here && !lit {
            commands.entity(e).insert(Lit);
        } else if !here && lit {
            commands.entity(e).remove::<Lit>();
        }
    }
    let of = |i: usize| page.menu.rows.get(i).map(|r| &r.what);
    let waits = |i: usize| menus.listening && page.focus == i;
    for (s, mut text, mut color) in &mut words {
        let Shows::Words(i) = *s else { continue };
        let now = match of(i) {
            Some(What::Slider { id, lo, hi }) => number(settings.number(id), *lo, *hi),
            Some(What::Toggle(id)) => (if settings.on(id) { "On" } else { "Off" }).into(),
            Some(What::Choice { id, of }) => of.get(settings.pick(id)).cloned().unwrap_or_default(),
            Some(What::Key(_)) if waits(i) => "Press a key".into(),
            Some(What::Key(id)) => key_name(settings.key(id)).into(),
            _ => continue,
        };
        if text.0 != now {
            text.0 = now;
        }
        let c = if waits(i) { WHITE } else { skin.ink };
        color.set_if_neq(TextColor(c));
    }
    for (s, mut g) in &mut bars {
        let Shows::Bar(i) = *s else { continue };
        if let Some(What::Slider { id, lo, hi }) = of(i) {
            let k = (settings.number(id) - lo) / (hi - lo);
            if g.value != k {
                g.value = k;
            }
        }
    }
    for (s, mut p) in &mut chips {
        let Shows::Chip(i) = *s else { continue };
        let on = match of(i) {
            Some(What::Toggle(id)) => settings.get(id) == Some(Value::On(true)),
            _ => waits(i),
        };
        p.set_if_neq(skin.chip(on));
    }
}

/// The wheel, and the focus kept in view.
pub(crate) fn scroll(
    menus: Res<Menus>,
    ui: Res<UiScale>,
    mut wheel: MessageReader<MouseWheel>,
    mut panes: Query<(&mut ScrollPosition, &ComputedNode, &UiGlobalTransform), With<Pane>>,
    rows: Query<(&Place, &ComputedNode, &UiGlobalTransform), With<Lane>>,
    mut rails: Query<&mut Node, (With<Rail>, Without<Thumb>)>,
    mut thumbs: Query<&mut Node, With<Thumb>>,
    mut seen: Local<Option<(u32, usize)>>,
) {
    let by: f32 = wheel
        .read()
        .map(|w| match w.unit {
            MouseScrollUnit::Line => w.y * 44.0,
            MouseScrollUnit::Pixel => w.y / ui.0,
        })
        .sum();
    let Ok((mut at, pane, p)) = panes.single_mut() else {
        return;
    };
    if by != 0.0 {
        at.y = (at.y - by).clamp(0.0, most(pane));
    }
    if let (Ok(mut rail), Ok(mut thumb)) = (rails.single_mut(), thumbs.single_mut()) {
        let (all, shown) = (pane.content_size.y.max(1.0), pane.size().y);
        let long = all > shown + 1.0 && shown > 0.0;
        let show = if long { Display::Flex } else { Display::None };
        if rail.display != show {
            rail.display = show;
        }
        let top = at.y / pane.inverse_scale_factor().max(1e-6) / all * 100.0;
        let (top, height) = (percent(top), percent(shown / all * 100.0));
        if long && (thumb.top != top || thumb.height != height) {
            (thumb.top, thumb.height) = (top, height);
        }
    }
    let Some(page) = menus.pages.last() else {
        return;
    };
    let now = Some((menus.turn, page.focus));
    // Not laid out yet.
    if *seen == now || pane.size().y <= 0.0 {
        return;
    }
    *seen = now;
    if !menus.keyed {
        return;
    }
    let Some((_, row, t)) = rows.iter().find(|r| r.0 .0 == page.focus) else {
        return;
    };
    let gap = |n: &ComputedNode, y: f32, side: f32| y + n.size().y * 0.5 * side;
    let over = gap(pane, p.translation.y, -1.0) - gap(row, t.translation.y, -1.0);
    let under = gap(row, t.translation.y, 1.0) - gap(pane, p.translation.y, 1.0);
    let by = if over > 0.0 {
        -over - 8.0
    } else if under > 0.0 {
        under + 8.0
    } else {
        // At the top, the heading over the first is shown too.
        return;
    };
    at.y = (at.y + by * pane.inverse_scale_factor()).clamp(0.0, most(pane));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_as_numbers() {
        assert_eq!(number(0.35, 0.0, 1.0), "35%");
        assert_eq!(number(72.4, 60.0, 110.0), "72");
        assert_eq!(number(1.25, 0.1, 3.0), "1.2");
        assert_eq!(number(0.25, 0.1, 0.9), "0.25");
    }
}
