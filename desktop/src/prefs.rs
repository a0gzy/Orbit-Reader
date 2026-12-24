//! Everything that a person can set, as one value for the whole program. It is a `Global` of gpui and lies in `program.json` under
//! "prefs", for all shelves of a data folder alike.
//!
//! ```ignore
//! prefs(cx).page.size                                                     // to read, wherever there is an `App`
//! change(cx, |prefs| prefs.theme.light = Light::Sea);                     // to set: it is on the disk half a second later
//! cx.observe_global::<Prefs>(|this, cx| this.recolour(cx)).detach();      // told after every change that changes something
//! ```
//! A field that this version does not know, or one with a value that it does not know, costs only itself.
use crate::model::Model;
use gpui::{App, BorrowAppContext as _, Entity, Global, WeakEntity};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::PathBuf, sync::LazyLock};

/// Its name among the things that are remembered.
const KEY: &str = "prefs";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub theme: Theme,
    pub page: Page,
    pub reading: Reading,
    pub cloud: CloudPrefs,
    pub books: Books,
    pub updates: UpdatePrefs,
}

impl Global for Prefs {}

/// `reference/THEMES.md`: the same names on the PC and on the phone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub day: Day,
    pub light: Light,
    /// The ground is black; only at night.
    pub black: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Day {
    #[default]
    Dark,
    Light,
    /// As Windows has it.
    System,
}

/// Whose colours the window has: those of the open book, or always the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Light {
    #[default]
    Book,
    Sea,
    Forest,
    Dusk,
    Lilac,
    Ember,
}

