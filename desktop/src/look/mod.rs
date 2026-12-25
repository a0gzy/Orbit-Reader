//! What is seen: a night with one book as its light. The book that is read hangs in the sky on its orbit and gives everything its
//! colours, the others stand on the ground; statistics, the pages and the settings lie in the same light.
//!
//! Here is what the screens share: letters, buttons, layers, covers, the frame of the window, what can be done with a book. The colours
//! are in `night`: one value for all of them, which goes over to another book in one movement. Every function takes them last, as `c`.
//!
//! | file | |
//! |---|---|
//! | `library`, `reader`, `stats`, `settings` | the screens, each with a folder of its own |
//! | `about` | the page about a book, over the library and over the statistics |
//! | `sync` | the clouds: the sign in the bar with its layer, signing in |
//! | `palette`, `night`, `day` | colours of a cover, the night and the day that are made of them; the theme |
//! | `measures` | looking at the covers, once and beside the window |
//! | `eye` | what the eye sees: lightness, strength and hue of a colour, contrast |
//! | `spines`, `art` | sizes of the spines, pictures of spines and covers |
//! | `passage` | from one screen to the next: the cover of the open book goes the way itself, the bar stands still |
//! | `arranged`, `hand`, `alone` | the shelf as it is arranged; the pages under the hand; the page alone |
//!
//! Three kinds of letters: `title` for names of books and chapters (Spectral), `figure` for numbers and headings (the narrow strong
//! one), `say` for all small words (Sofia Sans). Signs are drawn on a grid of 24: `glyph`.
mod about;
mod alone;
mod arranged;
mod art;
mod day;
mod eye;
mod hand;
mod library;
mod measures;
pub mod night;
pub mod palette;
mod passage;
mod reader;
mod settings;
mod spines;
mod stats;
mod sync;

use crate::{
    app::{Kit, Screen},
    book::Unit,
    cloud::names,
    keys,
    model::{Book, State},
    ui::prelude::*,
};
pub use about::again;
pub use alone::{Alone, LONG, PageAlone, REST};
pub use arranged::Arranged;
pub use hand::{Hand, Stand, Touched};
pub use night::{Night, TURN, lamp, night, weighty};
pub use palette::{Colours, colours, edge};
pub use passage::{Along, Band, Bend, Lamp, Lying, OVER, Own, Passage, Seat, Shared, Skyline, Told, VEIL};
use std::{cell::RefCell, rc::Rc};

pub fn screen(screen: Screen, kit: Kit, window: &mut Window, cx: &mut App) -> AnyView {
    palette::follow(&kit, window, cx);
    match screen {
        Screen::Library => library::view(kit, window, cx),
        Screen::Reader => reader::view(kit, window, cx),
        Screen::Stats => stats::view(kit, window, cx),
        Screen::Settings => settings::view(kit, window, cx),
    }
}

/// The darkest ground of the night.
pub const GROUND: u32 = 0x030A0D;
/// Height of the bar of the window.
pub const BAR: f32 = 48.;
/// The margin at both sides.
pub const MARGIN: f32 = 56.;

// Signs, all on a grid of 24.
pub const SEARCH: &str = "M4.5 11A6.5 6.5 0 1 1 17.5 11A6.5 6.5 0 1 1 4.5 11ZM16 16L21 21";
pub const ARROW: &str = "M4 12H20M14 6L20 12L14 18";
pub const CHECK: &str = "M5 12.5L10 17.5L19 7";
pub const PLUS: &str = "M12 5V19M5 12H19";
pub const MINUS: &str = "M5 12H19";
pub const CROSS: &str = "M6 6L18 18M18 6L6 18";
pub const BEFORE: &str = "M14 6L8 12L14 18";
pub const AFTER: &str = "M10 6L16 12L10 18";
pub const STAR: &str = "M12 3.6L14.6 9L20.4 9.7L16.1 13.7L17.2 19.5L12 16.6L6.8 19.5L7.9 13.7L3.6 9.7L9.4 9Z";
pub const HEART: &str = "M12 20C5.5 15.4 3.5 12.3 3.5 9.2A4.4 4.4 0 0 1 12 7.4A4.4 4.4 0 0 1 20.5 9.2C20.5 12.3 18.5 15.4 12 20Z";
/// An arrow down to the ground: get the book.
pub const FETCH: &str = "M12 3V15M6.5 10L12 15.5L17.5 10M5 20.5H19";
/// Sliders: the settings.
pub const SLIDERS: &str =
    "M4 7H13M19 7H20M4 17H5M11 17H20M13.2 7A2.8 2.8 0 1 1 18.8 7A2.8 2.8 0 1 1 13.2 7ZM5.2 17A2.8 2.8 0 1 1 10.8 17A2.8 2.8 0 1 1 5.2 17Z";
