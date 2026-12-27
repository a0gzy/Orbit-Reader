//! A living piece of page: the right page of the open book as the reader shows it, set by the same setter with the settings of this
//! moment, in its real size and at its real place in the window. It has a reader of its own for the one chapter, which tells nobody
//! where it is and counts nothing. Another setting is set in the background, and the new page comes up in the place of the old one.
use super::*;
use crate::{
    book::{Chapter, Heading, Mark, Place},
    model::Texts,
    prefs::{Page, PageMargin, Turn},
    reader::{self as pages, DropCap, Link, Opened, PageStyle, Read, Spread, Store},
};
use orbit_core::{books::TocEntry, shelf::StoredChapter};
use std::{rc::Rc, sync::Arc};

/// The sheet: its left edge seen from the middle of the window, its top, the least room beside a single page on it.
const FROM_MIDDLE: f32 = -16.;
const TOP: f32 = 60.;
const BESIDE: f32 = 52.;
/// Where the name over the page and the number under it stand in the reader.
const HEAD: f32 = 70.;
const FOLIO: f32 = 711.;
/// A chapter with fewer words is a cover or a motto: another one shows the letters better. So does another page than one with a picture.
const LEAST: usize = 90;
const LEAST_ON_PAGE: usize = 45;
/// So many pages are looked at for one with enough words.
const LOOKS: usize = 8;
/// Sizes of the title of a chapter, as the reader has them, and of the number above it.
const TITLE: [(f32, f32, usize); 3] = [(38., 46., 1), (33., 42., 2), (27., 35., 3)];
const NUMBER: (f32, f32) = (58., 54.);

/// Where the text stands in the window.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Area {
    x: f32,
    y: f32,
    width: f32,
    high: f32,
}

impl Area {
    /// Scale the margins into the preview sheet, keeping the actual font and whole lines.
    fn of(page: &Page, room: Room) -> Self {
        let shape = page.shape(room);
        let (left, wide) = sheet_of(room);
        let scale = (wide - BESIDE) * shape.pages as f32 / room.w;
        let width = (shape.width * scale).floor();
        let x = if shape.pages == 1 { left + (wide - width) / 2. } else { left + 24. + scale * PageMargin::Gutter.get(page) as f32 / 2. };
        let inset = (PageMargin::Vertical.get(page) - 48) as f32 * 0.65;
        let available = room.bottom(FOLIO) - HEAD - 44.;
        let high = ((available - 2. * inset) / page.step()).floor() * page.step();
        Self { x: x.round(), y: HEAD + 32. + ((available - high) / 2.).floor(), width, high }
    }
}

/// Two settings that make the same pages.
fn alike(then: &Page, now: &Page) -> bool {
    *then == Page { paper: then.paper, turn: then.turn, ..now.clone() }
}

/// Left edge and width of the sheet.
fn sheet_of(room: Room) -> (f32, f32) {
    let left = room.w / 2. + FROM_MIDDLE;
    (left, room.w - MARGIN - left)
}

/// One chapter for a reader that nobody reads in.
struct OneChapter {
    id: String,
    chapters: Rc<[Chapter]>,
    /// Headings inside of it.
    toc: Arc<[TocEntry]>,
    offset: usize,
    store: Arc<dyn Store>,
}

impl Link for OneChapter {
    fn open(&self, _: usize, _: &App) -> Option<Opened> {
        let (id, chapters, toc, store) = (self.id.clone(), self.chapters.clone(), self.toc.clone(), self.store.clone());
        Some(Opened { id, chapters, toc, place: (0, self.offset).into(), store })
    }

    fn marks(&self, _: usize, _: &App) -> Rc<[Mark]> {
        Rc::new([])
    }

    fn speed(&self, _: usize, _: &App) -> u32 {
        200
    }

    fn moved(&self, _: usize, _: Place, _: &mut App) {}

    fn mark(&self, _: usize, _: Place, _: bool, _: SharedString, _: &mut App) {}

    fn count(&self, _: usize, _: Read, _: &mut App) {}
}

/// Its text: a chapter of a book of the shelf, and whether that has a title there.
struct FromShelf(Texts, usize, bool);