/// How the text of a book is set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    /// Family of the letters; empty is Spectral.
    pub face: String,
    /// In units of the sketch.
    pub size: f32,
    /// From line to line, as a share of the size.
    pub line: f32,
    pub width: Width,
    /// Between paragraphs, in lines.
    pub space: f32,
    pub indent: bool,
    pub justify: bool,
    pub hyphens: bool,
    pub columns: Columns,
    pub turn: Turn,
    pub paper: Paper,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            face: String::new(),
            size: 19.,
            line: 33. / 19.,
            width: Width::Normal,
            space: 0.,
            indent: true,
            justify: true,
            hyphens: true,
            columns: Columns::Auto,
            turn: Turn::Slide,
            paper: Paper::Window,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Width {
    Narrow,
    #[default]
    Normal,
    Wide,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Columns {
    /// Two pages beside each other where there is room for them.
    #[default]
    Auto,
    One,
    Two,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Turn {
    #[default]
    Slide,
    Fade,
    /// The next page is there at once.
    Still,
}

/// The paper of the page. Its colours are in `look/reader/paper.rs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paper {
    /// As the window has it: its night, or light paper by day.
    #[default]
    Window,
    Night,
    Dusk,
    Day,
    Warm,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reading {
    /// Seconds without the mouse until only the page stays; 0: only by hand.
    pub alone_after: u32,
    /// A newer place from another device is asked about, not just taken.
    pub ask_places: bool,
}

impl Default for Reading {
    fn default() -> Self {
        Self { alone_after: 3, ask_places: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudPrefs {
    /// The key of the app at Dropbox; empty while there is none.
    pub app_key: String,
    /// The folder there.
    pub root: String,
    /// Places are exchanged with Moon+ Reader too.
    pub moon: bool,
    /// Rounds by themselves, not only when somebody asks for one.
    pub auto: bool,
    /// A stand-in for Dropbox on this computer, for tests: "http://127.0.0.1:8765".
    pub test_server: Option<String>,
}

impl Default for CloudPrefs {
    fn default() -> Self {
        Self { app_key: String::new(), root: "/Apps/Books".to_owned(), moon: true, auto: true, test_server: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Books {
    /// None: `Documents/Orbit Reader/Books`, see `start::books_folder`.
    pub folder: Option<PathBuf>,
    /// What comes from Dropbox is laid there too.
    pub keep_files: bool,
}

impl Default for Books {
    fn default() -> Self {
        Self { folder: None, keep_files: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatePrefs {
    /// Looks for a new version by itself.
    pub check: bool,
    /// The version that somebody does not want.
    pub skipped: String,
    /// Seconds since 1970.
    pub checked_at: u64,
    /// What was found then: a version that was newer. The next start knows it without asking anybody.
    pub known: Option<NewVersion>,
    /// When somebody said "later".
    pub later_at: u64,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self { check: true, skipped: String::new(), checked_at: 0, known: None, later_at: 0 }
    }
}

/// A release of the program, see `updates`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewVersion {
    pub version: String,
    /// Its page on GitHub, and what is written there.
    pub url: String,
    pub notes: String,
}

/// Who writes them down.
struct Keeper(WeakEntity<Model>);

impl Global for Keeper {}

/// Everything that can be read of what was kept.
fn read(kept: &Value) -> Prefs {
    let Ok(mut known) = serde_json::to_value(Prefs::default()) else { return Prefs::default() };
    for (part, fields) in kept.as_object().into_iter().flatten() {
        for (name, value) in fields.as_object().into_iter().flatten() {
            let mut with = known.clone();
            with[part][name] = value.clone();
            if serde_json::from_value::<Prefs>(with.clone()).is_ok() {
                known = with;
            }
        }
    }
    serde_json::from_value(known).unwrap_or_default()
}

/// Those of a data folder, for somebody who needs them before there is a model.
pub fn recall(data: &std::path::Path) -> Prefs {
    crate::model::recall::<Value>(data, KEY).as_ref().map(read).unwrap_or_default()
}

/// Whether they have come to the disk like that.
pub fn is_written(data: &std::path::Path, is: impl FnOnce(&Prefs) -> bool) -> bool {
    crate::model::is_written(data, KEY, |kept: Value| is(&read(&kept)))
}

/// Once, before the first screen is made: takes them from the model, which keeps them from now on.
pub fn load(model: &Entity<Model>, cx: &mut App) {
    let kept: Option<Value> = model.read(cx).recall(KEY);
    cx.set_global(Keeper(model.downgrade()));
    cx.set_global(kept.as_ref().map(read).unwrap_or_default());
}

/// As they are now; the usual ones in a program that has not loaded any.
pub fn prefs(cx: &App) -> &Prefs {
    static USUAL: LazyLock<Prefs> = LazyLock::new(Prefs::default);
    cx.try_global::<Prefs>().unwrap_or(&USUAL)
}

pub fn change(cx: &mut App, change: impl FnOnce(&mut Prefs)) {
    let mut new = prefs(cx).clone();
    change(&mut new);
    if new == *prefs(cx) {
        return;
    }
    if let Some(model) = cx.try_global::<Keeper>().and_then(|keeper| keeper.0.upgrade()) {
        // The keeper of the shelf writes it when nothing more has come for a while.
        model.update(cx, |model, _| model.remember(KEY, &new));
    }
    if cx.has_global::<Prefs>() { cx.update_global::<Prefs, _>(|prefs, _| *prefs = new) } else { cx.set_global(new) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{check, headless};
    use serde_json::json;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn they_come_back_and_names_are_those_of_the_themes() {
        let mut prefs = Prefs { theme: Theme { day: Day::System, light: Light::Lilac, black: true }, ..Prefs::default() };
        prefs.page.columns = Columns::One;
        prefs.books.folder = Some("D:/Books".into());
        let kept = serde_json::to_value(&prefs).unwrap();
        assert_eq!(kept["theme"], json!({"day": "system", "light": "lilac", "black": true}));
        assert_eq!(read(&kept), prefs);
        assert_eq!(read(&json!({})), Prefs::default());
        // Whoever has chosen a paper keeps it; the others read on that of the window.
        let paper = |kept: serde_json::Value| read(&kept).page.paper;
        assert_eq!((paper(json!({"page": {"size": 21.0}})), paper(json!({"page": {"paper": "night"}}))), (Paper::Window, Paper::Night));
    }

    #[test]
    fn a_later_or_a_broken_value_costs_only_itself() {
        let kept = json!({
            "theme": {"light": "aurora", "day": "light"},
            "page": {"size": "large", "line": 1.5, "shadow": 3},
            "reading": 7,
            "voice": {"speed": 2},
        });
        let found = read(&kept);
        assert_eq!((found.theme.day, found.theme.light), (Day::Light, Light::Book));
        assert_eq!((found.page.size, found.page.line), (19., 1.5));
        assert_eq!(found.reading, Reading::default());
        assert_eq!(read(&json!([1, 2])), Prefs::default());
    }

    #[test]
    fn a_change_is_told_once_and_is_there_after_a_restart() {
        let folder = std::env::temp_dir().join(format!("orbit-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let place = folder.clone();
        headless(async move |cx| {
            let model = cx.update(|cx| crate::samples::model(&place, cx));
            cx.update(|cx| load(&model, cx));
            let told = Rc::new(Cell::new(0));
            let count = told.clone();
            cx.update(|cx| cx.observe_global::<Prefs>(move |_| count.set(count.get() + 1)).detach());
            cx.update(|cx| change(cx, |prefs| prefs.page.size = 24.));
            // The same once more is no change.
            cx.update(|cx| change(cx, |prefs| prefs.page.size = 24.));
            check!(told.get() == 1, "told {} times", told.get());
            check!(cx.update(|cx| prefs(cx).page.size) == 24., "another size");
            // However busy the disk is.
            cx.update(|cx| model.read(cx).library().flush());
            let again: Option<Value> = crate::model::recall(&place, KEY);
            check!(again.as_ref().map(read).unwrap_or_default().page.size == 24., "not on the disk: {again:?}");
            Ok(())
        });
        let _ = std::fs::remove_dir_all(folder);
    }
}