pub const CLOUD: &str = "M7 18.5H17.5A4 4 0 0 0 18 10.6A6 6 0 0 0 6.6 9.8A4.4 4.4 0 0 0 7 18.5Z";
/// A cloud with a tick: everything is the same here and there.
pub const SYNC: &str = "M7 18.5H17.5A4 4 0 0 0 18 10.6A6 6 0 0 0 6.6 9.8A4.4 4.4 0 0 0 7 18.5ZM9.2 13.6L11.4 15.6L15 11.6";
/// A folder of this computer.
pub const FOLDER: &str =
    "M3.5 18.5V6A1.5 1.5 0 0 1 5 4.5H9.5L11.5 7H19A1.5 1.5 0 0 1 20.5 8.5V18A1.5 1.5 0 0 1 19 19.5H5A1.5 1.5 0 0 1 3.5 18Z";
pub const CHEVRON: &str = "M7 10L12 15L17 10";
pub const FLAG: &str = "M7 4H17V20L12 16.2L7 20Z";
pub const RETURN: &str = "M9 6L4.5 10.5L9 15M4.5 10.5H15A4.5 4.5 0 0 1 15 19.5H11";
/// Covers side by side, and spines on a shelf.
pub const GRID: &str = "M5 4.5H10V11H5ZM14 4.5H19V11H14ZM5 14H10V20.5H5ZM14 14H19V20.5H14Z";
pub const SHELF: &str = "M5 5H8.6V18H5ZM8.6 7.5H12.2V18H8.6ZM14 6.4L17.2 5.5L20 17.3L16.8 18.2ZM3.5 20.8H20.5";
pub const PLAY: &str = "M8 5.5L18.5 12L8 18.5Z";
pub const PAUSE: &str = "M8.5 5.5V18.5M15.5 5.5V18.5";

// ------------------------------------------------------------------------------------------------------------------ letters

/// Small words, with the weights 500 to 800. The sketch had another file of this face: there the letters stand a twentieth of their
/// size lower in the line, and so in the middle of a button.
pub fn say(weight: f32, size: f32, line: f32, text: impl Into<SharedString>) -> Div {
    words(Face::Sans, weight, size, line, text).relative().top(px(size * 0.05))
}

/// Numbers, percent, headings of a few words: narrow and strong.
pub fn figure(size: f32, line: f32, text: impl Into<SharedString>) -> Div {
    soft_edges(size, words(Face::Narrow, 900., size, line, text).whitespace_nowrap())
}

/// Names of books and chapters.
pub fn title(size: f32, line: f32, text: impl Into<SharedString>) -> Div {
    words(Face::Serif, 400., size, line, text)
}

/// Words that are written heavier while they are chosen. They always have the room of the heavy ones: nothing beside them moves.
pub fn steady(on: bool, words: impl Into<SharedString>) -> Div {
    let words = words.into();
    let seen = say(if on { 700. } else { 600. }, 15., 18., words.clone()).whitespace_nowrap();
    let room = say(700., 15., 18., words).whitespace_nowrap().opacity(0.);
    div().relative().flex_none().child(room).child(div().absolute().inset_0().flex().justify_center().child(seen))
}

