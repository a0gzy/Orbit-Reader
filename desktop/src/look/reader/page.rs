//! The pages: type, margins, running heads, the title of a chapter, folios, corners for bookmarks, the lamp of the automatic
//! reading, and how one page gives way to the next.
use super::{horizon::soft, *};
/// How the text is set, as the settings keep it.
pub use crate::prefs::Page as Type;
use crate::{
    prefs::{Columns, PageMargin, Paper as Sort, Turn},
    reader::{Light, Page, Turning},
    ui::scale::book_room,
};

/// From the text to the edge of the paper, when a book is seen as one; and so much higher than the text it is, closed.
const EDGE: f32 = 40.;
pub const AROUND: f32 = 60.;
/// Above the title of a chapter stands its number, large, or a word like "Prologue": size and line of the number, distance of both from
/// the top of the text, height of the line of the word, room under the title.
const NUMBER: (f32, f32) = (58., 54.);
const ABOVE_NUMBER: f32 = 4.;
const ABOVE_WORD: f32 = 26.;
const WORD: f32 = 32.;
const UNDER_TITLE: f32 = 52.;

pub const SMALLEST: f32 = 14.;
pub const LARGEST: f32 = 32.;

/// Fewer letters than this in a line of one of two pages are too few for words of ten: then one page is better.
const LETTERS: f32 = 40.;
/// Between paragraphs without an indent: something has to say where one begins.
const APART: f32 = 0.5;

/// Where the pages of a type stand in the window, and how large they are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    pub stand: Stand,
    pub width: f32,
    pub high: f32,
    pub pages: usize,
}

/// Whether Windows has a family of letters.
fn is_there(family: &str, cx: &App) -> bool {
    let (system, family) = (cx.text_system(), SharedString::from(family.to_owned()));
    let found = system.resolve_font(&font(family.clone()));
    system.get_font_for_id(found).is_some_and(|found| found.family == family)
}

/// What the settings of the page mean in the window.
impl Type {
    /// Family of the letters, and what their size has to be multiplied with. A family that the program does not carry is one of Windows;
    /// one that is not there any more is as if nothing had been chosen.
    pub fn letters(&self, cx: &App) -> (SharedString, f32) {
        let own = [Face::Serif, Face::Book, Face::Soft, Face::Sans].into_iter().find(|face| face.family() == self.face);
        match own {
            Some(face) => (face.family(), face.scale()),
            None if !self.face.is_empty() && is_there(&self.face, cx) => (self.face.clone().into(), 1.),
            None => (Face::Serif.family(), Face::Serif.scale()),
        }
    }

    /// Words written in these letters, for somebody who chooses among them.
    pub fn written(&self, size: f32, line: f32, words: SharedString, cx: &App) -> Div {
        let (family, scale) = self.letters(cx);
        div().font_family(family).font_weight(FontWeight(400.)).text_size(px(size * scale)).line_height(px(line)).child(words)
    }

    /// The same without what only changes the light on the page: two that are alike in this need no new pages.
    fn setting(&self) -> Self {
        Self { paper: Sort::default(), turn: Turn::default(), ..self.clone() }
    }

    /// The type somebody begins with, on the paper that he has.
    pub fn usual(&self) -> Self {
        Self { paper: self.paper, turn: self.turn, ..Self::default() }
    }

    pub fn is_usual(&self) -> bool {
        self.setting() == Self::default().setting()
    }

    /// Room between two paragraphs, in lines.
    pub fn apart(&self) -> f32 {
        if self.indent || self.space > 0. { self.space } else { APART }
    }

    /// From line to line.
    pub fn step(&self) -> f32 {
        (self.size * self.line).round()
    }

    /// Pages beside each other. Two where there is room for them: not in a window that is as high as wide, and not with letters so large
    /// that a line would have only a few words.
    fn pages(&self, room: Room) -> usize {
        let fits = || room.w / room.h >= 1.1 && self.widths(room, 2).0 / (self.size * 0.47) >= LETTERS;
        match self.columns {
            Columns::One => 1,
            Columns::Two => 2,
            Columns::Auto => 1 + fits() as usize,
        }
    }

    /// The page fills all space left by the outside margins and the gutter.
    fn widths(&self, room: Room, pages: usize) -> (f32, f32) {
        let gutter = if pages == 1 { 0. } else { PageMargin::Gutter.get(self) as f32 };
        let side = PageMargin::Side.get(self) as f32;
        (((room.w - 2. * side - gutter) / pages as f32).floor(), gutter)
    }

