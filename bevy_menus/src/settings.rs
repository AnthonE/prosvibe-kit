//! What the player has chosen, and where it is kept.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;

use crate::keys;

/// One setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Number(f32),
    On(bool),
    /// Which of a choice's names, from 0.
    Pick(usize),
    Key(KeyCode),
}

impl From<f32> for Value {
    fn from(v: f32) -> Self {
        Self::Number(v)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Self::On(v)
    }
}
impl From<usize> for Value {
    fn from(v: usize) -> Self {
        Self::Pick(v)
    }
}
impl From<KeyCode> for Value {
    fn from(v: KeyCode) -> Self {
        Self::Key(v)
    }
}

/// A setting's first value, and what it may be.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Def {
    Number { first: f32, lo: f32, hi: f32 },
    On(bool),
    Pick { first: usize, of: usize },
    Key(KeyCode),
}

impl Def {
    fn first(&self) -> Value {
        match *self {
            Def::Number { first, lo, hi } => Value::Number(first.clamp(lo, hi)),
            Def::On(v) => Value::On(v),
            Def::Pick { first, of } => Value::Pick(first.min(of.saturating_sub(1))),
            Def::Key(k) => Value::Key(k),
        }
    }

    /// `v` if it is one of these, put within its bounds.
    fn fit(&self, v: Value) -> Option<Value> {
        match (self, v) {
            (Def::Number { lo, hi, .. }, Value::Number(n)) if n.is_finite() => {
                Some(Value::Number(n.clamp(*lo, *hi)))
            }
            (Def::On(_), Value::On(_)) => Some(v),
            (Def::Pick { of, .. }, Value::Pick(n)) if n < *of => Some(v),
            (Def::Key(_), Value::Key(k)) if keys::known(k) => Some(v),
            _ => None,
        }
    }

    fn parse(&self, s: &str) -> Option<Value> {
        let v = match self {
            Def::Number { .. } => Value::Number(s.parse().ok()?),
            Def::On(_) => Value::On(s.parse().ok()?),
            Def::Pick { .. } => Value::Pick(s.parse().ok()?),
            Def::Key(_) => Value::Key(keys::parse(s)?),
        };
        self.fit(v)
    }
}

fn write(v: Value) -> String {
    match v {
        Value::Number(n) => format!("{n}"),
        Value::On(b) => format!("{b}"),
        Value::Pick(n) => format!("{n}"),
        Value::Key(k) => keys::token(k).into(),
    }
}

/// What the player has chosen, by the name you gave each in your menus:
/// `settings.number("volume")`. Kept between runs, in a file or in the browser.
///
/// `settings.is_changed()` is true in the frame after one moves, and in the
/// first, so one system under `resource_changed::<Settings>` can put them all to
/// work.
#[derive(Resource, Default, Debug)]
pub struct Settings {
    values: BTreeMap<String, Value>,
    defs: BTreeMap<String, Def>,
    /// What was kept, as text. What this build doesn't know is kept still.
    kept: BTreeMap<String, String>,
    place: Option<Place>,
    /// Seconds since something changed that is not kept yet.
    unsaved: Option<f32>,
    told: std::sync::Mutex<BTreeSet<String>>,
}

impl Settings {
    /// Kept under `name`.
    pub(crate) fn of(name: &str) -> Self {
        let place = Place::of(name);
        let text = place.as_ref().and_then(Place::read).unwrap_or_default();
        Self {
            kept: parse(&text),
            place,
            ..default()
        }
    }

    pub(crate) fn define(&mut self, id: &str, def: Def) {
        if let Some(was) = self.defs.get(id) {
            if *was != def {
                warn!("the setting {id:?} is in two menus and not the same in both");
            }
            return;
        }
        let v = self
            .kept
            .get(id)
            .and_then(|s| def.parse(s))
            .unwrap_or_else(|| def.first());
        self.values.insert(id.into(), v);
        self.defs.insert(id.into(), def);
    }

    pub fn get(&self, id: &str) -> Option<Value> {
        self.values.get(id).copied()
    }