impl Store for FromShelf {
    fn chapter(&self, _: usize) -> Result<StoredChapter, String> {
        let stored = self.0.chapter(self.1)?;
        Ok(if self.2 { stored } else { StoredChapter { title: String::new(), ..stored } })
    }

    fn picture(&self, file: &str) -> Result<Vec<u8>, String> {
        self.0.picture(file)
    }
}

/// Some words of our own while there is no book.
struct Ours(String);

impl Store for Ours {
    fn chapter(&self, _: usize) -> Result<StoredChapter, String> {
        Ok(StoredChapter { text: self.0.clone(), ..Default::default() })
    }

    fn picture(&self, file: &str) -> Result<Vec<u8>, String> {
        Err(format!("no picture {file}"))
    }
}

/// Book by its id, chapter, character: what the sheet shows.
type Of = (String, Place);

/// The number that the reader has under this page, and the setting it was counted for. From the pages of the chapter then and now follows about
/// which one it has in another setting: nobody counts a whole book for a slider.
struct Folio {
    number: usize,
    set: Page,
    /// Pages of the book before this chapter, and those of the chapter.
    then: Option<(usize, usize)>,
}

impl Folio {
    /// The number for the page of its chapter that is seen now, and whether it is counted or guessed. `same`: in the setting of then.
    fn now(&self, same: bool, page: usize, pages: usize) -> Option<(usize, bool)> {
        let (before, all) = self.then?;
        let before = if same { before } else { (before as f32 * pages as f32 / all.max(1) as f32).round() as usize };
        Some((before + page, same))
    }
}

/// The page that is seen, and where it stands.
struct Leaf {
    spread: Spread,
    area: Area,
}

impl Leaf {
    fn is(&self, spread: &Spread) -> bool {
        self.spread.pages.len() == spread.pages.len() && self.spread.pages.iter().zip(&spread.pages).all(|(a, b)| Rc::ptr_eq(a, b))
    }
}

pub struct Piece {
    of: Option<Of>,
    reader: Option<Entity<pages::Reader>>,
    heading: Heading,
    /// Characters of its chapter.
    chars: usize,
    /// Room above the first page of its chapter, for the title.
    opening: f32,
    folio: Option<Folio>,
    shown: Option<Leaf>,
    before: Option<Leaf>,
    way: Ease,
    /// Another page was asked for that shall be there at once.
    at_once: bool,
    /// How many more pages may be looked at.
    looks: usize,
    paper: Ease<Paper>,
    /// How far the sheet has come up over the horizon.
    pub rise: Ease,
    _drawn: Option<Subscription>,
}

impl Piece {
    pub fn new(paper: Paper) -> Self {
        Self {
            of: None,
            reader: None,
            heading: Heading::default(),
            chars: 0,
            opening: 0.,
            folio: None,
            shown: None,
            before: None,
            way: Ease::new(1.).time(Duration::from_millis(230)).curve(curve::both),
            at_once: false,
            looks: 0,
            paper: Ease::new(paper).time(Duration::from_millis(360)).curve(curve::both),
            rise: Ease::new(0.).time(Duration::from_millis(560)).curve(weighty),
            _drawn: None,
        }
    }

    /// The place that the reader has on his right page, or where the book was left. A chapter of pictures gives way to the next with text.
    fn place(kit: &Kit, cx: &App) -> Option<(usize, Place)> {
        let (shelf, reader) = (kit.model.read(cx).shelf(), kit.reader.read(cx));
        let here = |index: &usize| shelf.books.get(*index).is_some_and(Book::here);
        let index = [Some(kit.chosen.get()), reader.book(), Some(shelf.current)].into_iter().flatten().find(here)?;
        let book = &shelf.books[index];
        let seen = reader.spread().filter(|_| reader.book() == Some(index));
        let seen = seen.and_then(|spread| spread.pages.last().map(|page| Place { chapter: page.chapter(), offset: page.chars().start }));
        let place = seen.unwrap_or(book.place);
        let words = |chapter: usize| book.chapters.get(chapter).map_or(0, |chapter| chapter.words);
        if words(place.chapter) >= LEAST {
            return Some((index, place));
        }
        let chapters = 0..book.chapters.len();
        let next = chapters.clone().skip(place.chapter).chain(chapters).find(|&chapter| words(chapter) >= LEAST);
        Some((index, next.map_or(place, |chapter| (chapter, 0).into())))
    }