    /// Whole lines, as many as there is room for.
    pub fn high(&self, room: Room) -> f32 {
        let available = room.h - 2. * PageMargin::Vertical.get(self) as f32;
        (available / self.step()).floor() * self.step()
    }

    pub fn shape(&self, room: Room) -> Shape {
        let (pages, high) = (self.pages(room), self.high(room));
        let ((width, gutter), columns) = (self.widths(room, pages), pages as f32);
        // What is left under the last whole line goes to both ends.
        let stand = Stand {
            left: ((room.w - columns * width - (columns - 1.) * gutter) / 2.).round(),
            top: ((room.h - high) / 2.).floor(),
            step: width + gutter,
        };
        Shape { stand, width, high, pages }
    }

    /// Keep word positions relative to the page unchanged when the window fills the screen.
    fn on_screen(&self) -> Shape {
        let book = book_room();
        let mut shape = self.shape(book);
        shape.stand.left += (room().w - book.w) / 2.;
        shape.stand.top += (room().h - book.h) / 2.;
        shape
    }

    /// Whole lines for a title of this height and what stands above it: the text below stands in line with the page beside it.
    fn opening(&self, title: f32, above: f32) -> f32 {
        ((above + title + UNDER_TITLE) / self.step()).ceil() * self.step()
    }
}

/// So much of the running heads and numbers is left while somebody reads: they are printed on the page, not more.
const PALE: f32 = 0.34;

/// From the top of the text to the title of a chapter.
fn above(heading: &Heading) -> f32 {
    match heading.number {
        Some(_) => ABOVE_NUMBER + NUMBER.1,
        None if heading.label.is_empty() => ABOVE_WORD + 8.,
        None => ABOVE_WORD + WORD,
    }
}

/// Sizes of the title of a chapter: the first with room for it.
const TITLE: [(f32, f32, usize); 4] = [(38., 46., 1), (33., 42., 2), (27., 35., 3), (22., 29., 10)];

/// Book, type and room: what decides where a word stands.
type Key = (usize, Type, u32, u32);

/// Room above the first page of every chapter, reckoned once for a book and a type.
#[derive(Default)]
pub struct Openings {
    key: Option<Key>,
    heights: Rc<[f32]>,
}

/// The pages before a jump or in the setting before, while the new ones come up in their place.
pub struct Leap {
    from: Option<(Spread, Shape)>,
    /// The same text in another setting: it does not go before the other comes, both are there on the way.
    again: bool,
    /// How much of the old ones was seen when the new ones came.
    bright: f32,
    pub way: Ease,
    /// What was shown last, and for which book and type.
    last: Option<(Key, Shape, Spread)>,
}

impl Leap {
    pub fn new() -> Self {
        Self { from: None, again: false, bright: 1., way: Ease::new(1.), last: None }
    }

    /// How much is seen of the old pages and of the new ones.
    fn seen(&self) -> (f32, f32) {
        let way = self.way.at;
        match () {
            _ if self.from.is_none() => (0., 1.),
            _ if self.again => (self.bright * (1. - way), way),
            _ => (self.bright * (1. - way * 1.9).max(0.), ((way - 0.36) / 0.64).max(0.)),
        }
    }
}

/// Words over a page.
#[derive(PartialEq)]
struct Margin {
    page: usize,
    words: SharedString,
}

/// What the mouse finds beside the pages: a sign that shows which way they turn there.
pub struct Sides {
    pub right: bool,
    pub seen: Ease,
}

impl Reading {
    /// Where the pages stand that are seen now. While the text is set for another type, these are still the old ones.
    pub fn shape(&self) -> Shape {
        self.shown.on_screen()
    }

    /// The book that is open here, closed: it would lie on the right page, with its back in the fold.
    pub fn seat(&self) -> Option<Seat> {
        let (book, Shape { stand, high, pages, width }) = (self.book?, self.shape());
        let (high, two) = (high + AROUND, pages > 1);
        let fold = if two { room().w / 2. } else { stand.left - EDGE };
        let place = [fold, stand.top - AROUND / 2., high / 1.5, high];
        // Open it is as large as a page with its margins, and has the paper of the window.
        let right = stand.left + stand.step * (pages - 1) as f32 + width + EDGE;
        let page = [fold, stand.top - 44., right - fold, high + 28.];
        let lying = Some(Lying { page, two, paper: self.paper.target().heights(1.) });
        Some(Seat { book, place, open: 1., light: palette::veil(book, true), lying })
    }