    fn missing(&self, id: &str, what: &str) {
        let mut told = self.told.lock().unwrap_or_else(|e| e.into_inner());
        if told.insert(id.into()) {
            warn!("no menu has a {what} called {id:?}");
        }
    }

    /// A slider's. 0 if no menu has it.
    pub fn number(&self, id: &str) -> f32 {
        match self.get(id) {
            Some(Value::Number(v)) => v,
            _ => {
                self.missing(id, "slider");
                0.0
            }
        }
    }

    /// A toggle's. Off if no menu has it.
    pub fn on(&self, id: &str) -> bool {
        match self.get(id) {
            Some(Value::On(v)) => v,
            _ => {
                self.missing(id, "toggle");
                false
            }
        }
    }

    /// Which of a choice's names, from 0.
    pub fn pick(&self, id: &str) -> usize {
        match self.get(id) {
            Some(Value::Pick(v)) => v,
            _ => {
                self.missing(id, "choice");
                0
            }
        }
    }

    /// A key's. One that is never pressed if no menu has it.
    pub fn key(&self, id: &str) -> KeyCode {
        match self.get(id) {
            Some(Value::Key(v)) => v,
            _ => {
                self.missing(id, "key");
                KeyCode::F35
            }
        }
    }

    /// Change one from the game. One that isn't in a menu, or can't be that, is
    /// left. A key taken from another setting leaves that one the old key.
    pub fn set(&mut self, id: &str, to: impl Into<Value>) -> bool {
        let Some(to) = self.defs.get(id).and_then(|d| d.fit(to.into())) else {
            return false;
        };
        let was = self.values.insert(id.into(), to);
        if was == Some(to) {
            return false;
        }
        if let (Value::Key(_), Some(was)) = (to, was) {
            for (other, v) in &mut self.values {
                if other != id && *v == to {
                    *v = was;
                }
            }
        }
        self.unsaved = Some(0.0);
        true
    }

    /// All of them as they first were.
    pub fn reset(&mut self) {
        for (id, d) in &self.defs {
            self.values.insert(id.clone(), d.first());
        }
        self.unsaved = Some(0.0);
    }

    pub(crate) fn ids(&self) -> Vec<(String, Value)> {
        self.values.iter().map(|(k, v)| (k.clone(), *v)).collect()
    }

    fn text(&self) -> String {
        let mut all = self.kept.clone();
        for (id, v) in &self.values {
            all.insert(id.clone(), write(*v));
        }
        all.iter().map(|(k, v)| format!("{k} = {v}\n")).collect()
    }

    fn save(&mut self) {
        self.unsaved = None;
        let text = self.text();
        if let Some(Err(e)) = self.place.as_ref().map(|p| p.write(&text)) {
            warn!("the settings were not kept: {e}");
            // Once is enough.
            self.place = None;
        }
    }
}

fn parse(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

/// Kept a moment after the last change, so that a slider's drag is one write.
pub(crate) fn keep(
    time: Res<Time<Real>>,
    mut settings: ResMut<Settings>,
    mut exits: MessageReader<AppExit>,
) {
    let leaving = exits.read().count() > 0;
    let s = settings.bypass_change_detection();
    if let Some(t) = &mut s.unsaved {
        *t += time.delta_secs();
        // A browser's tab can go at any moment.
        if leaving || *t > 0.3 || cfg!(target_arch = "wasm32") {
            s.save();
        }
    }
}

/// Where they are kept.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    File(std::path::PathBuf),
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Browser(String),
}