    /// Takes the page that the reader shows now: when somebody comes here. Afterwards it is turned only by hand.
    pub fn open(&mut self, kit: &Kit, cx: &mut Context<Settings>) {
        let (found, shelf) = (Self::place(kit, cx), kit.model.read(cx).shelf());
        let found = found.and_then(|(index, place)| {
            let (book, texts, reader) = (&shelf.books[index], kit.model.read(cx).texts(index)?, kit.reader.read(cx));
            let chapter = book.chapters.get(place.chapter)?.clone();
            let titled = reader.book() != Some(index) || reader.begins(place.chapter, &chapter.heading.title());
            Some((book.id.clone(), place, chapter, texts, titled))
        });
        let mut toc = Vec::new();
        let (of, heading, chars, words, store): (Of, _, _, _, Arc<dyn Store>) = match found {
            Some((id, place, chapter, texts, titled)) => {
                let own = texts.toc.iter().filter(|line| line.chapter == place.chapter);
                toc.extend(own.map(|line| TocEntry { chapter: 0, ..line.clone() }));
                let store = Arc::new(FromShelf(texts, place.chapter, titled));
                ((id, place), chapter.heading, chapter.chars, chapter.words, store)
            }
            None => {
                let text = t("settings.sample").replace(" / ", "\n\n");
                (Of::default(), Heading::default(), text.chars().count(), LEAST, Arc::new(Ours(text)))
            }
        };
        let main = kit.reader.read(cx);
        self.opening = main.opening(of.1.chapter);
        // Its number is known when the reader shows this very page and has counted the book.
        let is_seen = |spread: &Spread| spread.pages.last().is_some_and(|page| page.chapter() == of.1.chapter && page.holds(of.1.offset));
        let folio = main.spread().filter(is_seen).filter(|_| main.left().exact).and_then(|spread| spread.numbers.last().copied());
        self.folio = folio.map(|number| Folio { number, set: prefs(cx).page.clone(), then: None });
        self.looks = LOOKS;
        let known = self.of.replace(of.clone()) == Some(of.clone());
        if let Some(reader) = self.reader.as_ref().filter(|_| known) {
            // It may have been turned the last time. One that has shown nothing yet has no style and begins at its place anyway.
            if self.shown.is_some() {
                self.at_once = true;
                reader.update(cx, |reader, cx| reader.go((0, of.1.offset), cx));
            }
            return;
        }
        let chapters = Chapter::list([(heading.clone(), chars, words)]);
        let link = OneChapter { id: of.0, chapters, toc: toc.into(), offset: of.1.offset, store };
        let reader = cx.new(|cx| {
            let mut reader = pages::Reader::new(Rc::new(link), None, None);
            reader.open(0, None, cx);
            reader
        });
        self._drawn = Some(cx.observe(&reader, |_, _, cx| cx.notify()));
        (self.reader, self.shown, self.before, self.heading, self.chars) = (Some(reader), None, None, heading, chars);
    }

    /// As the reader has it (`Reading::style`), for one page.
    fn style(&self, page: &Page, area: &Area, cx: &App) -> PageStyle {
        let (paper, opening, (family, scale)) = (&self.paper.at, self.opening, page.letters(cx));
        PageStyle {
            indent: if page.indent { (page.size * 1.47).round() } else { 0. },
            space: page.apart(),
            justify: page.justify,
            hyphens: page.hyphens,
            columns: 1,
            opening: Rc::new(move |_| opening),
            drop_cap: Some(DropCap { family: Face::Serif.family(), weight: 400., lines: 2, gap: 7. }),
            drop_ink: paper.title,
            quiet: paper.quiet,
            veil: paper.veil,
            turn: if page.turn == Turn::Still { 0. } else { 0.24 },
            ..PageStyle::new(family, page.size * scale, page.step(), area.width, area.high, paper.print)
        }
    }

