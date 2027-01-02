//! Title, pause and settings menus for Bevy, in a few lines. They work with a
//! mouse, keys, a pad and a finger, what the player sets is kept, and keys can
//! be changed.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_menus::{Menu, MenuPlugin, MenuPressed, Settings};
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((
//!             DefaultPlugins,
//!             MenuPlugin::new("my-game")
//!                 .menu(
//!                     "title",
//!                     Menu::title("My Game")
//!                         .close("Play", "play")
//!                         .open("Settings", "settings")
//!                         .quit("Quit"),
//!                 )
//!                 .menu(
//!                     "pause",
//!                     Menu::new("Paused")
//!                         .pauses()
//!                         .close("Resume", "resume")
//!                         .open("Settings", "settings"),
//!                 )
//!                 .menu(
//!                     "settings",
//!                     Menu::new("Settings")
//!                         .slider("Volume", "volume", 0.0..=1.0, 0.8)
//!                         .toggle("Camera shake", "shake", true)
//!                         .key("Jump", "jump", KeyCode::Space),
//!                 )
//!                 .start("title")
//!                 .pause("pause"),
//!         ))
//!         .add_systems(Startup, |mut commands: Commands| {
//!             commands.spawn(Camera2d);
//!         })
//!         .add_systems(Update, (pressed, jump))
//!         .run();
//! }
//!
//! fn pressed(mut presses: MessageReader<MenuPressed>) {
//!     for p in presses.read() {
//!         if p.id == "play" {
//!             info!("here we go");
//!         }
//!     }
//! }
//!
//! fn jump(keys: Res<ButtonInput<KeyCode>>, settings: Res<Settings>) {
//!     if keys.just_pressed(settings.key("jump")) {
//!         info!("hop, at {}", settings.number("volume"));
//!     }
//! }
//! ```

mod draw;
mod drive;
mod keys;
mod settings;
mod skin;

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::ui::UiSystems;
use bevy_plates::PlatesPlugin;

pub use keys::key_name;
pub use settings::{Settings, Value};
pub use skin::MenuSkin;

use settings::Def;

/// One thing on a menu.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    /// Says it was pressed, and closes the menus or not.
    Button {
        id: String,
        close: bool,
    },
    Open(String),
    Back,
    Quit,
    /// Asks first.
    Ask {
        id: String,
        question: String,
    },
    Reset,
    Slider {
        id: String,
        lo: f32,
        hi: f32,
    },
    Toggle(String),
    Choice {
        id: String,
        of: Vec<String>,
    },
    Key(String),
    Label,
    Text,
}

impl What {
    fn takes_focus(&self) -> bool {
        !matches!(self, Self::Label | Self::Text)
    }

    fn is_button(&self) -> bool {
        matches!(
            self,
            Self::Button { .. }
                | Self::Open(_)
                | Self::Back
                | Self::Quit
                | Self::Ask { .. }
                | Self::Reset
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub label: String,
    pub note: Option<String>,
    pub what: What,
}

/// A menu: what is on it, from the top down.
///
/// The `id`s are yours: a button's comes back in [`MenuPressed`], a setting's is
/// its name in [`Settings`].
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub(crate) heading: String,
    pub(crate) under: Option<String>,
    pub(crate) rows: Vec<Row>,
    /// The game's own, big and with no panel, that Esc doesn't leave.
    pub(crate) title: bool,
    pub(crate) pauses: bool,
    pub(crate) shade: f32,
    defs: Vec<(String, Def)>,
}

impl Menu {
    /// On a panel. One opened from another has a way back by itself.
    pub fn new(heading: impl Into<String>) -> Self {
        Self {
            heading: heading.into(),
            under: None,
            rows: vec![],
            title: false,
            pauses: false,
            shade: 0.55,
            defs: vec![],
        }
    }

    /// The game's title screen: its name in large, its buttons under it, and
    /// what is behind it in view.
    pub fn title(name: impl Into<String>) -> Self {
        Self {
            title: true,
            shade: 0.25,
            ..Self::new(name)
        }
    }

    /// A line under the heading.
    pub fn under(mut self, text: impl Into<String>) -> Self {
        self.under = Some(text.into());
        self
    }

    /// Stop the game's clock (`Time`) while it is up.
    pub fn pauses(mut self) -> Self {
        self.pauses = true;
        self
    }

    /// How much darker it makes what is behind it, 0 to 1.
    pub fn shade(mut self, shade: f32) -> Self {
        self.shade = shade.clamp(0.0, 1.0);
        self
    }

    fn row(mut self, label: impl Into<String>, what: What) -> Self {
        self.rows.push(Row {
            label: label.into(),
            note: None,
            what,
        });
        self
    }

    /// A button: it writes a [`MenuPressed`], and the menu stays.
    pub fn button(self, label: impl Into<String>, id: impl Into<String>) -> Self {
        self.row(
            label,
            What::Button {
                id: id.into(),
                close: false,
            },
        )
    }

    /// A button that closes the menus: Play, Resume.
    pub fn close(self, label: impl Into<String>, id: impl Into<String>) -> Self {
        self.row(
            label,
            What::Button {
                id: id.into(),
                close: true,
            },
        )
    }

    /// A button that opens another menu.
    pub fn open(self, label: impl Into<String>, menu: impl Into<String>) -> Self {
        self.row(label, What::Open(menu.into()))
    }

    /// A button that asks `question` first, yes or no, and only then writes a
    /// [`MenuPressed`]: Leave, Delete.
    pub fn ask(
        self,
        label: impl Into<String>,
        id: impl Into<String>,
        question: impl Into<String>,
    ) -> Self {
        self.row(
            label,
            What::Ask {
                id: id.into(),
                question: question.into(),
            },
        )
    }

    /// Back to the menu this was opened from. There is one without asking: this
    /// is to say where, and what it is called.
    pub fn back(self, label: impl Into<String>) -> Self {
        self.row(label, What::Back)
    }

    /// Leaves the game. In a browser there is nowhere to go, so it isn't there.
    pub fn quit(self, label: impl Into<String>) -> Self {
        if cfg!(target_arch = "wasm32") {
            return self;
        }
        self.row(label, What::Quit)
    }

    /// Puts every setting back as it first was, after asking.
    pub fn reset(self, label: impl Into<String>) -> Self {
        self.row(label, What::Reset)
    }

    /// A number: [`Settings::number`]. From 0 to 1 it is shown as a percentage.
    pub fn slider(
        mut self,
        label: impl Into<String>,
        id: impl Into<String>,
        range: RangeInclusive<f32>,
        first: f32,
    ) -> Self {
        let id = id.into();
        let (lo, hi) = (*range.start(), *range.end());
        assert!(lo < hi, "the slider {id:?} has nowhere to go");
        self.defs.push((id.clone(), Def::Number { first, lo, hi }));
        self.row(label, What::Slider { id, lo, hi })
    }

    /// On or off: [`Settings::on`].
    pub fn toggle(mut self, label: impl Into<String>, id: impl Into<String>, first: bool) -> Self {
        let id = id.into();
        self.defs.push((id.clone(), Def::On(first)));
        self.row(label, What::Toggle(id))
    }

    /// One of a few: [`Settings::pick`] is which, from 0.
    pub fn choice<S: Into<String>>(
        mut self,
        label: impl Into<String>,
        id: impl Into<String>,
        of: impl IntoIterator<Item = S>,
        first: usize,
    ) -> Self {
        let id = id.into();
        let of: Vec<String> = of.into_iter().map(Into::into).collect();
        assert!(!of.is_empty(), "the choice {id:?} has nothing to choose");
        self.defs.push((
            id.clone(),
            Def::Pick {
                first,
                of: of.len(),
            },
        ));
        self.row(label, What::Choice { id, of })
    }

    /// A key the player can change: [`Settings::key`]. One taken from another
    /// swaps the two.
    pub fn key(mut self, label: impl Into<String>, id: impl Into<String>, first: KeyCode) -> Self {
        let id = id.into();
        self.defs.push((id.clone(), Def::Key(first)));
        self.row(label, What::Key(id))
    }

    /// A heading over the rows that follow.
    pub fn label(self, text: impl Into<String>) -> Self {
        self.row(text, What::Label)
    }

    /// Words: how to play, who made it.
    pub fn text(self, text: impl Into<String>) -> Self {
        self.row(text, What::Text)
    }

    /// A small line under the last row's name.
    pub fn note(mut self, text: impl Into<String>) -> Self {
        if let Some(r) = self.rows.last_mut() {
            r.note = Some(text.into());
        }
        self
    }

    /// Where its last buttons start, if they follow settings: they stay in view
    /// under what scrolls.
    pub(crate) fn foot(&self) -> usize {
        let last = self.rows.iter().rposition(|r| !r.what.is_button());
        match last {
            Some(i) => i + 1,
            None => 0,
        }
    }
}

/// A button was pressed: the `id` you gave it.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct MenuPressed {
    pub id: String,
}

/// Something moved in a menu: for a sound.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuBeat {
    /// The focus went to another row.
    Moved,
    Pressed,
    /// A setting changed.
    Changed,
    Opened,
    Back,
}