impl Place {
    fn of(name: &str) -> Option<Self> {
        let name: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let name = name.trim_matches('.').to_string();
        if name.is_empty() {
            return None;
        }
        #[cfg(target_arch = "wasm32")]
        return Some(Self::Browser(format!("{name}.settings")));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let var = |k| {
                std::env::var_os(k)
                    .filter(|v| !v.is_empty())
                    .map(std::path::PathBuf::from)
            };
            let base = if cfg!(target_os = "windows") {
                var("APPDATA")
            } else if cfg!(target_os = "macos") {
                var("HOME").map(|h| h.join("Library/Application Support"))
            } else {
                var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
            }?;
            Some(Self::File(base.join(name).join("settings.txt")))
        }
    }

    fn read(&self) -> Option<String> {
        match self {
            Self::File(p) => std::fs::read_to_string(p).ok(),
            Self::Browser(_k) => {
                #[cfg(target_arch = "wasm32")]
                return storage()?.get_item(_k).ok()?;
                #[cfg(not(target_arch = "wasm32"))]
                None
            }
        }
    }

    fn write(&self, _text: &str) -> Result<(), String> {
        match self {
            // Beside it and then over it, so that it is never half written.
            Self::File(p) => {
                let new = p.with_extension(format!("{}.new", std::process::id()));
                p.parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(&new, _text))
                    .and_then(|()| std::fs::rename(&new, p))
                    .map_err(|e| format!("{}: {e}", p.display()))
            }
            Self::Browser(_k) => {
                #[cfg(target_arch = "wasm32")]
                return storage()
                    .and_then(|s| s.set_item(_k, _text).ok())
                    .ok_or_else(|| "this browser keeps nothing for this page".into());
                #[cfg(not(target_arch = "wasm32"))]
                Ok(())
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(kept: &str) -> Settings {
        let mut s = Settings {
            kept: parse(kept),
            ..default()
        };
        s.define(
            "volume",
            Def::Number {
                first: 0.8,
                lo: 0.0,
                hi: 1.0,
            },
        );
        s.define("shake", Def::On(true));
        s.define("look", Def::Pick { first: 1, of: 3 });
        s.define("jump", Def::Key(KeyCode::Space));
        s.define("duck", Def::Key(KeyCode::KeyC));
        s
    }

    #[test]
    fn it_comes_back_as_it_was_kept() {
        let mut s = some("");
        assert_eq!(s.number("volume"), 0.8);
        assert!(s.set("volume", 0.35) && s.set("shake", false) && s.set("look", 2));
        assert!(s.set("jump", KeyCode::KeyJ));
        let s = some(&s.text());
        assert_eq!(s.number("volume"), 0.35);
        assert!(!s.on("shake"));
        assert_eq!(s.pick("look"), 2);
        assert_eq!(s.key("jump"), KeyCode::KeyJ);
    }

    #[test]
    fn nonsense_is_the_first_value_and_strangers_are_kept() {
        let s = some(
            "volume = loud\nlook = 9\njump = Enormous\nshake=maybe\nlater = 7\n# a = b\n=\nvolume",
        );
        assert_eq!(s.number("volume"), 0.8);
        assert_eq!(s.pick("look"), 1);
        assert_eq!(s.key("jump"), KeyCode::Space);
        assert!(s.on("shake"));
        assert!(s.text().contains("later = 7\n"));
        assert_eq!(some("volume = 40").number("volume"), 1.0);
        assert_eq!(some("volume = NaN").number("volume"), 0.8);
    }

    #[test]
    fn what_it_cannot_be_is_left() {
        let mut s = some("");
        assert!(!s.set("volume", true));
        assert!(!s.set("nothing", 1.0));
        assert!(!s.set("look", 3));
        assert!(!s.set("volume", 0.8), "no change");
        assert!(s.set("volume", 9.0));
        assert_eq!(s.number("volume"), 1.0);
        assert_eq!(s.number("nothing"), 0.0);
        s.reset();
        assert_eq!(s.number("volume"), 0.8);
    }

    #[test]
    fn two_things_never_share_a_key() {
        let mut s = some("");
        s.set("duck", KeyCode::Space);
        assert_eq!(s.key("duck"), KeyCode::Space);
        assert_eq!(s.key("jump"), KeyCode::KeyC);
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn a_file_is_written_whole() {
        let dir = std::env::temp_dir().join(format!("bevy_menus-{}", std::process::id()));
        let p = Place::File(dir.join("a").join("settings.txt"));
        assert_eq!(p.read(), None);
        p.write("a = 1\n").unwrap();
        p.write("a = 2\n").unwrap();
        assert_eq!(p.read().as_deref(), Some("a = 2\n"));
        assert_eq!(std::fs::read_dir(dir.join("a")).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