/// Words of any length in so many lines of this width: a short word goes with the next one, the last line ends with dots when there
/// is more.
pub fn broken(face: Face, weight: f32, (size, line, most): (f32, f32, usize), text: &str, width: f32, cx: &App) -> Div {
    let lines = face.fit(weight, text, width, &[(size, line, most)], cx).lines;
    div().typeface(face, weight, size, line).whitespace_nowrap().children(lines.into_iter().map(|line| div().child(line)))
}

/// A sign in the colour of the words around it, on the grid of 24.
pub fn glyph(d: &'static str, size: f32) -> impl IntoElement {
    sign_on(24., d, size, 2.)
}

// ------------------------------------------------------------------------------------------------------------------- light

/// A colour that changes from the top to the bottom of what it fills.
pub fn down(from: Hsla, to: Hsla) -> Background {
    linear_gradient(180., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
}

/// The sky of a screen without a horizon: dark above, a little light below.
pub fn sky(c: &Night) -> Background {
    down(c.sky[0], c.sky[1])
}

/// A drawing with everything that it depends on: it is made anew only when something of that changes.
pub struct Kept<K>(RefCell<Option<(K, Rc<Drawing>)>>);

impl<K> Default for Kept<K> {
    fn default() -> Self {
        Self(RefCell::default())
    }
}

impl<K: PartialEq> Kept<K> {
    pub fn get(&self, key: K, make: impl FnOnce(&K) -> Drawing) -> Rc<Drawing> {
        let mut kept = self.0.borrow_mut();
        if let Some((_, drawn)) = kept.as_ref().filter(|(known, _)| *known == key) {
            return drawn.clone();
        }
        let drawn = Rc::new(make(&key));
        *kept = Some((key, drawn.clone()));
        drawn
    }
}

/// Light without an edge around a place, as a lamp has it in the night air: `r` is the size of the lamp, `far` how far it goes.
pub fn halo((x, y): (f32, f32), r: f32, far: f32, light: Hsla) -> Div {
    let shine = BoxShadow::new(gpui::px(0.), gpui::px(0.), light).blur_radius(px(far / 2.));
    at(x - r, y - r).size(px(2. * r)).rounded(px(r)).shadow(vec![shine])
}

/// The shadow of a thing that hangs or flies: `y` how far below, `blur` as CSS counts it, `alpha` how deep at night. By day it is soft.
pub fn shadow(y: f32, blur: f32, alpha: f32) -> BoxShadow {
    BoxShadow::new(gpui::px(0.), px(y), shade(alpha)).blur_radius(px(blur / 2.))
}

/// A shallow arc between two points of the same height: the light over a book, a series, a cover.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bow {
    r: f32,
    x: f32,
    y: f32,
}

impl Bow {
    /// Its ends stand at `ends`, its middle `rise` higher.
    pub fn new(from: f32, to: f32, ends: f32, rise: f32) -> Self {
        let w = to - from;
        let r = (w * w / 4. + rise * rise) / (2. * rise);
        Self { r, x: from + w / 2., y: ends - rise + r }
    }

    pub fn at(&self, x: f32) -> f32 {
        self.y - (self.r * self.r - (x - self.x).powi(2)).max(0.).sqrt()
    }

    /// Its highest point.
    pub fn top(&self) -> f32 {
        self.y - self.r
    }

    pub fn piece(&self, from: f32, to: f32) -> String {
        format!("M{from} {}A{r} {r} 0 0 1 {to} {}", self.at(from), self.at(to), r = self.r)
    }
}

/// By its highest point and by how much it is bent: so the land goes from one form to another.
impl Mix for Bow {
    fn mix(self, to: Self, share: f32) -> Self {
        if share <= 0. {
            return self;
        } else if share >= 1. {
            return to;
        }
        let r = 1. / (1. / self.r).mix(1. / to.r, share);
        Self { r, x: self.x.mix(to.x, share), y: self.top().mix(to.top(), share) + r }
    }
}

// ------------------------------------------------------------------------------------------------------------------ layers

pub fn menu_look(c: &Colours) -> MenuLook {
    MenuLook {
        face: Face::Sans,
        weight: 600.,
        size: 15.,
        ink: c.text,
        faint: c.quiet,
        ground: c.shelf,
        under: c.well,
        edge: c.quiet.opacity(0.2),
        radius: 12.,
    }
}