/// A menu that is up.
#[derive(Clone, Debug)]
pub(crate) struct Page {
    pub name: String,
    pub menu: Menu,
    pub focus: usize,
    /// What its first button stands for, when it only asks.
    pub yes: Option<What>,
}

/// What a pointer did to a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Act {
    Focus(usize),
    Press(usize),
    Adjust(usize, i32),
    /// A slider, put this far along.
    Slide(usize, f32),
    Pause,
}

/// The menus, and which is up.
#[derive(Resource, Debug, Default)]
pub struct Menus {
    all: BTreeMap<String, Menu>,
    pub(crate) pages: Vec<Page>,
    pub(crate) acts: Vec<Act>,
    /// Another page is up than was.
    pub(crate) turn: u32,
    /// Waiting for a key to be pressed.
    pub(crate) listening: bool,
    pub(crate) pause_with: Option<String>,
    pub(crate) takes_mouse: bool,
    /// A finger was the last thing used.
    pub(crate) touched: bool,
    /// How far a finger has gone since it came down.
    pub(crate) dragged: f32,
    /// The focus went by keys or a pad: keep it in view.
    pub(crate) keyed: bool,
    pub(crate) beats: Vec<MenuBeat>,
}

impl Menus {
    /// Show a menu, over the one that is up.
    pub fn open(&mut self, name: &str) {
        let Some(menu) = self.all.get(name) else {
            warn!("there is no menu called {name:?}");
            return;
        };
        let mut menu = menu.clone();
        // A way out, if it has none of its own.
        let ways = |r: &Row| matches!(r.what, What::Back | What::Button { close: true, .. });
        if !menu.title && !menu.rows.iter().any(ways) {
            menu = menu.back(if self.pages.is_empty() {
                "Close"
            } else {
                "Back"
            });
        }
        self.show(name.into(), menu, None);
    }

