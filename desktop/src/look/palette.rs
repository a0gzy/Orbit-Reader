//! The colours. The cover of a book gives one hue; `palettes.json` of the sketch makes a whole room of it, in which the open book is
//! the lamp and everything else is almost dark. The file also tells how its colours were made and what each is for; when the sketch
//! changes, put the new one in its place.
//!
//! There are three questions. `colours(book)`: what the window looks like while this book is its light; the theme may answer it with one of
//! its own rows, with paper by day, with a black ground. `own(book)`: the book itself, its spine, its cover, its part of a chart; the light
//! of the theme changes nothing in it, only the day shows its cloth brighter. `nightly(book)`: the window as it is at night, for the page
//! that is read, whose paper is a choice of its own.
//!
//! A cover is measured once, see `measures`, and a volume of a series keeps the palette that it got, whoever comes and stands beside it later:
//! `colours.json` in the folder of the shelf. The palettes of the shelf lie in a table of this thread, so they can be asked everywhere.
pub use super::eye::contrast;
use super::{
    day::{self, Hues},
    eye::{apart, hex, oklab},
    measures::{self, Known, PATIENCE, Waiting},
};
use crate::{
    app::Kit,
    disk,
    model::{Book, Event, Model, Stir},
    prefs::{Day, Light, Prefs, Theme, prefs},
    ui::{Mix, chrome, scaled},
};
use gpui::{App, AppContext as _, Entity, EntityId, Hsla, Window, WindowAppearance, black, rgb};
use image::DynamicImage;
use orbit_core::catalog::natural;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::PathBuf,
    sync::LazyLock,
    time::{Duration, Instant},
};

/// What the program finds out about the picture of a cover, on a copy of 96 x 144 pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    /// The strongest hue, degrees of OKLab.
    pub hue: f32,
    /// How much colour there is: 0 for a grey cover, about 80 for a strong blue one.
    pub colour: f32,
    /// Mean lightness, 0 to 1.
    pub light: f32,
    /// The busiest window of the picture, the part that a spine shows: left, top and size as shares of the picture.
    pub crop: [f32; 3],
}

impl Measure {
    /// Of a cover that is no picture.
    pub const NOTHING: Self = Self { hue: 0., colour: 0., light: 0., crop: [0.; 3] };
}