    fn fitted(name: &str, width: f32, cx: &App) -> Fitted {
        Face::Serif.fit(300., name, width - 8., &TITLE, cx)
    }

    /// The name of a chapter. A text without chapters has one without a name of its own: that is the book itself.
    fn name_of(&self, heading: &Heading, cx: &App) -> SharedString {
        let shelf = self.kit.model.read(cx).shelf();
        let book = self.kit.reader.read(cx).book().and_then(|book| shelf.books.get(book));
        // Where one file holds a whole book with its chapters, its first line is the name of one of them.
        let whole = |book: &&Book| book.lines.len() < 2 || matches!(book.format.as_ref(), "TXT" | "MD");
        match book.filter(|book| book.chapters.len() == 1 && heading.label.is_empty()).filter(whole) {
            Some(book) => book.short.clone(),
            None => heading.name.clone(),
        }
    }

    fn openings(&mut self, cx: &App) -> Rc<[f32]> {
        let reader = self.kit.reader.read(cx);
        let Some(book) = reader.book() else { return Rc::new([]) };
        let key = Some((book, self.letters.setting(), book_room().w.to_bits(), book_room().h.to_bits()));
        if self.openings.key != key {
            let width = self.letters.shape(book_room()).width;
            let height = |(n, row): (usize, &Row)| {
                if !reader.begins(n, &row.heading.title()) {
                    return 0.;
                }
                let title = Self::fitted(&self.name_of(&row.heading, cx), width, cx);
                self.letters.opening(title.line * title.lines.len() as f32, above(&row.heading))
            };
            let heights = reader.chapters().iter().enumerate().map(height).collect();
            self.openings = Openings { key, heights };
        }
        self.openings.heights.clone()
    }

    pub fn style(&mut self, cx: &App) -> PageStyle {
        let heights = self.openings(cx);
        let (letters, paper, (family, scale)) = (&self.letters, self.sheet, self.letters.letters(cx));
        let shape = letters.shape(book_room());
        let drop_cap = Some(DropCap { family: Face::Serif.family(), weight: 400., lines: 2, gap: 7. });
        PageStyle {
            indent: if letters.indent { (letters.size * 1.47).round() } else { 0. },
            space: letters.apart(),
            justify: letters.justify,
            hyphens: letters.hyphens,
            columns: shape.pages,
            opening: Rc::new(move |chapter| heights.get(chapter).copied().unwrap_or(165.)),
            drop_cap,
            drop_ink: paper.title,
            quiet: paper.quiet,
            veil: paper.veil,
            turn: if letters.turn == Turn::Still { 0. } else { 0.24 },
            ..PageStyle::new(family, letters.size * scale, letters.step(), shape.width, shape.high, paper.print)
        }
    }

    /// Something in the margins of the page: a name above it, its number below.
    fn margin_words(&self, margin: &Margin, Shape { stand, width, .. }: Shape) -> Div {
        let words = title(15., 20., margin.words.clone()).truncate();
        at(stand.left + stand.step * margin.page as f32, stand.top - 32.)
            .w(px(width))
            .flex()
            .justify_center()
            .text_color(self.sheet.quiet)
            .opacity(self.uncovered(margin.page))
            .child(words)
    }

    /// How much is seen of a page: the left one comes when the inside of the cover that opens lies there.
    fn uncovered(&self, page: usize) -> f32 {
        self.passage.uncovers().filter(|_| page == 0 && self.shape().pages > 1).unwrap_or(1.)
    }

    /// Author and book over the left page, the chapter over the right. A single page alternates between them.
    fn margins(&self, spread: &Spread, shape: Shape, cx: &App) -> Vec<Margin> {
        let shelf = self.kit.model.read(cx).shelf();
        let book = self.kit.reader.read(cx).book().and_then(|book| shelf.books.get(book));
        let book = book.map(|book| after(&book.author, book.short.clone())).unwrap_or_default();
        // Another chapter may have begun in the middle of the file, and even of the page.
        let chapter = if spread.head == spread.heading { self.name_of(&spread.heading, cx) } else { spread.head.name.clone() };
        let heads = match shape.pages {
            1 => vec![if spread.opening() > 0. { book } else { chapter }],
            _ => vec![book, chapter],
        };
        // Where a chapter ends on the left there is no right page, and nothing over it.
        let heads = heads.into_iter().take(spread.pages.len().max(1)).enumerate();
        heads.map(|(page, words)| Margin { page, words }).collect()
    }