    /// Once in a frame: how the page shall be, and what has come of it.
    pub fn follow(&mut self, page: &Page, book: usize, cx: &mut Context<Settings>) {
        self.paper.to(page.paper.paper(book));
        let Some(main) = self.reader.clone() else { return };
        let area = Area::of(page, room());
        let style = self.style(page, &area, cx);
        main.update(cx, |reader, cx| reader.set_style(style, cx));
        let reader = main.read(cx);
        let turned = reader.turning().map(|turning| turning.to);
        let turns = turned.is_some();
        // While another face is being set there is nothing to show: the old page stays.
        let Some(spread) = turned.or_else(|| reader.spread()) else { return };
        // The number belongs to the page of the reader: which one of its chapter that is has to be known before another page is looked for.
        let (left, seen) = (reader.left(), self.has_place(&spread));
        if let Some(folio) = self.folio.as_mut().filter(|folio| folio.then.is_none() && left.exact && seen && alike(&folio.set, page)) {
            folio.then = Some((folio.number.saturating_sub(left.page), left.pages));
        }
        let next = spread.pages.first().filter(|page| page.words() < LEAST_ON_PAGE).map(|page| page.chars().end);
        if let Some(next) = next.filter(|_| self.looks > 0) {
            // Behind the last page comes the first one again.
            let next = if self.looks > 1 && next < self.chars { next } else { 0 };
            self.looks -= 1;
            main.update(cx, |reader, cx| reader.go((0, next), cx));
            return cx.notify();
        }
        self.looks = 0;
        let Some(shown) = &mut self.shown else {
            self.shown = Some(Leaf { spread, area });
            return;
        };
        if shown.is(&spread) {
            // The same page in a window of another size may stand elsewhere.
            if (shown.area.width, shown.area.high) == (area.width, area.high) {
                shown.area = area;
            }
            return;
        }
        let old = std::mem::replace(shown, Leaf { spread, area });
        // One change goes over softly. Many of them, under a hand that pulls, are there at once.
        if turns || std::mem::take(&mut self.at_once) || self.way.moving() {
            (self.before, self.way.at) = (None, 1.);
            self.way.set(1.);
        } else {
            self.before = Some(old);
            self.way.set(0.);
            self.way.to(1.);
        }
    }

    /// Whether these pages have the place where the reader is.
    fn has_place(&self, spread: &Spread) -> bool {
        self.of.as_ref().is_some_and(|of| spread.chars().contains(&of.1.offset))
    }

    /// Turns a page, to show how that looks. After the last one comes the first again.
    pub fn turn(&mut self, forward: bool, still: bool, cx: &mut Context<Settings>) {
        let Some(reader) = self.reader.clone().filter(|_| self.shown.is_some()) else { return };
        self.at_once = still;
        reader.update(cx, |reader, cx| {
            if !(if forward { reader.next(cx) } else { reader.prev(cx) }) && forward {
                reader.go((0, 0), cx);
            }
        });
    }

    /// Where the hand can turn it: the sheet as far as it stands over the ground.
    pub fn hand() -> [f32; 4] {
        let ((left, wide), room) = (sheet_of(room()), room());
        [left, TOP, wide, horizon(room).at(left + wide).min(horizon(room).at(left)) - TOP]
    }

    fn page(&self, leaf: &Leaf, shift: f32, seen: f32, cx: &App) -> Option<Div> {
        let (reader, page, area, paper) = (self.reader.as_ref()?.read(cx), leaf.spread.pages.first()?, leaf.area, &self.paper.at);
        let name = (leaf.spread.opening() > 0.).then(|| {
            let fitted = Face::Serif.fit(300., &self.heading.name, area.width - 8., &TITLE, cx);
            let number = self.heading.number.map(|number| figure(NUMBER.0, NUMBER.1, number.to_string()).text_color(paper.name2));
            let name = soft_edges(f32::INFINITY, fitted.show(Face::Serif, 300.)).text_center().text_color(paper.title);
            at(area.x, area.y + 4.).w(px(area.width)).flex().flex_col().items_center().children(number).child(name)
        });
        let text = at(area.x, area.y).child(reader.page(page, &[]));
        Some(at(shift, 0.).size_full().opacity(seen).children(name).child(text))
    }