pub fn field_look(c: &Colours) -> FieldLook {
    FieldLook {
        face: Face::Sans,
        weight: 500.,
        size: 15.,
        line: 18.,
        ink: c.text,
        faint: c.quiet,
        caret: c.lamp,
        selection: c.lamp.opacity(0.35),
        menu: menu_look(c),
    }
}

pub fn scroll_look(c: &Colours) -> Bar {
    Bar { thumb: c.quiet.opacity(0.45), rail: c.quiet.opacity(0.1) }
}

/// The ground of a layer over the page.
pub fn sheet(c: &Colours) -> Div {
    div().rounded(px(16.)).bg(c.shelf).border_1().border_color(c.quiet.opacity(0.18)).text_color(c.text).shadow(vec![shadow(16., 48., 0.6)])
}

/// The name of a sign without words, under the mouse: `.tooltip(hint(t("..."), c))`.
pub fn hint(words: SharedString, c: &Colours) -> impl Fn(&mut Window, &mut App) -> AnyView + use<> {
    let (ground, text) = (c.well, c.text);
    tip(words, move |tip| tip.px(px(10.)).py(px(5.)).rounded(px(8.)).bg(ground).text_color(text).typeface(Face::Sans, 600., 14., 18.))
}

/// Words beside a place under the mouse: a chapter of the orbit, a piece of the day, a book of the shelf.
pub fn tag(c: &Colours) -> Div {
    div().flex().max_w_full().px(px(12.)).py(px(7.)).rounded(px(10.)).bg(c.well).text_color(c.text).shadow(vec![shadow(8., 24., 0.5)])
}

/// A sentence that says what happened, see `ui::Note`: in the middle of the window, so far over its foot. A long one grows upwards.
pub fn told(words: SharedString, seen: f32, foot: f32, c: &Colours) -> Div {
    let words = sheet(c).px(px(20.)).py(px(11.)).max_w(px(900.)).child(say(600., 16., 22., words));
    div().absolute().left(px(room().w / 2. - 450.)).bottom(px(foot)).w(px(900.)).flex().justify_center().opacity(seen).child(words)
}

/// Files are held above the window: what happens when they are let go.
pub fn files(book: usize) -> Div {
    let c = colours(book);
    let words = title(26., 34., t("ui.files")).text_color(c.title);
    let sheet = sheet(&c).px(px(32.)).py(px(20.)).child(words);
    div().bg(c.floor.opacity(0.75)).flex().items_center().justify_center().child(sheet)
}

// ----------------------------------------------------------------------------------------------------------------- buttons

/// A round button with a sign.
pub fn round_button(id: impl Into<ElementId>, d: &'static str, size: f32, c: &Colours) -> Stateful<Div> {
    let (quiet, text) = (c.quiet, c.text);
    div()
        .id(id)
        .size(px(size))
        .flex_none()
        .rounded(px(size / 2.))
        .occlude()
        .cursor_pointer()
        .text_color(quiet)
        .hover(move |s| s.bg(quiet.opacity(0.16)).text_color(text))
        .active(move |s| s.bg(quiet.opacity(0.26)))
        .flex()
        .items_center()
        .justify_center()
        .child(glyph(d, 20.))
}

/// A button with words on a ground of its own.
pub fn pill(id: impl Into<ElementId>, words: impl Into<SharedString>, c: &Colours) -> Stateful<Div> {
    let quiet = c.quiet;
    div()
        .id(id)
        .h(px(34.))
        .px(px(14.))
        .flex_none()
        .rounded(px(17.))
        .bg(quiet.opacity(0.14))
        .hover(move |s| s.bg(quiet.opacity(0.24)))
        .active(move |s| s.bg(quiet.opacity(0.32)))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(say(600., 15., 18., words).whitespace_nowrap())
}