    /// They do not travel with the pages: what is the same on both stays, the rest changes in its place.
    fn show_margins(&self, now: &Spread, before: Option<(&Spread, Shape, f32)>, cx: &App) -> Vec<Div> {
        let shape = self.shape();
        let now = self.margins(now, shape, cx);
        let (old, place, way) = before.map_or((Vec::new(), shape, 1.), |(spread, old, way)| (self.margins(spread, old, cx), old, way));
        let stays = |words: &Margin| place == shape && old.contains(words) || before.is_none();
        let come = now.iter().map(|words| (words, shape, if stays(words) { 1. } else { (way * 2. - 1.).max(0.) }));
        let goes = |words: &&Margin| place != shape || !now.contains(words);
        let leave = old.iter().filter(goes).map(|words| (words, place, (1. - way * 2.).max(0.)));
        // They step back while somebody reads.
        let hint = self.note.get().map_or(0., |(_, share)| share);
        let rest = PALE.mix(1., self.calm.page_seen()) * (1. - hint);
        let show = |(words, shape, seen): (&Margin, Shape, f32)| self.margin_words(words, shape).opacity(rest * seen);
        come.chain(leave).filter(|words| words.2 > 0.).map(show).collect()
    }

    /// The title that opens a chapter.
    fn title_page(&self, spread: &Spread, Shape { stand, width, .. }: Shape, cx: &App) -> Option<Div> {
        let paper = self.sheet;
        (spread.opening() > 0.).then(|| {
            let (heading, fitted) = (&spread.heading, Self::fitted(&self.name_of(&spread.heading, cx), width, cx));
            let label = Some(&heading.label).filter(|label| heading.number.is_none() && !label.is_empty());
            // A chapter that is called "2" and nothing else does not say it twice.
            let named = heading.number.is_none_or(|number| *heading.name != number.to_string());
            // Without the coloured edges of ClearType at every size: beside the drop cap they would show.
            let name = soft_edges(f32::INFINITY, fitted.show(Face::Serif, 300.)).text_color(paper.title).text_center();
            at(stand.left, stand.top + above(heading))
                .w(px(width))
                .children(heading.number.map(|number| {
                    let number = figure(NUMBER.0, NUMBER.1, number.to_string()).text_color(paper.name2);
                    at(0., -NUMBER.1).w_full().flex().justify_center().child(number)
                }))
                .children(label.map(|label| {
                    let label = say(600., 16., 20., label.clone()).text_color(paper.quiet);
                    at(0., -WORD).w_full().flex().justify_center().child(label)
                }))
                .children(named.then_some(name))
                .opacity((1. - 0.36 * self.glow.at) * self.uncovered(0))
        })
    }

    /// The text of a spread with the title above it, `shift` beside its place.
    fn spread(&self, spread: &Spread, shape: Shape, shift: f32, seen: f32, cx: &App) -> Div {
        let (Shape { stand, width, .. }, reader, paper) = (shape, self.kit.reader.read(cx), self.sheet);
        let chosen = self.hit.and_then(|hit| reader.found().get(hit)).filter(|hit| hit.chapter == spread.chapter);
        let by_word = prefs(cx).reading.highlight_word;
        let current = reader.auto().filter(|auto| by_word && !auto.held);
        let mut lines = 0.;
        let pages = spread.pages.iter().enumerate().map(|(n, page)| {
            let mut tints: Vec<(Range<usize>, Hsla)> = reader
                .hits_on(page)
                .into_iter()
                .map(|chars| {
                    let strong = chosen.is_some_and(|hit| hit.chars == chars);
                    (chars, paper.lamp.opacity(if strong { 0.5 } else { 0.2 }))
                })
                .collect();
            // The words that are being marked, or that the menu speaks about.
            if let Some(chosen) = self.chosen().filter(|chosen| chosen.chapter == page.chapter()) {
                tints.push((chosen.chars.clone(), paper.lamp.opacity(0.3)));
            }
            if let Some(word) = current.filter(|word| {
                word.page == n && page.holds(word.start) && self.lamp_page == Some((spread.chapter, spread.chars().start, n))
            }) {
                tints.push((word.start..word.end, paper.lamp.opacity(0.38)));
            }
            let light = (!by_word && self.glow.at > 0.).then_some(Light { line: self.line.at - lines, dim: 0.42 * self.glow.at });
            lines += page.lines() as f32;
            let page = at(stand.left + stand.step * n as f32, stand.top).w(px(width)).child(reader.lit_page(page, &tints, light));
            page.opacity(self.uncovered(n))
        });
        at(shift, 0.).size_full().opacity(seen).children(self.title_page(spread, shape, cx)).children(pages.collect::<Vec<_>>())
    }