    /// The pages: one, or two while one gives way to the other.
    fn pages(&self, turn: Turn, window: &Window, cx: &App) -> Vec<Div> {
        let turning = self.reader.as_ref().and_then(|reader| reader.read(cx).turning());
        if let (Some(turning), Some(shown)) = (turning, &self.shown) {
            window.request_animation_frame();
            let (way, far) = (turning.way(), if turn == Turn::Slide { 46. } else { 0. });
            let from = Leaf { spread: turning.from.clone(), area: shown.area };
            let leaves = self.page(&from, -far * way, (1. - way * 1.9).max(0.), cx);
            let comes = self.page(shown, far * (1. - way), ((way - 0.36) / 0.64).max(0.), cx);
            return leaves.into_iter().chain(comes).collect();
        }
        // The same text in another setting: both are there on the way, or the sheet would be empty for a moment.
        let way = self.way.at;
        let before = self.before.as_ref().filter(|_| way < 1.).and_then(|leaf| self.page(leaf, 0., 1. - way, cx));
        let shown = self.shown.as_ref().and_then(|leaf| self.page(leaf, 0., way, cx));
        before.into_iter().chain(shown).collect()
    }

    /// The sheet, as far as it has come up from behind the ground that lies before it.
    pub fn sheet(&self, page: &Page, window: &Window, cx: &App) -> Option<Div> {
        let up = self.rise.at;
        if up <= 0. {
            return None;
        }
        let (paper, (left, wide), high) = (&self.paper.at, sheet_of(room()), room().h - TOP);
        let light = paper.sky[0].l > 0.5;
        let bound = page.shape(room()).pages > 1;
        // The other half of the book lies behind the left edge: the page goes down into the fold there.
        let dark = if light { paper.quiet.opacity(0.3) } else { black().opacity(0.42) };
        let fold = linear_gradient(90., linear_color_stop(dark, 0.), linear_color_stop(dark.opacity(0.), 1.));
        let fold = bound.then(|| at(0., 0.).w(px(74.)).h_full().rounded_l(px(6.)).bg(fold));
        let round = if bound { 6. } else { 14. };
        let ground = at(left, TOP)
            .w(px(wide))
            .h(px(high))
            .rounded_l(px(round))
            .rounded_r(px(14.))
            .bg(paper.sky(1.))
            .border_1()
            .border_color(paper.quiet.opacity(if light { 0.1 } else { 0.2 }))
            .shadow(vec![shadow(18., 60., 0.4)])
            .children(fold);
        let area = Area::of(page, room());
        let head = title(15., 20., self.heading.name.clone()).truncate().text_color(paper.quiet);
        let opens = self.shown.as_ref().is_some_and(|leaf| leaf.spread.opening() > 0.);
        let head = (!opens).then(|| at(area.x, HEAD).w(px(area.width)).flex().justify_center().child(head));
        // In another setting it is only guessed, and pale as in the reader then.
        let left = self.reader.as_ref().map(|reader| reader.read(cx).left());
        let folio = self.folio.as_ref().zip(left).and_then(|(folio, left)| {
            let same = alike(&folio.set, page);
            // Before the chapter was counted the number of the reader stands there, under his own page and no other.
            let own = same && folio.then.is_none() && self.shown.as_ref().is_some_and(|leaf| self.has_place(&leaf.spread));
            folio.now(same, left.page, left.pages).or(own.then_some((folio.number, true)))
        });
        let folio = folio.map(|(number, sure)| {
            let number = figure(18., 20., number.to_string()).text_color(paper.quiet).opacity(if sure { 1. } else { 0.4 });
            at(area.x, room().bottom(FOLIO)).w(px(area.width)).flex().justify_center().child(number)
        });
        let all = at(0., ((1. - up) * high * 0.9).round()).size_full();
        let all = all.child(ground).children(head).children(self.pages(page.turn, window, cx)).children(folio);
        Some(all)
    }
}