/// The one button of a screen that is a lamp itself; its words come from the caller: `.child(say(700., 18., 22., ...))`.
pub fn lamp_button(id: impl Into<ElementId>, high: f32, c: &Colours) -> Stateful<Div> {
    let (lamp, light) = (c.lamp, c.title);
    div()
        .id(id)
        .h(px(high))
        .flex_none()
        .rounded(px(high / 2.))
        .bg(lamp)
        .text_color(c.ink)
        .hover(move |s| s.bg(lamp.mix(light, 0.45)))
        .active(move |s| s.bg(lamp.mix(black(), 0.12)))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
}

/// Words that can be chosen, one of several: a ground when they are.
pub fn tab(id: impl Into<ElementId>, words: impl Into<SharedString>, on: bool, c: &Colours) -> Stateful<Div> {
    let (well, quiet, text) = (c.well, c.quiet, c.text);
    div()
        .id(id)
        .h(px(34.))
        .px(px(13.))
        .flex_none()
        .rounded(px(17.))
        .flex()
        .items_center()
        .gap(px(7.))
        .cursor_pointer()
        // The chosen one has a hover as well, which changes nothing: gpui remembers what the mouse has left only as long as there is one, and
        // the last one would stay lit beside the new one until the mouse moves again.
        .map(|tab| match on {
            true => tab.bg(well).text_color(text).hover(|s| s),
            false => tab.text_color(quiet).hover(move |s| s.bg(quiet.opacity(0.12)).text_color(text)),
        })
        .child(steady(on, words))
}

/// The stars of a book of the shelf, to be set. Under the mouse all up to that one light up, every star lies in a box together with
/// those after it; the one that is there already takes all of them away.
pub fn rating(kit: &Kit, index: usize, size: f32, c: &Colours, cx: &App) -> Div {
    const GROUPS: [&str; 5] = ["star-1", "star-2", "star-3", "star-4", "star-5"];
    let given = kit.model.read(cx).shelf().books.get(index).map_or(0, |book| book.stars);
    let mut after = div();
    for n in (1..=5_u8).rev() {
        let (group, model, stars) = (GROUPS[n as usize - 1], kit.model.clone(), if n == given { 0 } else { n });
        let star = if n <= given {
            icon_on(24., STAR, size, 1.8, c.lamp, true).into_any_element()
        } else {
            // An icon takes its colour before it knows the mouse, so the lit one lies ready over the other.
            let lit = at(0., 0.).opacity(0.).group_hover(group, |s| s.opacity(1.)).child(icon_on(24., STAR, size, 1.8, c.title, true));
            div().relative().child(icon_on(24., STAR, size, 1.8, c.quiet, false)).child(lit).into_any_element()
        };
        let button = div()
            .id(("star", n as usize))
            .p(px(3.))
            .cursor_pointer()
            .child(star)
            .on_click(move |_, _, cx| model.update(cx, |model, cx| model.stars(index, stars, cx)));
        after = div().group(group).flex().child(button).child(after);
    }
    after.ml(px(-3.))
}

/// The menu of a book: its lines (`book_items`), and below them its stars.
pub fn book_menu(kit: &Kit, index: usize, items: Vec<Item>, c: &Colours, cx: &App) -> Div {
    let row = div().h(px(34.)).px(px(12.)).flex().items_center().justify_between().gap(px(18.)).child(t("ui.rating"));
    menu(&menu_look(c), items).child(row.child(rating(kit, index, 18., c, cx).mr(px(-3.))))
}

/// The field of a search with its sign: `.child(...)` adds what stands behind the words.
pub fn search_pill(field: Entity<Field>, width: f32, c: &Colours) -> Stateful<Div> {
    let (floor, well, quiet) = (c.floor, c.well, c.quiet);
    div()
        .id("search")
        .w(px(width))
        .h(px(34.))
        .px(px(12.))
        .rounded(px(17.))
        .bg(floor.mix(well, 0.55))
        .hover(move |s| s.bg(floor.mix(well, 0.8)))
        .occlude()
        .cursor_text()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().text_color(quiet).child(glyph(SEARCH, 17.)))
        .child(div().flex_1().min_w_0().child(field.clone()))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| field.update(cx, |field, cx| field.focus(window, cx)))
}