    /// Notices when other pages stand there without having been turned: they come up softly, wherever the jump came from. The same when
    /// the text is set anew: the old pages stay until it is, and then one goes over into the other.
    pub fn follow_leaps(&mut self, window: &Window, cx: &App) {
        let reader = self.kit.reader.read(cx);
        if reader.is_set() && self.shown != self.letters {
            self.shown = self.letters.clone();
        }
        let shape = self.shape();
        let key = reader.book().map(|book| (book, self.shown.setting(), room().w.to_bits(), room().h.to_bits()));
        let now = key.zip(reader.spread()).map(|(key, spread)| (key, shape, spread));
        if let (Some((key, _, new)), Some((before, place, old))) = (&now, &self.leap.last) {
            let pages = |spread: &Spread| spread.numbers.first().copied().unwrap_or(0);
            // Pages that are leafed through quickly follow each other and need nothing.
            let far = pages(new).abs_diff(pages(old)) > shape.pages;
            let moved = (new.chapter, new.chars().start) != (old.chapter, old.chars().start);
            let here = (key.0, key.2, key.3) == (before.0, before.2, before.3);
            let again = key.1 != before.1;
            if here && (again || far && moved) && reader.turning().is_none() {
                // One that is on its way itself goes on from there.
                let bright = if self.leap.again && self.leap.way.moving() { self.leap.seen().1.max(0.4) } else { 1. };
                let time = Duration::from_millis(if again { 150 } else { 220 });
                let mut way = Ease::new(0.).time(time).curve(curve::both);
                way.to(1.);
                self.leap = Leap { from: Some((old.clone(), *place)), again, bright, way, last: None };
                window.request_animation_frame();
            }
        }
        if reader.turning().is_some() || !self.leap.way.moving() {
            self.leap.from = None;
        }
        self.leap.last = now;
    }

    /// The pages at rest, or on their way: the old one leaves in the direction of reading and the new one follows it.
    pub fn pages(&self, window: &Window, cx: &App) -> Vec<Div> {
        let (reader, shape) = (self.kit.reader.read(cx), self.shape());
        let Some(turning) = reader.turning() else {
            let Some(spread) = reader.spread() else { return Vec::new() };
            let ((old, new), before) = (self.leap.seen(), self.leap.from.as_ref());
            let mut pages = self.show_margins(&spread, before.map(|(from, place)| (from, *place, self.leap.way.at)), cx);
            pages.extend(before.map(|(from, place)| self.spread(from, *place, 0., old, cx)));
            pages.push(self.spread(&spread, shape, 0., new, cx));
            return pages;
        };
        window.request_animation_frame();
        let Turning { from, to, forward, pulled, .. } = &turning;
        let (way, side) = (turning.way(), if *forward { -1. } else { 1. });
        // Under the hand it goes with the hand, otherwise it only shows the direction, or not even that.
        let (leaves, comes) = match self.letters.turn {
            _ if *pulled => (shape.stand.step, shape.stand.step * 0.4),
            Turn::Fade => (0., 0.),
            _ => (46., 46.),
        };
        let mut pages = self.show_margins(to, Some((from, shape, way)), cx);
        pages.push(self.spread(from, shape, side * leaves * way, (1. - way * 1.9).max(0.), cx));
        pages.push(self.spread(to, shape, -side * comes * (1. - way), ((way - 0.36) / 0.64).max(0.), cx));
        pages
    }

    // ---- The light --------------------------------------------------------------------------------------------------

    /// Moves the light to the line that is read now. The lamp in the outer margin goes down with it; to the other page it does
    /// not fly across the text, it goes out here and comes up there.
    pub fn follow_light(&mut self, cx: &App) {
        let reader = self.kit.reader.read(cx);
        let auto = reader.auto().zip(reader.spread());
        // While it waits the page is as bright as any other, only the pale lamp keeps the place.
        let bright = auto.as_ref().map_or(0., |(auto, _)| if auto.held { 0.4 } else { 1. });
        self.glow.to(if bright == 1. { 1. } else { 0. });
        self.lamp_seen.to(bright);
        let Some((auto, spread)) = auto else { return };
        let before: usize = spread.pages.iter().take(auto.page).map(|page| page.lines()).sum();
        let line = (before + auto.line) as f32;
        let Some(area) = spread.pages.get(auto.page).and_then(|page| page.line(auto.line)) else { return };
        let page = Some((spread.chapter, spread.chars().start, auto.page));
        let y = area.y + area.h / 2.;
        if std::mem::replace(&mut self.lamp_page, page) != page || self.lamp_seen.at <= 0. {
            self.lamp_seen.set(0.);
            self.lamp_seen.to(bright);
            self.lamp_y.set(y);
        }
        if (self.line.at - line).abs() > 1.5 {
            self.line.set(line)
        } else {
            self.line.to(line)
        }
        self.lamp_y.to(y);
    }