    pub(crate) fn show(&mut self, name: String, menu: Menu, yes: Option<What>) {
        let focus = match yes {
            // No is the safe one.
            Some(_) => menu.rows.len() - 1,
            None => menu
                .rows
                .iter()
                .position(|r| r.what.takes_focus())
                .unwrap_or(0),
        };
        self.pages.push(Page {
            name,
            menu,
            focus,
            yes,
        });
        self.turned();
        self.beats.push(MenuBeat::Opened);
    }

    fn turned(&mut self) {
        self.turn = self.turn.wrapping_add(1);
        self.listening = false;
        self.acts.clear();
    }

    /// To the one under it, or to the game. A title screen stays.
    pub fn back(&mut self) {
        if self.pages.len() == 1 && self.pages[0].menu.title {
            return;
        }
        if self.pages.pop().is_some() {
            self.turned();
            self.beats.push(MenuBeat::Back);
        }
    }

    /// All of them, back to the game.
    pub fn close(&mut self) {
        if !self.pages.is_empty() {
            self.pages.clear();
            self.turned();
        }
    }

    /// A finger was the last thing used, and not a mouse or keys: for a button that
    /// only a phone needs.
    pub fn touched(&self) -> bool {
        self.touched
    }

    pub fn is_open(&self) -> bool {
        !self.pages.is_empty()
    }