// ------------------------------------------------------------------------------------------------------- the window, covers

/// The sign of the program, a book on its orbit, with its corner at a place.
pub fn mark(x: f32, y: f32, c: &Colours) -> impl IntoElement + use<> {
    let mut mark = Drawing::at(x, y);
    mark.line(&circle(12., 12., 9.6), 1.6, c.quiet.opacity(0.75)).round(&arc(12., 12., 9.6, 0., 122.), 2.4, c.lamp).dot(
        (12., 12.),
        3.4,
        c.title,
    );
    Rc::new(mark).show()
}

/// The three places of the program in the bar that have a name; the settings have a sign at its other end.
const PLACES: [(&str, Screen); 3] =
    [("ui.nav.library", Screen::Library), ("ui.nav.reader", Screen::Reader), ("ui.nav.stats", Screen::Stats)];
/// The name of the program in the bar: where it begins, its size, the room behind it. Room beside the words of a place, and the width of
/// a button of the window.
const NAME: (f32, f32, f32) = (MARGIN + 34., 21., 22.);
const BESIDE: f32 = 13.;
const BUTTON: f32 = 46.;
/// From the right edge of the window to the sign of the settings, and the room that it takes there with the buttons of the window.
const SETTINGS: f32 = 3. * BUTTON + 6.;
const BESIDE_SETTINGS: f32 = SETTINGS + 40.;

/// The bar of the window, on every screen the same at the same place: the sign of the program, the three places, what a screen adds, the
/// settings, the buttons of the window. `seen`: how much of its light it has while it comes or goes. Its words are `say(600., 15., 18.)` in the colour
/// `text`.
pub fn top_bar(passage: &Passage, c: &Night, extra: Vec<AnyElement>, seen: f32, window: &Window, cx: &App) -> Div {
    // Every screen has this bar in every frame: here the shadows hear how much day it is.
    set_day(c.day);
    let place = |(key, screen): (&'static str, Screen)| {
        let (kit, here, text) = (passage.kit.clone(), passage.kit.screen == screen, c.text);
        let link = div().id(key).h(px(BAR)).px(px(BESIDE)).flex().items_center().occlude().child(steady(here, t(key)));
        if here {
            return link.text_color(c.text);
        }
        link.text_color(c.quiet).cursor_pointer().hover(move |s| s.text_color(text)).on_click(move |_, window, cx| match screen {
            // The screen knows which book is meant.
            Screen::Reader => window.dispatch_action(Box::new(keys::ToReader), cx),
            _ => kit.go(screen, window, cx),
        })
    };
    // The lamp stands under the place where one is.
    let middle = |screen: Screen| {
        if screen == Screen::Settings {
            return room().w - SETTINGS - 17.;
        }
        let mut from = NAME.0 + Face::Serif.width(400., "Orbit", cx) * NAME.1 + NAME.2;
        for (key, other) in PLACES {
            let wide = Face::Sans.width(700., &t(key), cx) * 15. + 2. * BESIDE;
            if other == screen {
                return from + wide / 2.;
            }
            from += wide;
        }
        from
    };
    let lamp = at(passage.bar_lamp(middle) - 2., BAR - 11.).size(px(4.)).rounded(px(2.)).bg(c.lamp);
    let name = title(NAME.1, 27., "Orbit").mr(px(NAME.2));
    let places = at(NAME.0, 0.).h(px(BAR)).flex().items_center().child(name).children(PLACES.map(place));
    let buttons = Caption { width: BUTTON, height: BAR, glyph: 17., ink: c.quiet.opacity(seen), under: c.well };
    let buttons = div().absolute().top_0().right_0().child(caption_buttons(buttons, window));
    let settings = {
        let (kit, here) = (passage.kit.clone(), passage.kit.screen == Screen::Settings);
        // The same press leads back.
        let press = move |_: &ClickEvent, window: &mut Window, cx: &mut App| match here {
            true => kit.back(window, cx),
            false => kit.go(Screen::Settings, window, cx),
        };
        let sign = round_button("settings", SLIDERS, 34., c).map(|sign| match here {
            true => sign.text_color(c.text),
            false => sign.tooltip(hint(t("ui.nav.settings"), c)),
        });
        div().absolute().top(px(7.)).right(px(SETTINGS)).child(sign.on_click(press))
    };
    let own = at(0., 0.).w_full().h(px(BAR)).opacity(seen).child(mark(MARGIN, 12., c));
    let own = own.child(places).child(lamp).child(settings).child(buttons);
    // What the screen adds comes and goes with it. The last of it, the sign of the clouds, stands on most screens at the same place.
    let (count, comes) = (extra.len(), passage.comes());
    let extra = extra.into_iter().enumerate().map(|(n, one)| {
        let stays = n + 1 == count && passage.keeps_sign();
        div().flex_none().opacity(if stays { 1. } else { comes }).child(one)
    });
    let extra = at(0., 0.).w_full().h(px(BAR)).pr(px(BESIDE_SETTINGS)).flex().items_center().justify_end().gap(px(8.)).children(extra);
    let bar = div()
        .size_full()
        .text_color(c.text)
        .typeface(Face::Sans, 600., 15., 18.)
        .child(drag_area(BAR))
        .child(extra.opacity(seen))
        .child(passage.steady(own));
    // Also while the layer of one of its buttons is open; a bar that comes or goes has its light from here.
    at(0., 0.).w_full().h(px(BAR)).child(if seen < 1. { bar.into_any_element() } else { awake(bar) })
}