macro_rules! roles {
    ($($(#[$about:meta])* $role:ident)+) => {
        /// Colours of the window by their roles. The whole set moves to that of another book in one movement: `Ease<Colours>`.
        #[derive(Clone, Copy, PartialEq, Debug)]
        pub struct Colours {
            /// Silver disc in the library. Kept separate from backgrounds behind text and icons.
            pub lunar: f32,
            $($(#[$about])* pub $role: Hsla,)+
            /// Two tones of a spine in the half-dark, for odd and even volumes, each at its top and at its foot.
            pub dim: [[Hsla; 2]; 2],
            /// The same two on a book that is raised into the light.
            pub lit: [Hsla; 2],
            /// Three tones of a book in a chart; which one: `chart_tones`.
            pub bar: [Hsla; 3],
        }

        impl Colours {
            fn read(from: &Value) -> Option<Self> {
                Some(Self {
                    lunar: 0.,
                    $($role: colour(from.get(stringify!($role))?)?,)+
                    dim: list(from.get("dim")?, |tone| list(tone, colour))?,
                    lit: list(from.get("lit")?, colour)?,
                    bar: list(from.get("bar")?, colour)?,
                })
            }
        }

        impl Mix for Colours {
            fn mix(self, to: Self, share: f32) -> Self {
                fn all<const N: usize>(a: [Hsla; N], b: [Hsla; N], share: f32) -> [Hsla; N] {
                    std::array::from_fn(|i| a[i].mix(b[i], share))
                }
                Self {
                    lunar: self.lunar.mix(to.lunar, share),
                    $($role: self.$role.mix(to.$role, share),)+
                    dim: std::array::from_fn(|i| all(self.dim[i], to.dim[i], share)),
                    lit: all(self.lit, to.lit, share),
                    bar: all(self.bar, to.bar, share),
                }
            }
        }
    };
}

roles! {
    /// The window; the far end of the light.
    room
    /// The bar at the bottom, the field of the search.
    floor
    /// The edge of the shelf, round buttons, the field of the open book in the statistics.
    shelf
    /// Unread chapters, what is chosen, outlines, the spine of the open book.
    well
    /// Words on these four.
    text
    /// Lesser words and signs on them.
    quiet
    /// The wide plane of light where it leaves the cover.
    beam
    /// The inner plane there; the gap of the open book in its series.
    core
    /// Large words in the light.
    title
    /// Small words in the light, ticks, stars.
    soft
    /// The button, the percent, read chapters, minutes of today: the only bright colour.
    lamp
    /// Words on the lamp.
    ink
    /// Edges that face the lamp; bookmarks.
    rim
    /// The second field of a cover that the program draws itself.
    lampdim
    /// Title and number of a spine in the half-dark; the big number of the statistics.
    name
    /// The big numbers of the reader: chapter, percent, place in the ribbon.
    name2
    /// The plate under a book that is pulled out.
    tag
    /// Its button; hours, devices and days of the statistics.
    act
    /// The page of a book, the default paper, and its letters.
    page
    print
    /// Words of the controls around the page: never lighter than its letters.
    hush
    /// The light paper in the tone of the book, and its disc in the row of papers.
    paper
    disc
    /// The open book in every chart.
    open
}

fn colour(from: &Value) -> Option<Hsla> {
    let digits = from.as_str()?.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    u32::from_str_radix(digits, 16).ok().map(|hex| rgb(hex).into())
}

fn list<T, const N: usize>(from: &Value, one: impl Fn(&Value) -> Option<T>) -> Option<[T; N]> {
    from.as_array()?.iter().map(one).collect::<Option<Vec<T>>>()?.try_into().ok()
}

struct Palette {
    /// None for the two that belong to grey covers.
    hue: Option<f32>,
    /// The window at night and by day; the night is a book of its own too.
    night: Colours,
    day: Colours,
    /// The book by day.
    cloth: Colours,
}

impl Palette {
    fn read(from: &Value) -> Option<Self> {
        let number = |from: &Value, name: &str| from.get(name).and_then(Value::as_f64).map(|number| number as f32);
        let (hue, hues) = (number(from, "hue"), from.get("hues")?);
        let strength = if hue.is_some() { 1. } else { 0.3 };
        let hues = Hues { night: number(hues, "night")?, lamp: number(hues, "lamp")?, dusk: number(hues, "dusk")?, strength };
        let night = Colours::read(from)?;
        let day = day::window(&night, hues);
        Some(Self { hue, night, day, cloth: day::book(&night, &day) })
    }

    /// The window in the light of this palette.
    fn window(&self, theme: Theme) -> Colours {
        let mut c = match () {
            _ if is_day(theme) => self.day,
            _ if theme.black => on_black(self.night),
            _ => self.night,
        };
        if matches!(theme.light, Light::Moon | Light::Pearl) {
            let pearl = theme.light == Light::Pearl;
            let tint = |blue, violet| rgb(if pearl { violet } else { blue }).into();
            c.rim = tint(0x658bb7, 0x9977bf);
            if is_day(theme) {
                c.lamp = tint(0x295880, 0x68428c);
                c.title = c.lamp;
                c.soft = c.lamp;
                c.core = tint(0x89b6df, 0xb69ad8);
                c.beam = tint(0xc3ddf2, 0xdecdf0);
            } else {
                c.lunar = 1.;
                c.lamp = tint(0x9bd5ff, 0xd8b5ff);
                c.ink = tint(0x07192b, 0x211432);
                c.title = tint(0xe5f2ff, 0xf6ebff);
                c.soft = c.lamp;
                c.core = tint(0x325986, 0x59417b);
                c.beam = tint(0x183757, 0x382951);
            }
            c.open = c.rim;
            c.name2 = c.lamp;
        }
        c
    }
}

/// The ground goes out, the light and the words stay. What lies on the ground has to be seen there: it is almost black.
fn on_black(night: Colours) -> Colours {
    Colours { room: black(), floor: black(), shelf: black().mix(night.shelf, 0.55), ..night }
}

static PALETTES: LazyLock<Vec<Palette>> = LazyLock::new(|| {
    let file: Value = serde_json::from_str(include_str!("palettes.json")).expect("palettes.json");
    let read = |from: &Value| Palette::read(from).expect("palettes.json: every role has a colour");
    file["palettes"].as_array().expect("palettes.json").iter().map(read).collect()
});
/// Palettes with a hue; after them comes the one for light grey covers, then the one for dark grey covers.
const HUES: usize = 12;
/// A cover with less colour than this has no hue of its own.
const GREY: f32 = 1.2;

/// A number that a name always has: heights and faces of spines, colours of books without a cover. As in the sketch.
pub fn hash(text: &str) -> usize {
    let mut h = text.chars().fold(2_166_136_261_u32, |h, c| (h ^ c as u32).wrapping_mul(16_777_619));
    h ^= h >> 15;
    h = h.wrapping_mul(2_246_822_507);
    (h ^ (h >> 13)) as usize
}

fn turn(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.;
    d.min(360. - d)
}

/// Palettes from the best to the worst for one cover; without a cover the name decides.
fn order(book: &Book, cover: Option<&Measure>) -> Vec<usize> {
    let all = HUES..PALETTES.len();
    match cover {
        None => std::iter::once(hash(book.series.as_ref().unwrap_or(&book.title)) % HUES).chain(0..HUES).collect(),
        Some(cover) if cover.colour < GREY && cover.light >= 0.45 => all.collect(),
        Some(cover) if cover.colour < GREY => all.rev().collect(),
        Some(cover) => {
            let away = |i: usize| PALETTES[i].hue.map_or(360., |hue| turn(hue, cover.hue));
            let mut hues: Vec<usize> = (0..HUES).collect();
            hues.sort_by(|&a, &b| away(a).total_cmp(&away(b)));
            hues
        }
    }
}

/// What a volume got, and what that was chosen from: its cover, the name of its series.
type Kept = HashMap<String, (u64, usize)>;

/// The file with the palettes of all volumes. They are numbers of rows in a table: another table makes them worthless.
#[derive(Default, Serialize, Deserialize)]
struct Given {
    table: u64,
    books: Kept,
}

/// Lies in the folder of the shelf.
const GIVEN: &str = "colours.json";

fn table_name() -> u64 {
    disk::name(&include_str!("palettes.json"))
}

/// A volume takes the best palette that the two volumes before it and the two after it do not have; when that one would be more than 60
/// degrees away, only those right beside it count. So no two neighbours on the shelf look the same. What a volume has got it keeps: a new one
/// chooses among what is left. `sure`: the cover is known, or there is none.
fn assign(books: &[Book], covers: &[Option<Measure>], sure: &[bool], kept: &mut Kept) -> Vec<usize> {
    let mut out: Vec<usize> = books.iter().zip(covers).map(|(book, cover)| order(book, cover.as_ref())[0]).collect();
    let mut series: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, book) in books.iter().enumerate() {
        if let Some(name) = &book.series {
            series.entry(name).or_default().push(i);
        }
    }
    for mut list in series.into_values() {
        // As they stand on the shelf.
        let number = |i: usize| books[i].number.unwrap_or(f32::MAX);
        list.sort_by(|&a, &b| number(a).total_cmp(&number(b)).then_with(|| natural(&books[a].title, &books[b].title)));
        let from = |i: usize| disk::name(&(books[i].series.as_deref(), books[i].cover.as_deref().map(measures::name)));
        let mut rows: Vec<Option<usize>> = list
            .iter()
            .map(|&i| kept.get(&books[i].id).filter(|kept| sure[i] && kept.0 == from(i) && kept.1 < PALETTES.len()).map(|kept| kept.1))
            .collect();
        for (at, &i) in list.iter().enumerate() {
            let row = rows[at].unwrap_or_else(|| {
                let cover = covers[i].as_ref();
                let order = order(&books[i], cover);
                let near = |p: usize| PALETTES[p].hue.zip(cover).is_none_or(|(hue, cover)| turn(hue, cover.hue) <= 60.);
                let beside = |far: usize, p: usize| (at.saturating_sub(far)..=at + far).any(|k| rows.get(k) == Some(&Some(p)));
                let choice = order.iter().find(|&&p| !beside(2, p) && near(p)).or_else(|| order.iter().find(|&&p| !beside(1, p)));
                choice.copied().unwrap_or(order[0])
            });
            (rows[at], out[i]) = (Some(row), row);
            if sure[i] {
                kept.insert(books[i].id.clone(), (from(i), row));
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ the table of the shelf

#[derive(Default)]
struct Table {
    /// The shelf this table belongs to, and the model that tells of new books.
    folder: PathBuf,
    heard: Option<EntityId>,
    known: Known,
    given: Given,
    waiting: Waiting,
    /// Something was found that is not on the disk; covers are being looked at; the number of the shelf.
    unsaved: bool,
    goes_on: bool,
    era: u32,
    /// A shelf without any book: the first window of a new reader has the light of the sign.
    is_bare: bool,
    /// Palette and measure of every book, by its index.
    own: Vec<usize>,
    covers: Vec<Option<Measure>>,
    /// Whether that will not change any more: the cover was looked at, or there is none.
    sure: Vec<bool>,
    /// The book that is read now.
    current: usize,
}

impl Table {
    /// Takes over what was found on the covers. Whether that was something, and whether it was all.
    fn learn(&mut self) -> (bool, bool) {
        let (found, last) = self.waiting.take();
        let new = !found.is_empty();
        self.unsaved |= new;
        self.known.extend(found);
        (new, last)
    }

    /// Writes down what is known, off the main thread.
    fn saved(&self) -> impl FnOnce() + Send + use<> {
        let (known, books, folder) = (self.known.clone(), self.given.books.clone(), self.folder.clone());
        move || {
            let given = Given { table: table_name(), books };
            let written =
                disk::write_json(&folder.join(measures::FILE), &known).and_then(|()| disk::write_json(&folder.join(GIVEN), &given));
            if let Err(error) = written {
                eprintln!("{error}");
            }
        }
    }
}

thread_local! {
    static TABLE: RefCell<Table> = RefCell::default();
    /// The theme as it was chosen, and whether Windows is light: that decides when the theme leaves it to Windows.
    static THEME: Cell<Theme> = Cell::default();
    static OUTSIDE: Cell<bool> = const { Cell::new(false) };
}

/// Whether this theme is a light one now.
fn is_day(theme: Theme) -> bool {
    match theme.day {
        Day::Dark => false,
        Day::Light => true,
        Day::System => OUTSIDE.get(),
    }
}

/// The palette that lights the window.
fn lit_by(book: usize, theme: Theme) -> &'static Palette {
    &PALETTES[row(theme.light).unwrap_or_else(|| own_row(book))]
}

/// The colours of the sign of Orbit, teal with an amber lamp.
const SIGN: usize = 6;

fn own_row(book: usize) -> usize {
    TABLE.with_borrow(|table| if table.is_bare { Some(SIGN) } else { table.own.get(book).copied() }).unwrap_or(book % HUES)
}

/// The row of `PALETTES` that a light of the theme is; None for that of the open book. See `reference/THEMES.md`.
fn row(light: Light) -> Option<usize> {
    match light {
        Light::Book => None,
        Light::Sea => Some(SIGN),
        Light::Forest => Some(5),
        Light::Dusk => Some(8),
        Light::Lilac => Some(10),
        Light::Ember => Some(2),
        Light::Moon => Some(7),
        Light::Pearl => Some(9),
    }
}

/// The colours that belong to a book itself, whatever light the theme has.
pub fn own(book: usize) -> Colours {
    let palette = &PALETTES[own_row(book)];
    if is_day(THEME.get()) { palette.cloth } else { palette.night }
}

/// The colours of the window while this book is its light.
pub fn colours(book: usize) -> Colours {
    lit_by(book, THEME.get()).window(THEME.get())
}

/// The same as if it were night and the ground not black: what the papers of the reader are made of.
pub fn nightly(book: usize) -> Colours {
    lit_by(book, THEME.get()).night
}

/// Those that the window would have with this theme and the book that is read now.
pub fn of(theme: Theme) -> Colours {
    lit_by(TABLE.with_borrow(|table| table.current), theme).window(theme)
}

/// The same while another book is its light: one that was chosen and is not read.
pub fn with(theme: Theme, book: usize) -> Colours {
    lit_by(book, theme).window(theme)
}

/// Whether the window is light now.
pub fn is_light() -> bool {
    is_day(THEME.get())
}

/// Behind the open book, darker than any other place of the window: for the frame of Windows around it.
pub fn edge() -> u32 {
    let theme = THEME.get();
    if is_day(theme) {
        hex(of(theme).room)
    } else if theme.black {
        0
    } else {
        super::GROUND
    }
}

/// What was found on the cover of a book; None without one, and as long as nobody has looked at it.
pub fn measured(book: usize) -> Option<Measure> {
    TABLE.with_borrow_mut(|table| {
        if table.sure.get(book) == Some(&false) {
            table.waiting.sees(book);
        }
        table.covers.get(book).copied().flatten()
    })
}

/// Everything that is seen has the colours that it will keep.
pub fn is_ready() -> bool {
    TABLE.with_borrow(|table| !table.goes_on || table.waiting.seen().all(|book| table.sure.get(book) != Some(&false)))
}

/// How much of a cover is seen when nothing else dims it. A light cover is a lamp of its own in a dark room: it is turned down.
/// The `open` one is the largest picture of the window, so there a strong colour counts as light too. By day nothing is too light.
pub fn veil(book: usize, open: bool) -> f32 {
    let Some(cover) = measured(book).filter(|_| !is_light()) else { return 1. };
    let strong = if open { (cover.colour - 50.).max(0.) * 0.003 } else { 0. };
    (1. - (cover.light - 0.42) * 0.9 - strong).clamp(0.75, 1.)
}

/// Which tone a spine takes: odd volumes the first, even ones the second, a book without a number by its title.
pub fn tone(book: &Book) -> usize {
    book.number.map_or_else(|| hash(&book.title), |number| number as usize + 1) % 2
}

/// Called before a screen is made: from now on every book has its colours, and the theme is that of the settings.
pub fn follow(kit: &Kit, window: &Window, cx: &mut App) {
    let model = kit.model.clone();
    let new = TABLE.with_borrow_mut(|table| table.heard.replace(model.entity_id()) != Some(model.entity_id()));
    if new {
        THEME.set(prefs(cx).theme);
        OUTSIDE.set(is_light_outside(window));
        chrome::edge(window, edge());
        let (screens, handle) = (model.downgrade(), window.window_handle());
        cx.observe_global::<Prefs>(move |cx| {
            let theme = prefs(cx).theme;
            if THEME.replace(theme) != theme {
                // Whoever hears the model asks for the colours again.
                let _ = screens.update(cx, |_, cx| cx.notify());
                cx.defer(move |cx| _ = handle.update(cx, |_, window, _| chrome::edge(window, edge())));
            }
        })
        .detach();
        let screens = model.downgrade();
        window
            .observe_window_appearance(move |window, cx| {
                if OUTSIDE.replace(is_light_outside(window)) != OUTSIDE.get() {
                    let _ = screens.update(cx, |_, cx| cx.notify());
                    chrome::edge(window, edge());
                }
            })
            .detach();
        cx.observe(&model, |model, cx| {
            let shelf = model.read(cx).shelf();
            let more = TABLE.with_borrow_mut(|table| {
                table.current = shelf.current;
                table.own.len() != shelf.books.len() && table.folder == model.read(cx).folder()
            });
            // A book that is only known by its hours, on another device.
            if more {
                give(&shelf.books);
            }
        })
        .detach();
        cx.subscribe(&model, |model, event: &Event, cx| {
            if matches!(event, Event::Added(_)) {
                fill(&model, PATIENCE, cx);
                // Whoever hears the model has asked for the colours of the new book already, before it had any.
                model.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
        // Books that lie in Dropbox or in the books folder get their covers one after the other: the window does not wait for them.
        cx.subscribe(&model, |model, stir: &Stir, cx| {
            if *stir == Stir::Covers {
                fill(&model, Duration::ZERO, cx);
            }
        })
        .detach();
    }
    // Every screen comes by here, and only the first one of a shelf has something to do.
    if new || TABLE.with_borrow(|table| table.folder != model.read(cx).folder()) {
        fill(&model, PATIENCE, cx);
    }
}

fn is_light_outside(window: &Window) -> bool {
    matches!(window.appearance(), WindowAppearance::Light | WindowAppearance::VibrantLight)
}

/// Gives every book of the shelf its palette. Covers nobody has looked at yet are looked at now, as far as the window can wait for it, or
/// soon: until then their names give the colours.
fn fill(model: &Entity<Model>, patience: Duration, cx: &mut App) {
    let (shelf, folder) = (model.read(cx).shelf(), model.read(cx).folder().to_owned());
    TABLE.with_borrow_mut(|table| {
        if table.folder != folder {
            let known = disk::read(&folder.join(measures::FILE)).unwrap_or_default();
            let given = disk::read(&folder.join(GIVEN)).filter(|given: &Given| given.table == table_name()).unwrap_or_default();
            (table.known, table.given, table.waiting) = (known, given, Waiting::default());
            (table.unsaved, table.goes_on, table.era) = (false, false, table.era + 1);
            table.folder = folder;
        }
        for (i, book) in shelf.books.iter().enumerate() {
            if let Some(cover) = &book.cover {
                table.waiting.add(i, cover, &table.known);
            }
        }
        // The book that lights the window comes first.
        table.waiting.sees(shelf.current);
        table.waiting.go_on();
        table.waiting.wait(patience);
        table.learn();
        table.current = shelf.current;
    });
    give(&shelf.books);
    listen(model, cx);
}

/// Hears what is found on the covers, gives the books their colours and writes it down.
fn listen(model: &Entity<Model>, cx: &mut App) {
    let begins = TABLE.with_borrow_mut(|table| {
        let begins = !table.goes_on && (table.unsaved || !table.waiting.is_over());
        table.goes_on |= begins;
        begins.then(|| (table.era, table.waiting.bell()))
    });
    let Some((era, bell)) = begins else { return };
    let model = model.downgrade();
    cx.spawn(async move |cx| {
        let mut written = Instant::now();
        loop {
            // Another shelf has a listener of its own.
            let Some((new, last)) = with_table(era, Table::learn) else { return };
            if new {
                let told = model.update(cx, |model, cx| {
                    give(&model.shelf().books);
                    // Whoever hears the model asks for the colours again.
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
            if last || written.elapsed() >= measures::WRITTEN {
                written = Instant::now();
                let save = with_table(era, |table| std::mem::take(&mut table.unsaved).then(|| table.saved()));
                if let Some(save) = save.flatten() {
                    cx.background_spawn(async move { save() }).await;
                }
            }
            // Something may have come meanwhile.
            let next = with_table(era, |table| {
                table.waiting.go_on();
                let over = table.waiting.is_over();
                table.goes_on = table.unsaved || !over;
                (table.goes_on, over)
            });
            match next {
                Some((true, false)) => {
                    bell.rung().await;
                    cx.background_executor().timer(measures::TOGETHER).await;
                }
                Some((true, true)) => {}
                _ => return,
            }
        }
    })
    .detach();
}

/// The table, as long as it belongs to the same shelf.
fn with_table<T>(era: u32, work: impl FnOnce(&mut Table) -> T) -> Option<T> {
    TABLE.with_borrow_mut(|table| (table.era == era).then(|| work(table)))
}

fn give(books: &[Book]) {
    TABLE.with_borrow_mut(|table| {
        let known = |book: &Book| table.known.get(&measures::name(book.cover.as_ref()?)).map(|known| known.1);
        table.covers = books.iter().map(|book| known(book).filter(|measure| *measure != Measure::NOTHING)).collect();
        // The colours of a cover that nobody has looked at yet are a guess: they are not kept.
        table.sure = books.iter().map(|book| book.cover.is_none() || known(book).is_some()).collect();
        let before = table.given.books.clone();
        table.own = assign(books, &table.covers, &table.sure, &mut table.given.books);
        table.is_bare = books.is_empty();
        table.unsaved |= table.given.books != before;
    });
}

// ------------------------------------------------------------------------------------------------------- charts and covers

/// Colours of the books of a chart, `books` with the longest read first: the open one in its lamp, every other one in the first
/// tone of its palette that is not too near to a colour taken before, or in the one that is the farthest from them.
pub fn chart_tones(books: &[usize], open: usize) -> Vec<Hsla> {
    let lamp = own(open).open;
    let mut taken = vec![lamp];
    let tone = |&book: &usize| {
        if book == open {
            return lamp;
        }
        let tones = own(book).bar;
        let free = tones.map(|tone| taken.iter().map(|&other| apart(tone, other)).fold(f32::MAX, f32::min));
        let far = (0..tones.len()).rev().max_by(|&a, &b| free[a].total_cmp(&free[b])).unwrap_or(0);
        let tone = tones[free.iter().position(|&free| free >= 0.09).unwrap_or(far)];
        taken.push(tone);
        tone
    };
    books.iter().map(tone).collect()
}

/// Looks at a cover: hue, colour, light and its busiest window. The same sums as in the sketch, but the window keeps further away
/// from the lower edge: there stands the title on most covers, and pieces of letters are no picture.
pub fn measure(picture: &DynamicImage) -> Measure {
    const W: usize = 96;
    const H: usize = 144;
    let small = scaled(picture, W as u32, H as u32);
    let (mut bins, mut colour) = ([0_f32; 72], 0.);
    let (mut lights, mut chromas) = (Vec::with_capacity(W * H), Vec::with_capacity(W * H));
    for pixel in small.pixels() {
        let [r, g, b, _] = pixel.0;
        let [l, a, b] = oklab([r, g, b].map(|c| f32::from(c) / 255.));
        let chroma = a.hypot(b);
        lights.push(l);
        chromas.push(chroma);
        if chroma >= 0.022 && l >= 0.1 {
            let weight = (chroma - 0.018).powf(1.35) * if l > 0.25 { 1. } else { 0.6 };
            colour += weight;
            bins[((b.atan2(a).to_degrees() + 360.) % 360. / 5.) as usize % 72] += weight;
        }
    }
    let smooth = |i: usize| (-4_i32..=4).map(|k| bins[(i as i32 + k + 72) as usize % 72] * (-(k * k) as f32 / 6.).exp()).sum::<f32>();
    let hue = (0..72).rev().max_by(|&a, &b| smooth(a).total_cmp(&smooth(b))).unwrap_or(0) as f32 * 5. + 2.5;

    // Energy of a pixel: its colour and the step to its neighbours. Empty rows (a black frame) count against a window.
    let energy: Vec<f32> = (0..W * H)
        .map(|i| {
            let step = if i % W > 0 && i >= W { (lights[i] - lights[i - 1]).abs() + (lights[i] - lights[i - W]).abs() } else { 0. };
            chromas[i] * 1.6 + step
        })
        .collect();
    let count = (W * H) as f32;
    let mean = energy.iter().sum::<f32>() / count;
    let (mut best, mut crop) = (-1., [0.24, 0.24, 0.52]);
    for share in [0.52_f32, 0.4] {
        let (w, h) = ((W as f32 * share).round() as usize, (H as f32 * share).round() as usize);
        for y in (20..=H - 34 - h).step_by(2) {
            for x in (4..=W - 4 - w).step_by(2) {
                let (mut sum, mut dead) = (0., 0.);
                for v in (0..h).step_by(2) {
                    let row = (0..w).step_by(2).map(|u| energy[(y + v) * W + x + u]).sum::<f32>() / (w as f32 / 2.);
                    sum += row.min(mean * 3.);
                    dead += (row < mean * 0.35) as u32 as f32;
                }
                let rows = h as f32 / 2.;
                let off =
                    |at: usize, size: usize, middle: f32, whole: usize| (at as f32 + size as f32 / 2. - middle).abs() / (whole as f32 / 2.);
                let score = sum / rows
                    * if share > 0.5 { 1. } else { 0.92 }
                    * (1. - 1.6 * dead / rows)
                    * (1. - 0.25 * off(x, w, W as f32 / 2., W) - 0.35 * off(y, h, H as f32 * 0.47, H));
                if score > best {
                    (best, crop) = (score, [x as f32 / W as f32, y as f32 / H as f32, share]);
                }
            }
        }
    }
    Measure { hue, colour: colour / count * 1000., light: lights.iter().sum::<f32>() / count, crop }
}

#[cfg(test)]
mod tests {
    use super::{super::night::Night, *};
    use image::{Rgba, RgbaImage};
    use std::prelude::v1::test;

    fn cover(hue: f32, colour: f32, light: f32) -> Option<Measure> {
        Some(Measure { hue, colour, light, crop: [0.; 3] })
    }

    fn volume(number: f32) -> Book {
        Book { series: Some("Coast".into()), number: Some(number), ..Book::default() }
    }

    #[test]
    fn the_table_is_complete() {
        assert_eq!(PALETTES.len(), 14);
        assert!(PALETTES.iter().enumerate().all(|(i, palette)| palette.hue.is_some() == (i < HUES)));
    }

    /// Heights and faces of spines hang on these numbers: they are those of the sketch.
    #[test]
    fn names_have_the_numbers_of_the_sketch() {
        assert_eq!((hash("Orbit"), hash("x")), (1_801_299_714, 3_360_326_675));
    }

    #[test]
    fn a_cover_gets_the_palette_of_its_hue() {
        let book = Book::default();
        let hue = |cover| PALETTES[order(&book, cover_ref(&cover))[0]].hue;
        fn cover_ref(cover: &Option<Measure>) -> Option<&Measure> {
            cover.as_ref()
        }
        assert_eq!((hue(cover(207.5, 18., 0.5)), hue(cover(350., 70., 0.5))), (Some(205.), Some(353.)));
        // Across the end of the circle.
        assert_eq!(hue(cover(5., 70., 0.5)), Some(353.));
        // Grey covers have two of their own: for light and for dark ones.
        assert_eq!((order(&book, cover_ref(&cover(5., 0.5, 0.8)))[0], order(&book, cover_ref(&cover(5., 0.5, 0.2)))[0]), (12, 13));
    }

    #[test]
    fn a_shelf_without_a_book_has_the_light_of_the_sign() {
        give(&[]);
        let bare = own_row(0);
        give(&[Book { title: "Orbit".into(), ..Book::default() }]);
        assert_eq!((bare, own_row(0), PALETTES[SIGN].hue), (SIGN, hash("Orbit") % HUES, Some(205.)));
    }

    #[test]
    fn neighbours_in_a_series_differ() {
        // Seven volumes with the same blue cover, seven grey ones, and those without a cover at all.
        for one in [cover(207., 20., 0.5), cover(0., 0.1, 0.3), None] {
            let books: Vec<Book> = (1..8).map(|n| volume(n as f32)).collect();
            let own = assign(&books, &[one; 7], &[true; 7], &mut Kept::new());
            assert!(own.windows(2).all(|pair| pair[0] != pair[1]), "{one:?}: {own:?}");
        }
        assert_eq!((tone(&volume(1.)), tone(&volume(2.)), tone(&volume(11.))), (0, 1, 0));
    }

    #[test]
    fn a_volume_keeps_its_colours_whoever_comes() {
        // Three volumes and one without a number, none of them with a cover. Then others come: before them, between them, behind them.
        let named = |number: Option<f32>, id: &str| Book { number, id: id.into(), title: id.to_owned().into(), ..volume(0.) };
        let old = [named(Some(2.), "b"), named(Some(3.), "c"), named(Some(5.), "e"), named(None, "port")];
        let mut kept = Kept::new();
        let first = assign(&old, &[None; 4], &[true; 4], &mut kept);
        let more = [named(None, "at sea"), named(Some(1.), "a"), named(Some(4.), "d"), named(Some(6.), "f")];
        let all: Vec<Book> = more.iter().chain(&old).cloned().collect();
        let second = assign(&all, &[None; 8], &[true; 8], &mut kept);
        assert_eq!(second[4..], first[..]);
        // As they stand on the shelf nobody looks like his neighbour.
        let row = [1, 4, 5, 2, 6, 3, 0, 7].map(|book: usize| second[book]);
        assert!(row.windows(2).all(|pair| pair[0] != pair[1]), "{row:?}");
        // Another start sees them in another order.
        let turned: Vec<Book> = all.iter().rev().cloned().collect();
        assert!(assign(&turned, &[None; 8], &[true; 8], &mut kept).iter().rev().eq(second.iter()));
        // A cover that nobody has looked at yet leaves nothing behind. One that comes later gives other colours.
        let mut kept = Kept::new();
        assign(&old, &[None; 4], &[true, false, true, true], &mut kept);
        assert!(kept.len() == 3 && !kept.contains_key("c"));
        let blue = Book { cover: Some("blue".into()), ..old[0].clone() };
        let own = assign(&[blue], &[cover(207.5, 18., 0.5)], &[true], &mut kept);
        assert_eq!((PALETTES[own[0]].hue, kept["b"].1), (Some(205.), own[0]));
    }

    /// Words need 4.5 to what is behind them; large ones and signs need 3.
    fn read_well(what: &str, pairs: Vec<(Hsla, Hsla, f32)>) {
        for (words, ground, least) in pairs {
            let found = contrast(words, ground);
            assert!(found >= least, "{what}: {:06x} on {:06x} has {found:.2}, not {least}", hex(words), hex(ground));
        }
    }

    #[test]
    fn everything_can_be_read_at_night_in_every_palette() {
        for Palette { night: c, .. } in PALETTES.iter() {
            // The brightest light with words in it.
            let light = c.beam.mix(c.room, 52. / 988.).mix(c.core, 0.75);
            let mut pairs =
                vec![(c.title, light, 4.5), (c.soft, light, 4.5), (c.ink, c.lamp, 4.5), (c.text, c.tag, 4.5), (c.text, c.act, 4.5)];
            pairs.extend([c.room, c.floor, c.shelf, c.well].map(|ground| (c.text, ground, 4.5)));
            pairs.extend([c.room, c.floor, c.shelf].map(|ground| (c.quiet, ground, 4.5)));
            pairs.extend(c.dim.iter().flat_map(|[top, foot]| [(c.name, *top, 3.), (c.name, *foot, 4.5)]));
            pairs.extend(c.lit.map(|lit| (c.text, lit, 4.5)));
            pairs.extend([(c.print, c.page, 7.), (c.rim, c.room, 3.), (c.lamp, c.well, 3.)]);
            read_well("night", pairs);
        }
    }

    #[test]
    fn everything_can_be_read_on_a_black_ground() {
        for palette in PALETTES.iter() {
            let c = Night::from(palette.window(Theme { black: true, ..Theme::default() }));
            assert!([c.room, c.floor, c.sky[0], c.land[0], c.land[1]].iter().all(|ground| ground.l == 0.) && c.shelf.l > 0.);
            let grounds = [c.room, c.shelf, c.sky[1]];
            let mut pairs: Vec<_> = grounds.iter().flat_map(|&ground| [(c.text, ground, 4.5), (c.quiet, ground, 4.5)]).collect();
            pairs.extend(grounds.map(|ground| (c.lamp, ground, 4.5)));
            pairs.extend([(c.title, c.moon[0], 4.5), (c.ink, c.lamp, 4.5), (c.text, c.well, 4.5)]);
            read_well("black", pairs);
        }
    }

    #[test]
    fn everything_can_be_read_by_day_in_every_palette() {
        for (row, palette) in PALETTES.iter().enumerate() {
            let c = Night::from(palette.window(Theme { day: Day::Light, black: true, ..Theme::default() }));
            assert!(c.day == 1. && c.room.l > 0.9, "a black ground belongs to the night");
            // Paper, what lies on it, the air over the horizon, the ground, something chosen.
            let grounds = [c.room, c.shelf, c.floor, c.sky[1], c.land[0], c.land[1], c.well];
            let mut pairs: Vec<_> = grounds.iter().flat_map(|&ground| [(c.text, ground, 7.), (c.quiet, ground, 4.5)]).collect();
            pairs.extend(grounds[..6].iter().flat_map(|&ground| [(c.title, ground, 4.5), (c.soft, ground, 4.5), (c.name, ground, 4.5)]));
            // In the light that falls out of the cover.
            pairs.extend([c.beam, c.beam.mix(c.core, 0.84), c.moon[0], c.moon[1]].map(|light| (c.title, light, 4.5)));
            pairs.push((c.soft, c.beam.mix(c.core, 0.6), 4.5));
            // The lamp carries letters, and is a figure and a sign itself.
            pairs.extend([
                (c.ink, c.lamp, 4.5),
                (c.lamp, c.room, 4.5),
                (c.lamp, c.land[1], 3.),
                (c.lamp, c.moon[0], 3.),
                (c.rim, c.room, 3.),
            ]);
            pairs.push((c.over(c.act), c.act, 4.5));
            // The columns of a chart are no words, but they have to be seen.
            pairs.extend([(c.act, c.room, 3.), (c.open, c.room, 2.2), (c.well, c.room, 1.2)]);
            let own = palette.cloth;
            pairs.extend(own.dim.iter().flat_map(|[top, foot]| [(own.name, *top, 4.5), (own.name, *foot, 4.5), (own.title, *top, 3.)]));
            pairs.extend(own.bar.map(|bar| (bar, c.room, 2.4)));
            // A book that is not here: dark words on a breath of its colour, at rest and raised.
            pairs.extend([0.12, 1.].map(|edge| (own.act, c.land[0].mix(own.tag, edge * 0.25), 3.)));
            read_well(&format!("day of row {row}"), pairs);
        }
    }

    #[test]
    fn the_day_of_the_theme_and_that_of_windows() {
        let day = |day: Day| is_day(Theme { day, ..Theme::default() });
        assert_eq!((day(Day::Dark), day(Day::Light), day(Day::System)), (false, true, false));
        OUTSIDE.set(true);
        assert_eq!((day(Day::Dark), day(Day::Light), day(Day::System)), (false, true, true));
        THEME.set(Theme { day: Day::System, black: true, light: Light::Lilac });
        // The page that is read keeps its night, a book its hue, the window follows.
        assert!(colours(3).room.l > 0.9 && nightly(3).room.l < 0.2 && own(3).dim != colours(3).dim && edge() == hex(colours(3).room));
        OUTSIDE.set(false);
        assert!(colours(3).room.l == 0. && edge() == 0);
        THEME.set(Theme::default());
        assert_eq!(edge(), super::super::GROUND);
    }

    #[test]
    fn books_of_a_chart_differ() {
        // Without a shelf the palettes come in turn: three books have the same one here.
        let tones = chart_tones(&[3, 0, 12, 24, 6], 3);
        assert_eq!(tones[0], own(3).open);
        for (i, tone) in tones.iter().enumerate() {
            assert!(tones[..i].iter().all(|other| apart(*tone, *other) > 0.08), "{i}");
        }
    }

    #[test]
    fn a_picture_is_measured() {
        // Dark, with a red field in the upper left quarter.
        let red = |x: u32, y: u32| (20..100).contains(&x) && (60..160).contains(&y);
        let picture = RgbaImage::from_fn(200, 300, |x, y| Rgba(if red(x, y) { [210, 30, 40, 255] } else { [12, 12, 14, 255] }));
        let found = measure(&DynamicImage::ImageRgba8(picture));
        assert!(turn(found.hue, 25.) < 15. && found.colour > 5. && found.light < 0.35, "{found:?}");
        assert!(found.crop[0] < 0.3 && found.crop[1] < 0.3, "{found:?}");
        let grey = measure(&DynamicImage::ImageRgba8(RgbaImage::from_pixel(50, 80, Rgba([200, 200, 200, 255]))));
        assert!(grey.colour < GREY && grey.light > 0.7);
    }

    #[test]
    fn a_light_of_the_theme_is_the_same_for_every_book() {
        for light in [Light::Sea, Light::Forest, Light::Dusk, Light::Lilac, Light::Ember, Light::Moon, Light::Pearl] {
            THEME.set(Theme { light, ..Theme::default() });
            assert!(colours(0) == colours(7) && colours(0) == of(THEME.get()) && own(0) != own(7), "{light:?}");
        }
        THEME.set(Theme::default());
        assert!(colours(0) == own(0) && colours(7) == own(7));
    }

    #[test]
    fn all_colours_move_together() {
        let (a, b) = (colours(0), colours(6));
        assert!(a.mix(b, 0.) == a && a.mix(b, 1.) == b);
        let half = a.mix(b, 0.5);
        assert!(half.room != a.room && half.dim[1][1] != b.dim[1][1] && half.bar[2] != a.bar[2]);
    }
}