    /// The name of the one that is up.
    pub fn current(&self) -> Option<&str> {
        self.pages.last().map(|p| p.name.as_str())
    }

    /// Add one, or put another in its place for the next time it opens.
    pub fn add(&mut self, name: impl Into<String>, menu: Menu, settings: &mut Settings) {
        for (id, def) in &menu.defs {
            settings.define(id, def.clone());
        }
        self.all.insert(name.into(), menu);
    }
}

/// Runs the menus you give it.
pub struct MenuPlugin {
    name: String,
    menus: Vec<(String, Menu)>,
    start: Option<String>,
    pause: Option<String>,
    takes_mouse: bool,
    skin: MenuSkin,
}

impl MenuPlugin {
    /// The settings are kept under `game`: a name of your own, so that it isn't
    /// another's. Under "" they are not kept.
    pub fn new(game: impl Into<String>) -> Self {
        Self {
            name: game.into(),
            menus: vec![],
            start: None,
            pause: None,
            takes_mouse: false,
            skin: MenuSkin::default(),
        }
    }

    pub fn menu(mut self, name: impl Into<String>, menu: Menu) -> Self {
        self.menus.push((name.into(), menu));
        self
    }

    /// The one that is up when the game starts.
    pub fn start(mut self, name: impl Into<String>) -> Self {
        self.start = Some(name.into());
        self
    }

    /// The one that Esc and a pad's Start open. On a touchscreen there is a
    /// button for it.
    pub fn pause(mut self, name: impl Into<String>) -> Self {
        self.pause = Some(name.into());
        self
    }

    /// Lock the mouse to the game whenever no menu is up: for a first-person
    /// game.
    pub fn takes_mouse(mut self) -> Self {
        self.takes_mouse = true;
        self
    }

    pub fn skin(mut self, skin: MenuSkin) -> Self {
        self.skin = skin;
        self
    }
}

/// When it all happens: the input in `PreUpdate`, the drawing in `PostUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuSystems;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<PlatesPlugin>() {
            app.add_plugins(PlatesPlugin);
        }
        let mut settings = Settings::of(&self.name);
        let mut menus = Menus {
            pause_with: self.pause.clone(),
            takes_mouse: self.takes_mouse,
            ..default()
        };
        for (name, menu) in &self.menus {
            menus.add(name.clone(), menu.clone(), &mut settings);
        }
        if let Some(name) = &self.start {
            menus.open(name);
            menus.beats.clear();
        }
        app.insert_resource(settings)
            .insert_resource(menus)
            .insert_resource(self.skin.clone())
            .add_message::<MenuPressed>()
            .add_message::<MenuBeat>()
            .add_systems(
                PreUpdate,
                drive::drive.in_set(MenuSystems).after(InputSystems),
            )
            .add_systems(
                PostUpdate,
                (draw::build, draw::refresh, draw::scroll)
                    .chain()
                    .in_set(MenuSystems)
                    .before(UiSystems::Prepare),
            )
            .add_systems(Last, settings::keep);
    }

    fn is_unique(&self) -> bool {
        true
    }
}