/// The root of a screen: the night, what lies `under` everything, the bar with what this screen adds to it.
pub fn page(passage: &Passage, c: &Night, under: Option<AnyElement>, extra: Vec<AnyElement>, window: &Window, cx: &App) -> Stateful<Div> {
    // The paper of a book that closes here: the sky lies around it and not under it, or white paper would be grey for a moment.
    let sheet = passage.sheet();
    passage
        .kit
        .page()
        .map(|page| match sheet {
            Some(sheet) => page.children(sheet.around(c.sky, window)).child(sheet.show(None, window)),
            None => page.bg(sky(c)),
        })
        .text_color(c.text)
        .typeface(Face::Sans, 600., 15., 18.)
        .children(under)
        .child(top_bar(passage, c, extra, passage.bar_seen(), window, cx))
}

/// To the screen of reading, by the bar or by its key: the book that is the light here is read there. One that is not here leaves the one
/// that was read last.
pub fn to_reader(kit: &Kit, book: usize, window: &mut Window, cx: &mut App) {
    if !kit.read(book, None, window, cx) {
        kit.go(Screen::Reader, window, cx);
    }
}

/// A cover of this size; a drawn one for a book without a picture. A light one is turned down, or it would be a second lamp.
pub fn cover(kit: &Kit, index: usize, w: f32, h: f32, window: &Window, cx: &mut App) -> Div {
    picture(kit, index, (w, h), (w, h), palette::veil(index, false), window, cx)
}

/// The most general cover: `made` is the size its picture is cut for, `shown` that of this moment, `light` how much of it is seen.
pub fn picture(kit: &Kit, index: usize, made: (f32, f32), (w, h): (f32, f32), light: f32, window: &Window, cx: &mut App) -> Div {
    let (picture, own) = (art::cover(kit, index, made.0, made.1, window, cx), palette::own(index));
    let radius = if w > 60. { 3. } else { 2. };
    // What is turned down in the dark so that it does not outshine the open book is only a little paler by day.
    let day = day();
    let light = light.mix(1. - (1. - light) * 0.45, day);
    let picture = picture.map(|picture| img(picture).object_fit(ObjectFit::Fill).size_full().rounded(px(radius)).opacity(light));
    // A thin edge of light, so black covers do not sink into the night; by day one of ink, so white ones do not vanish in the paper.
    let line = own.text.opacity(0.2 * light).mix(own.room.opacity(0.16), day);
    let edge = at(0., 0.).size_full().rounded(px(radius)).border_1().border_color(line);
    let ground = own.floor.mix(own.paper, day);
    div().relative().flex_none().w(px(w)).h(px(h)).rounded(px(radius)).bg(ground).children(picture).child(edge)
}