    pub fn lamp(&self) -> Option<Div> {
        let (_, _, page) = self.lamp_page.filter(|_| self.lamp_seen.at > 0.)?;
        let (Shape { stand, width, pages, .. }, paper) = (self.shape(), self.paper.at);
        // On a single page the outer margin is the right one.
        let left = page == 0 && pages == 2;
        let inset = (stand.left / 2.).min(34.);
        let x = if left { stand.left - inset } else { stand.left + stand.step * page as f32 + width + inset };
        let mut lamp = Drawing::new();
        // The same dot as on the arc.
        let (at, seen) = ((x, stand.top + self.lamp_y.at), self.lamp_seen.at);
        lamp.dot(at, 11., paper.lamp.opacity(0.2 * seen)).dot(at, 4.6, paper.lamp.opacity(seen));
        Some(div().absolute().top_0().left_0().size_full().child(Rc::new(lamp).show()))
    }

    // ---- What the hand finds around the pages ------------------------------------------------------------------------

    /// Flags in the upper outer corners: pale ones that wait for a press, bright ones on marked pages.
    pub fn corners(&self, cx: &App) -> Vec<Div> {
        let (Shape { stand, width, pages, .. }, paper, seen) = (self.shape(), self.paper.at, self.calm.top_seen());
        let reader = self.kit.reader.read(cx);
        let Some(spread) = reader.spread() else { return Vec::new() };
        // While the page turns, a flag of the old one goes out and one of the new one comes up.
        let before = reader.turning().map(|turning| (turning.way(), turning.from.pages));
        let is_marked = |pages: &[Rc<Page>], n: usize| pages.get(n).is_some_and(|page| reader.marks_on(page).next().is_some());
        let corner = |n: usize| {
            let page = &spread.pages[n];
            let marks: Vec<Place> = reader.marks_on(page).map(|mark| mark.place).collect();
            let place = Place { chapter: page.chapter(), offset: page.chars().start };
            let marked = !marks.is_empty();
            // A new one comes down into its place and shines for a moment; while somebody reads it is as pale as the numbers then.
            let new = if self.struck.0.is_some_and(|place| marks.contains(&place)) { self.struck.1.at } else { 0. };
            let now = if marked { 1. } else { 0. };
            let lit = before.as_ref().map_or(now, |(way, pages)| if is_marked(pages, n) { 1. } else { 0. }.mix(now, *way));
            let left = n == 0 && pages == 2;
            let x = if left { stand.left - 58. } else { stand.left + stand.step * n as f32 + width + 18. };
            let x = x.clamp(0., room().w - 40.);
            let toggle = self.kit.reader.clone();
            let press = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                toggle.update(cx, |reader, cx| match marked {
                    true => marks.iter().for_each(|mark| reader.set_mark(*mark, false, cx)),
                    false => reader.set_mark(place, true, cx),
                })
            };
            let sign = |on: bool, y: f32, share: f32| {
                let colour = if on { paper.lamp } else { paper.quiet };
                at(8., y).opacity(share).child(icon_on(24., FLAG, 24., 1.7, colour, on))
            };
            let bright = PALE.mix(1., seen.max(soft(new, 0., 0.5)));
            let flag = div()
                .id(("corner", n))
                .size(px(40.))
                .rounded(px(20.))
                .occlude()
                .cursor_pointer()
                .hover(|s| s.bg(paper.quiet.opacity(0.14)))
                .child(sign(false, 8., 0.6 * seen * (1. - lit)))
                .child(sign(true, 8. - 12. * soft(new, 0.88, 1.), bright * lit * (1. - soft(new, 0.94, 1.))))
                .tooltip(paper.hint(t(if marked { "ui.mark.off" } else { "ui.mark.on" })))
                .on_click(press);
            at(x, (stand.top - 40.).max(80.)).child(flag)
        };
        // A flag that is not seen cannot be pressed by accident.
        let old = |n: usize| before.as_ref().is_some_and(|(_, pages)| is_marked(pages, n));
        (0..spread.pages.len()).filter(|&n| seen > 0. || is_marked(&spread.pages, n) || old(n)).map(corner).collect()
    }

    /// Which margin the mouse is in, where a press turns the page.
    pub fn side_at(&self, x: f32, y: f32) -> Option<bool> {
        let Shape { stand, high, .. } = self.shape();
        let right = room().w - stand.left;
        let beside = (stand.top..stand.top + high).contains(&y);
        (beside && !(stand.left - 6. ..right + 6.).contains(&x) && (0. ..room().w).contains(&x)).then_some(x > right)
    }

    /// Whether a press on the page would do something there: enlarge a picture, move the light of the automatic reading.
    pub fn answers(&self, x: f32, y: f32, cx: &App) -> bool {
        let (stand, reader) = (self.shape().stand, self.kit.reader.read(cx));
        let Some(spread) = reader.spread().filter(|_| !self.layer.is_open()) else { return false };
        let lit = reader.auto().is_some();
        spread.pages.iter().enumerate().any(|(n, page)| {
            let (x, y) = (x - stand.left - stand.step * n as f32, y - stand.top);
            page.picture(x, y).is_some() || lit && page.hit(x, y).is_some()
        })
    }

    /// The word under a point of the window, without the signs around it.
    pub fn word_at(&self, x: f32, y: f32, cx: &App) -> Option<Chosen> {
        let (stand, spread) = (self.shape().stand, self.kit.reader.read(cx).spread()?);
        spread.pages.iter().enumerate().find_map(|(n, page)| {
            let offset = page.hit(x - stand.left - stand.step * n as f32, y - stand.top)?;
            Some(Chosen::of(page, page.word_near(offset)))
        })
    }

    /// The whole paragraph around some words.
    pub fn paragraph_of(&self, chosen: &Chosen, cx: &App) -> Option<Chosen> {
        let spread = self.kit.reader.read(cx).spread().filter(|spread| spread.chapter == chosen.chapter)?;
        spread.pages.first().map(|page| Chosen::of(page, page.paragraph(chosen.chars.clone())))
    }

    /// Under the end of marked words, as a point of the window: there their menu opens.
    pub fn under(&self, chosen: &Chosen, cx: &App) -> Option<Point<Pixels>> {
        let (stand, spread) = (self.shape().stand, self.kit.reader.read(cx).spread()?);
        let ends = |(n, page): (usize, &Rc<Page>)| Some((n, *page.bands(chosen.chars.clone()).last()?));
        let (n, end) = spread.pages.iter().enumerate().rev().find_map(ends)?;
        Some(point(px(stand.left + stand.step * n as f32 + end.x + end.w + 2.), px(stand.top + end.y + end.h + 6.)))
    }

    pub fn side_sign(&self) -> Option<Div> {
        let (seen, paper) = (self.sides.seen.at, self.paper.at);
        let Shape { stand, high, .. } = self.shape();
        let middle = stand.left / 2.;
        let x = if self.sides.right { room().w - middle } else { middle };
        let y = stand.top + high / 2.;
        let d = if self.sides.right { AFTER } else { BEFORE };
        (seen > 0.).then(|| {
            let radius = middle.min(24.);
            let round =
                div().size(px(2. * radius)).rounded(px(radius)).bg(paper.quiet.opacity(0.14)).flex().items_center().justify_center();
            at(x - radius, y - radius).opacity(seen).text_color(paper.text).child(round.child(glyph(d, 26.)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::Width;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    const SKETCH: Room = Room { w: 1440., h: 900. };

    #[test]
    fn the_usual_type_is_that_of_the_sketch() {
        let letters = Type::default();
        assert_eq!((letters.step(), letters.widths(SKETCH, 2)), (33., (600., 64.)));
        let stand = Stand { left: 88., top: 70., step: 664. };
        assert_eq!(letters.shape(SKETCH), Shape { stand, width: 600., high: 759., pages: 2 });
        // A number and a title in one line, in two.
        let chapter = above(&Heading { number: Some(12), ..Default::default() });
        assert_eq!((letters.opening(46., chapter), letters.opening(84., chapter)), (165., 198.));
        assert_eq!(letters.opening(46., above(&Heading::default())), 132.);
    }

    #[test]
    fn maximising_and_fullscreen_only_scale_the_spread() {
        use crate::ui::scale::{follow, scale};
        let page = Type::default();
        for (w, h) in [(1440., 900.), (1350., 680.), (1080., 1000.)] {
            follow(w, h, false, false, true);
            let (before, initial) = (page.on_screen(), scale());
            for height in [1032., 1080., 1032.] {
                follow(1920., height, true, true, true);
                let shown = page.on_screen();
                assert!(scale() > initial);
                assert_eq!((shown.pages, shown.width, shown.high), (before.pages, before.width, before.high));
                assert_eq!(shown.stand.step, before.stand.step);
                assert!(shown.stand.left >= before.stand.left && shown.stand.top >= before.stand.top);
                assert!((shown.stand.top * 2. + shown.high - room().h).abs() < 1.1);
                follow(1920., height, false, true, false);
                assert_eq!(page.shape(book_room()), before);
            }
            follow(w, h, false, false, true);
            assert_eq!(page.on_screen(), before);
            assert_eq!(scale(), initial);
        }
    }

    #[test]
    fn margins_survive_a_restart_and_an_extreme_setting_still_fits() {
        let old: Type = serde_json::from_str(r#"{"width":"wide"}"#).unwrap();
        assert_eq!(old.shape(SKETCH).stand.left, 32.);
        let mut page = Type { columns: Columns::Two, ..old };
        for margin in PageMargin::ALL {
            margin.set(&mut page, u16::MAX);
        }
        let saved = serde_json::to_string(&page).unwrap();
        let restored: Type = serde_json::from_str(&saved).unwrap();
        assert_eq!(page, restored);
        let shape = restored.shape(SKETCH);
        assert_eq!((shape.stand.left, shape.stand.step - shape.width), (320., 160.));
        assert!(shape.stand.top >= 160. && shape.width >= 320. && shape.high > 500.);
    }

    #[test]
    fn the_footer_fits_below_the_last_line_at_minimum_margins() {
        for size in [SMALLEST, 19., LARGEST] {
            let mut page = Type { size, ..Type::default() };
            PageMargin::Vertical.set(&mut page, 0);
            for h in 900..1000 {
                let shape = page.shape(Room { h: h as f32, ..SKETCH });
                assert!(shape.stand.top + shape.high + 4. <= h as f32 - bar::FOOTER);
            }
        }
    }

    #[test]
    fn every_choice_leaves_its_margins() {
        for room in [SKETCH, Room { w: 1674., h: 900. }, Room { w: 1440., h: 1200. }] {
            for size in [SMALLEST, 19., 25., LARGEST] {
                for n in 0..18 {
                    let width = [Width::Narrow, Width::Normal, Width::Wide][n / 3 % 3];
                    let columns = if n < 9 { Columns::One } else { Columns::Two };
                    let letters = Type { size, line: [1.52, 1.74, 1.98][n % 3], width, columns, ..Type::default() };
                    let Shape { stand, width, high, pages } = letters.shape(room);
                    let end = stand.left + stand.step * (pages - 1) as f32 + width;
                    let margin = PageMargin::Side.get(&letters) as f32;
                    assert!(stand.left >= margin && end <= room.w - margin, "{letters:?} in {room:?}: {stand:?}");
                    let vertical = letters.vertical as f32;
                    assert!(
                        stand.top >= vertical && stand.top + high <= room.h - vertical && high > room.h - 2. * vertical - letters.step()
                    );
                }
            }
        }
    }

    #[test]
    fn two_pages_stand_beside_each_other_where_there_is_room() {
        let pages = |size: f32, w: f32, h: f32| Type { size, ..Type::default() }.shape(Room { w, h }).pages;
        // The usual sizes of the window, and one page in a window as high as wide.
        assert_eq!([(1440., 900.), (1674., 900.), (1440., 1200.)].map(|(w, h)| pages(19., w, h)), [2; 3]);
        assert_eq!(pages(19., 1440., 1376.), 1);
        // Letters so large that a line of half a window would have only a few words.
        assert_eq!([14., 25., LARGEST].map(|size| pages(size, 1440., 900.)), [2, 2, 1]);
    }

    #[test]
    fn a_paragraph_is_always_seen_to_begin() {
        let letters = |indent: bool, space: f32| Type { indent, space, ..Type::default() }.apart();
        assert_eq!((letters(true, 0.), letters(true, 0.5), letters(false, 1.), letters(false, 0.)), (0., 0.5, 1., APART));
        let other = Type { paper: Sort::Day, turn: Turn::Fade, ..Type::default() };
        assert!(other.is_usual() && !Type { hyphens: false, ..other.clone() }.is_usual() && other.usual() == other);
    }
}
