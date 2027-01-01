//! Everything that a person can set, as one value for the whole program. It is a `Global` of gpui and lies in `program.json` under
//! "prefs", for all shelves of a data folder alike.
//!
//! ```ignore
//! prefs(cx).page.size                                                     // to read, wherever there is an `App`
//! change(cx, |prefs| prefs.theme.light = Light::Sea);                     // to set: it is on the disk half a second later
//! cx.observe_global::<Prefs>(|this, cx| this.recolour(cx)).detach();      // told after every change that changes something
//! ```
//! A field that this version does not know, or one with a value that it does not know, costs only itself.
use crate::{
    model::Model,
    start,
    ui::{
        text::{self, Language},
        win32,
    },
};
use gpui::{App, BorrowAppContext as _, Entity, Global, WeakEntity};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::PathBuf, sync::LazyLock};

/// Its name among the things that are remembered.
const KEY: &str = "prefs";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// None: nobody has chosen one, and the library is older than the choice. Then the program goes on in Russian, which was its only language.
    pub language: Option<Tongue>,
    pub theme: Theme,
    pub page: Page,
    pub reading: Reading,
    pub cloud: CloudPrefs,
    pub books: Books,
    pub updates: UpdatePrefs,
}

impl Global for Prefs {}

/// In which language the program speaks: "system" or the name of one, "de".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Tongue {
    /// As Windows does.
    System,
    Own(Language),
}

const AS_WINDOWS: &str = "system";

impl From<Tongue> for String {
    fn from(tongue: Tongue) -> Self {
        match tongue {
            Tongue::System => AS_WINDOWS.to_owned(),
            Tongue::Own(language) => language.code().to_owned(),
        }
    }
}

impl TryFrom<String> for Tongue {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        match Language::by_code(&name) {
            Some(language) => Ok(Self::Own(language)),
            None if name == AS_WINDOWS => Ok(Self::System),
            None => Err(format!("no language {name}")),
        }
    }
}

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
    Moon,
    Pearl,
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
    /// An explicit margin takes precedence over a width preset from an older profile.
    pub side: Option<u16>,
    pub vertical: u16,
    pub gutter: u16,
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
            side: None,
            vertical: 56,
            gutter: 64,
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

#[derive(Clone, Copy)]
pub enum Spacing {
    Lines,
    Paragraphs,
}

impl Spacing {
    pub const ALL: [Self; 2] = [Self::Lines, Self::Paragraphs];

    pub fn key(self) -> &'static str {
        match self {
            Self::Lines => "settings.lines",
            Self::Paragraphs => "settings.paragraphGap",
        }
    }

    // Work in integer ticks so the slider and the two buttons agree.
    pub fn range(self) -> (i32, i32) {
        match self {
            Self::Lines => (130, 220),
            Self::Paragraphs => (0, 50),
        }
    }

    pub fn value(self, page: &Page) -> f32 {
        match self {
            Self::Lines => page.line,
            Self::Paragraphs => page.space,
        }
    }

    pub fn tick(self, page: &Page) -> i32 {
        let (min, max) = self.range();
        let ticks = match self {
            Self::Lines => page.line * 100.,
            Self::Paragraphs => page.space * 20.,
        };
        (ticks.round() as i32).clamp(min, max)
    }

    pub fn set(self, page: &mut Page, tick: i32) {
        let (min, max) = self.range();
        let tick = tick.clamp(min, max) as f32;
        match self {
            Self::Lines => page.line = tick / 100.,
            Self::Paragraphs => page.space = tick / 20.,
        }
    }
}

#[derive(Clone, Copy)]
pub enum PageMargin {
    Side,
    Vertical,
    Gutter,
}

impl PageMargin {
    pub const ALL: [Self; 3] = [Self::Side, Self::Vertical, Self::Gutter];

    pub fn key(self) -> &'static str {
        match self {
            Self::Side => "settings.side",
            Self::Vertical => "settings.vertical",
            Self::Gutter => "settings.gutter",
        }
    }

    pub fn bounds(self) -> (u16, u16) {
        match self {
            Self::Side => (32, 320),
            Self::Vertical => (48, 160),
            Self::Gutter => (24, 160),
        }
    }

    pub fn get(self, page: &Page) -> u16 {
        let value = match self {
            Self::Side => page.side.unwrap_or(match page.width {
                Width::Narrow => 176,
                Width::Normal => 88,
                Width::Wide => 32,
            }),
            Self::Vertical => page.vertical,
            Self::Gutter => page.gutter,
        };
        let (min, max) = self.bounds();
        value.clamp(min, max)
    }

    pub fn set(self, page: &mut Page, value: u16) {
        let (min, max) = self.bounds();
        let value = value.clamp(min, max);
        match self {
            Self::Side => page.side = Some(value),
            Self::Vertical => page.vertical = value,
            Self::Gutter => page.gutter = value,
        }
    }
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
    pub today_speed: bool,
    pub time_left: bool,
    pub book_line: bool,
    pub highlight_word: bool,
}

impl Default for Reading {
    fn default() -> Self {
        Self { alone_after: 3, ask_places: true, today_speed: true, time_left: true, book_line: true, highlight_word: true }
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
    /// Fetch verified Windows builds in the background. Restart is always explicit.
    pub download: bool,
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
        Self { check: true, download: false, skipped: String::new(), checked_at: 0, known: None, later_at: 0 }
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
    let mut known = Prefs::default();
    let mut take = |change: &dyn Fn(&mut Value)| {
        let Ok(mut with) = serde_json::to_value(&known) else { return };
        change(&mut with);
        if let Ok(new) = serde_json::from_value(with) {
            known = new;
        }
    };
    for (part, fields) in kept.as_object().into_iter().flatten() {
        match fields.as_object() {
            Some(fields) => fields.iter().for_each(|(name, value)| take(&|known| known[part][name] = value.clone())),
            // A thing by itself, as the language is one.
            None => take(&|known| known[part] = fields.clone()),
        }
    }
    known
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

/// The language that belongs to a choice. A trial speaks Russian when it shall follow Windows: it has to look the same on every computer.
pub fn language_of(tongue: Option<Tongue>) -> Language {
    match tongue {
        Some(Tongue::Own(language)) => language,
        Some(Tongue::System) if !start::is_trial() => Language::of_system(&win32::languages(), Language::is_offered),
        _ => Language::Ru,
    }
}

/// Lets the program speak the language that is chosen. True when that is another one than before.
pub fn speak(tongue: Option<Tongue>) -> bool {
    let new = language_of(tongue);
    let changes = new != text::language();
    text::set_language(new);
    changes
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
        for (tongue, name) in [(Tongue::System, "system"), (Tongue::Own(Language::Pt), "pt")] {
            prefs.language = Some(tongue);
            let kept = serde_json::to_value(&prefs).unwrap();
            assert!(kept["language"] == json!(name) && read(&kept) == prefs, "{kept}");
        }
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
            "language": "klingon",
        });
        let found = read(&kept);
        assert_eq!((found.theme.day, found.theme.light), (Day::Light, Light::Book));
        assert_eq!((found.page.size, found.page.line), (19., 1.5));
        assert_eq!((found.reading, found.language), (Reading::default(), None));
        assert_eq!(read(&json!([1, 2])), Prefs::default());
    }

    #[test]
    fn who_has_chosen_no_language_hears_russian() {
        assert_eq!((language_of(None), language_of(Some(Tongue::Own(Language::De)))), (Language::Ru, Language::De));
        // A trial does not ask Windows.
        assert_eq!(language_of(Some(Tongue::System)), Language::Ru);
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