/// Author and series in one line: "Leo Ostrow. Coast, book 1".
pub fn origin(book: &Book) -> SharedString {
    let series = book.series.as_ref().map(|series| match part(book) {
        Some(part) => fill("look.series.part", &[("series", series), ("part", &part)]),
        None => fill("look.series", &[("series", series)]),
    });
    after(&book.author, series.unwrap_or_default())
}

/// The author before something else, "Leo Ostrow. The lighthouse". Many files name nobody.
pub fn after(author: &str, words: SharedString) -> SharedString {
    match (author.is_empty(), words.is_empty()) {
        (true, _) => words,
        (false, true) => author.to_owned().into(),
        _ => fill("look.after", &[("author", author), ("what", &words)]),
    }
}

// ------------------------------------------------------------------------------------------------------ what a book can and is

/// What can be done with a book wherever one is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Doing {
    Read,
    Contents,
    About,
    Favorite,
}

/// The lines about a book under the right button of the mouse: whose they are, and the same words in the same order on every screen. `own` is
/// what only this screen knows. `act` closes the menu and does it.
pub fn book_items(book: &Book, own: Vec<Item>, act: impl Fn(Doing, &mut Window, &mut App) + Clone + 'static) -> Vec<Item> {
    let line = |key: &'static str, doing: Doing| {
        let act = act.clone();
        Item::new(t(key), move |window, cx| act(doing, window, cx))
    };
    let mut items = vec![
        Item::head(book.short.clone()),
        line(
            match book.state {
                State::Cloud | State::Gone => "ui.download",
                State::Finished => "ui.again",
                _ => "ui.read",
            },
            Doing::Read,
        )
        .on(book.state != State::Gone),
        line("ui.contents", Doing::Contents).on(book.here()),
        line("ui.about", Doing::About),
    ];
    items.extend(own);
    items.extend([Item::gap(), line(if book.favorite { "ui.favorite.off" } else { "ui.favorite.on" }, Doing::Favorite)]);
    items
}

pub fn toggle_favorite(kit: &Kit, book: usize, cx: &mut App) {
    kit.model.update(cx, |model, cx| {
        let on = model.shelf().books.get(book).is_some_and(|book| book.favorite);
        model.favorite(book, !on, cx);
    });
}

/// What the page about a book asks of the screen it lies on.
pub enum Asked {
    /// All books with these words: a tag.
    Find(SharedString),
}

/// What a book is in its series: "book 2", "volume 4"; nothing outside of a series.
pub fn part(book: &Book) -> Option<SharedString> {
    let key = if book.unit == Unit::Volume { "ui.volume" } else { "ui.book" };
    book.series.as_ref().and(book.number).map(|number| fill(key, &[("n", &numbers::decimal(number))]))
}

/// Whether a book calls itself a volume: a masculine word in Russian, and everything said about it follows.
pub fn is_volume(book: &Book) -> bool {
    book.unit == Unit::Volume && part(book).is_some()
}

/// Whether a book lies in the books folder: nothing has to be downloaded.
pub fn in_folder(book: &Book) -> bool {
    book.away.is_some_and(|away| away.folder)
}

/// How far a book is read, or where it lies; `sentence` when it stands alone.
pub fn state_words(book: &Book) -> SharedString {
    let volume = is_volume(book);
    match book.state {
        State::Unread => t(if volume { "ui.state.unread.volume" } else { "ui.state.unread" }),
        State::Finished => t(if volume { "ui.state.finished.volume" } else { "ui.state.finished" }),
        State::Cloud if in_folder(book) => t("ui.state.folder"),
        State::Cloud => names::within(book.away.unwrap_or_default()),
        State::Gone => t("ui.state.gone"),
        State::Reading => numbers::percent(book.percent),
    }
}

/// Of a book whose text is somewhere else.
pub fn not_here(book: &Book) -> SharedString {
    t(if is_volume(book) { "ui.not.here.volume" } else { "ui.not.here" })
}