impl Moves for Piece {
    fn step(&mut self) -> bool {
        let more = self.way.step() | self.paper.step() | self.rise.step();
        if !self.way.moving() {
            self.before = None;
        }
        more
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::{Columns, Width};
    use crate::samples::{check, headless};
    use std::prelude::v1::test;

    const SKETCH: Room = Room { w: 1440., h: 900. };

    #[test]
    fn the_preview_leaves_room_for_the_header_and_folio() {
        let page = Page::default();
        let area = Area::of(&page, SKETCH);
        assert!(area.y >= HEAD + 24. && area.y + area.high <= FOLIO - 8.);
        let inset = Area::of(&Page { vertical: 140, side: Some(200), ..page }, SKETCH);
        assert!(inset.width < area.width && inset.high < area.high && inset.y > area.y);
    }

    #[test]
    fn a_number_in_another_setting_is_a_good_guess() {
        // Page 390 of the book is the fifth of a chapter with twenty; with larger letters the chapter has thirty, and it is the seventh.
        let folio = Folio { number: 390, set: Page::default(), then: Some((385, 20)) };
        assert_eq!(
            (folio.now(true, 5, 20), folio.now(true, 6, 20), folio.now(false, 7, 30)),
            (Some((390, true)), Some((391, true)), Some((585, false)))
        );
        assert_eq!(Folio { then: None, ..folio }.now(false, 7, 30), None);
        assert!(
            alike(&Page::default(), &Page { turn: Turn::Fade, ..Page::default() })
                && !alike(&Page::default(), &Page { size: 20., ..Page::default() })
        );
    }

    /// The setter of the reader makes the page of one chapter, begins it where it is told to, and stays there in another setting.
    #[test]
    fn a_page_of_one_chapter_stays_at_its_place() {
        headless(async move |cx| {
            let text = crate::samples::prose().join("\n\n");
            let (long, offset) = (text.chars().count(), text.chars().count() / 2);
            check!(long > 4000, "too little to read: {long}");
            let chapters = Chapter::list([(Heading::default(), long, 900)]);
            let link = OneChapter { id: "one".into(), chapters, toc: Arc::new([]), offset, store: Arc::new(Ours(text)) };
            let reader = cx.update(|cx| cx.new(|_| pages::Reader::new(Rc::new(link), None, None)));
            let mut places = Vec::new();
            for size in [19., 24., 19.] {
                let style = PageStyle { columns: 1, turn: 0., ..PageStyle::new("Georgia", size, size * 1.7, 500., 300., gpui::black()) };
                cx.update(|cx| {
                    reader.update(cx, |reader, cx| {
                        reader.set_style(style, cx);
                        reader.open(0, None, cx);
                    })
                });
                for _ in 0..200 {
                    if cx.update(|cx| reader.read(cx).is_there() && reader.read(cx).spread().is_some()) {
                        break;
                    }
                    cx.background_executor().timer(Duration::from_millis(10)).await;
                }
                let spread = cx.update(|cx| reader.read(cx).spread()).ok_or("no page")?;
                check!(spread.pages.len() == 1 && spread.pages[0].holds(offset), "size {size}: {:?} without {offset}", spread.chars());
                check!(spread.pages[0].words() > 20, "size {size}: {} words", spread.pages[0].words());
                places.push(spread.chars());
            }
            check!(places[0] == places[2] && places[1].len() < places[0].len(), "{places:?}");
            Ok(())
        });
    }

    #[test]
    fn every_page_has_room_on_the_sheet_and_every_width_is_another_one() {
        for room in [SKETCH, Room { w: 1674., h: 900. }, Room { w: 1440., h: 1200. }] {
            let (left, wide) = sheet_of(room);
            for (columns, size) in [Columns::One, Columns::Two].into_iter().flat_map(|columns| [14., 19., 26.].map(|size| (columns, size)))
            {
                let widths = [Width::Narrow, Width::Normal, Width::Wide].map(|width| {
                    let area = Area::of(&Page { columns, size, width, ..Page::default() }, room);
                    assert!(area.x >= left + 30. && area.x + area.width <= left + wide - 24., "{columns:?} {size} {width:?}: {area:?}");
                    area.width
                });
                assert!(widths[0] < widths[1] && widths[1] < widths[2] || size > 25., "{columns:?} {size}: {widths:?}");
            }
        }
    }
}
