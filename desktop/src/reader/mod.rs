//! The reader: the text of a book on pages, the place in it, turning, search, bookmarks, automatic reading, and the count of
//! what was read. A screen draws all that; nothing here knows colours apart from those it is given.
//!
//! ```ignore
//! // A screen, in `render`. The same style again costs nothing.
//! kit.set_style(style, cx);
//! let r = kit.reader.read(cx);
//! match (r.turning(), r.spread()) {
//!     (Some(turn), _) => { /* draw turn.from and turn.to */ window.request_animation_frame() }
//!     (None, Some(spread)) => { /* for each page: r.page(page, &tints), as wide and high as the style says */ }
//!     (None, None) => { /* the first chapter is on its way: an empty page for a frame or two */ }
//! }
//! ```
//!
//! | file | |
//! |---|---|
//! | `text` | a chapter as blocks: paragraphs, headings, breaks, pictures; the signs a printer would use |
//! | `accent` | what stands out in a paragraph: italics, bold, raised figures, signs of footnotes |
//! | `shape`, `bidi` | letters into glyphs; Arabic and Hebrew, which are written from the right |
//! | `lines` | paragraphs into lines |
//! | `pages` | lines onto pages |
//! | `set` | all of that for a chapter: every letter in its place; `set/forms`: tables, lists, programs |
//! | `paint` | a page on the screen, and which character is under a point |
//! | `pictures`, `vector`, `source` | pictures, drawings and texts of the open book |
//! | `notes` | the words behind the sign of a footnote |
//! | `behind` | where the story ends and only notes and sources follow |
//! | `numbers`, `search`, `auto`, `count` | page numbers, search, automatic reading, counting: arithmetic with tests |
//! | `words` | small words, abbreviations, names of parts, from `text/reader.json` |
//! | `types` | what the reader gives to the screen, and what it wants from it and from the library |
//! | here, `going`, `showing`, `light`, `job` | the reader itself: open and set, turn and go, show, read by itself and count, work for threads |
mod accent;
mod auto;
mod behind;
mod bidi;
mod count;
mod going;
mod job;
mod light;
mod lines;
mod memo;
mod notes;
mod numbers;
mod pages;
mod paint;
mod pictures;
mod search;
mod set;
mod shape;
mod showing;
mod source;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_support;
mod text;
mod types;
mod vector;
mod wheel;
mod words;

pub use {
    auto::{Auto, FASTEST, SLOWEST, stepped},
    behind::behind,
    count::Read,
    light::auto_words,
    notes::Footnote,
    paint::{Light, Page},
    search::{Hit, MOST},
    set::DropCap,
    source::Store,
    types::*,
    wheel::Wheel,
};

use crate::{
    book::{Chapter, Line as Entry, Mark, Measure, Place, contents, letters, minutes, sums},
    ui::{meter::give_way, now, rest, since},
};
use auto::{Line, Step, Walk};
use count::Counter;
use gpui::*;
use job::{Job, Quiet};
use memo::Memo;
use numbers::Numbers;
use paint::Inks;
use pictures::Pictures;
use search::Query;
use set::{Layout, Look, Set};
use source::Texts;
use std::{
    collections::HashSet,
    ops::Range,
    path::PathBuf,
    pin::Pin,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

impl EventEmitter<Finished> for Reader {}
impl EventEmitter<Rests> for Reader {}

/// The reader waits this long for a chapter that is not set yet, rather than showing the old page for one more frame. Before
/// the first page of a book there is nothing that could stand still: then it is better to come with the page. For the same page in another
/// setting nobody waits: a hand pulls the size, and the old page is as good for a moment.
const PATIENCE: Duration = Duration::from_millis(14);
const FIRST_PATIENCE: Duration = Duration::from_millis(70);
/// After so many turned pages nobody goes back to where he jumped from.
const SETTLED: usize = 5;
/// Chapters that stay set.
const KEPT: usize = 6;
/// Pages that follow each other faster than this are leafed through: they change without a movement.
const LEAFING: Duration = Duration::from_millis(170);

/// Pages on the screen: a chapter and its left page.
#[derive(Clone)]
struct Seen {
    /// The setting they belong to.
    era: u64,
    set: Arc<Set>,
    left: usize,
    pages: Vec<Rc<Page>>,
}

impl Seen {
    fn words(&self) -> usize {
        self.pages.iter().map(|p| p.words()).sum()
    }

    fn start(&self) -> Place {
        Place { chapter: self.set.chapter, offset: self.pages.first().map_or(0, |p| p.chars().start) }
    }

    fn end(&self) -> usize {
        self.pages.last().map_or(0, |p| p.chars().end)
    }
}

/// What is to be shown.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    At(Place),
    /// The last pages of a chapter.
    EndOf(usize),
}

impl Goal {
    fn chapter(self) -> usize {
        match self {
            Goal::At(place) => place.chapter,
            Goal::EndOf(chapter) => chapter,
        }
    }
}

/// How the reader comes there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    /// The same place in another setting.
    Again,
    Jump,
    /// From this part of the movement on: a page that was pulled is half turned already.
    Turn {
        forward: bool,
        from: f32,
    },
}

struct Turn {
    from: Seen,
    to: Seen,
    forward: bool,
    /// The movement goes from here to there, `to` is 0 for a page that falls back.
    start: f32,
    goal: f32,
    began: Instant,
    length: Duration,
}

struct Open {
    key: usize,
    id: String,
    chapters: Rc<[Chapter]>,
    measure: Measure,
    texts: Arc<Texts>,
    marks: Rc<[Mark]>,
    /// The first chapter behind the story.
    behind: Option<usize>,
    /// The contents as the book has them, and for every line how many chapters stand before it: names over others are none.
    lines: Rc<[Entry]>,
    before: Vec<usize>,
}

pub struct Reader {
    link: Rc<dyn Link>,
    book: Option<Open>,
    style: Option<PageStyle>,
    layout: Arc<Layout>,
    openings: Arc<[f32]>,
    /// Counts books and settings; what was begun for an older one is thrown away.
    era: u64,
    now: Arc<AtomicU64>,
    quiet: Quiet,
    place: Place,
    seen: Option<Seen>,
    /// Shown as soon as its chapter is set.
    wanted: Option<(Goal, How)>,
    sets: Vec<Arc<Set>>,
    busy: HashSet<usize>,
    turn: Option<Turn>,
    pull: Option<(Seen, bool, f32)>,
    /// How far the hand pulls the last page, behind which there is none.
    past: f32,
    turned: Option<Instant>,
    numbers: Numbers,
    memo: Memo,
    survey: Option<Task<()>>,
    pictures: Pictures,
    gallery: Option<Rc<[Illustration]>>,
    indexing: Option<Task<()>>,
    /// Where the reader was before he jumped. `offered`: no jump of his own led away from there. And what the library knows of it.
    back: Option<Place>,
    offered: bool,
    told: Option<Place>,
    /// Pages turned since then.
    since: usize,
    rows: std::cell::RefCell<Option<showing::Contents>>,
    list: std::cell::RefCell<Option<showing::Contents>>,
    pieces: std::cell::RefCell<Option<showing::Contents>>,
    query: SharedString,
    hits: Vec<Hit>,
    searching: Option<Task<()>>,
    asked: notes::Asked,
    /// Words a minute as measured, and what the reader has chosen for the light.
    speed: u32,
    chosen: Option<u32>,
    walk: Option<Walk>,
    pacer: Option<Task<()>>,
    /// Nobody sees the book any more; the light ran until then, and goes on when somebody is back.
    away: bool,
    ran: bool,
    /// When a hand has done something last, and the page it was.
    hand: (Instant, Place),
    counter: Counter,
    teller: Option<Task<()>>,
}

impl Reader {
    /// `memory`: a file where page numbers are remembered from one start to the next. `speed`: words a minute that were chosen
    /// for the automatic reading before; without them it goes as fast as this reader reads.
    pub fn new(link: Rc<dyn Link>, memory: Option<PathBuf>, speed: Option<u32>) -> Self {
        Self {
            link,
            book: None,
            style: None,
            layout: Default::default(),
            openings: Arc::new([]),
            era: 0,
            now: Default::default(),
            quiet: Quiet::default(),
            place: Place::default(),
            seen: None,
            wanted: None,
            sets: Vec::new(),
            busy: HashSet::new(),
            turn: None,
            pull: None,
            past: 0.,
            turned: None,
            numbers: Numbers::default(),
            memo: Memo::new(memory),
            survey: None,
            pictures: Pictures::default(),
            gallery: None,
            indexing: None,
            back: None,
            offered: false,
            told: None,
            since: 0,
            rows: Default::default(),
            list: Default::default(),
            pieces: Default::default(),
            query: SharedString::default(),
            hits: Vec::new(),
            searching: None,
            asked: Default::default(),
            speed: 0,
            chosen: speed,
            walk: None,
            pacer: None,
            away: false,
            ran: false,
            hand: (now(), Place::default()),
            counter: Counter::default(),
            teller: None,
        }
    }

    // ---- Book and style ---------------------------------------------------------------------------------------------

    /// Opens a book of the library where it was left, or at a place: then `back` leads to where it was left. A book that is open already
    /// stays as it is.
    pub fn open(&mut self, book: usize, at: Option<Place>, cx: &mut Context<Self>) {
        if self.book.as_ref().is_some_and(|b| b.key == book) {
            if let Some(at) = at {
                self.go(at, cx);
            }
            return;
        }
        let Some(opened) = self.link.open(book, cx) else { return };
        if opened.chapters.is_empty() {
            return;
        }
        self.tell(0, cx);
        self.stop_auto(cx);
        self.search("", cx);
        self.asked = Default::default();
        let measure = Measure::new(&opened.chapters);
        let lines = contents::lines(&opened.chapters, &opened.toc, &measure);
        let texts = Arc::new(Texts::new(opened.store, opened.chapters.len(), opened.toc));
        self.pictures.open(Some(texts.clone()), cx);
        (self.gallery, self.indexing) = (None, None);
        self.place = measure.clamp(at.unwrap_or(opened.place));
        self.speed = self.link.speed(book, cx);
        // Nobody wants to go back to a book that was not begun.
        self.back = at.map(|_| measure.clamp(opened.place)).filter(|place| *place != self.place && *place != Place::default());
        (self.offered, self.told) = (false, None);
        self.since = 0;
        self.seen = None;
        self.wanted = None;
        let (marks, behind) = (self.link.marks(book, cx), behind::behind(&opened.chapters, &lines));
        let before = sums(lines.iter().map(|line| usize::from(!line.over)));
        self.book = Some(Open { key: book, id: opened.id, chapters: opened.chapters, measure, texts, marks, behind, lines, before });
        self.touched();
        self.set_anew(true, cx);
        if at.is_some() {
            self.report(cx);
            self.tell_back(true, cx);
        }
    }

    /// The open book was read anew, or is not here any more: opens this one, at the place the library has. When only more is known about its
    /// words the page stays before the eyes until it is set once more. A book without a text here leaves the reader without one.
    pub fn reopen(&mut self, book: usize, cx: &mut Context<Self>) {
        let lengths = |chapters: &[Chapter]| chapters.iter().map(|chapter| chapter.chars).collect::<Vec<_>>();
        if let (Some(new), Some(old)) = (self.link.open(book, cx), &mut self.book)
            && (old.key, &old.id) == (book, &new.id)
            && lengths(&old.chapters) == lengths(&new.chapters)
        {
            old.lines = contents::lines(&new.chapters, &new.toc, &old.measure);
            old.before = sums(old.lines.iter().map(|line| usize::from(!line.over)));
            old.texts = Arc::new(Texts::new(new.store, new.chapters.len(), new.toc));
            self.pictures.open(Some(old.texts.clone()), cx);
            (self.gallery, self.indexing) = (None, None);
            old.behind = behind::behind(&new.chapters, &old.lines);
            old.chapters = new.chapters;
            self.asked = Default::default();
            for rows in [&self.rows, &self.list, &self.pieces] {
                rows.take();
            }
            self.memo.forget(&new.id);
            self.set_anew(false, cx);
            return cx.notify();
        }
        self.tell(0, cx);
        self.stop_auto(cx);
        (self.book, self.seen, self.wanted, self.back, self.told) = (None, None, None, None, None);
        self.pictures.open(None, cx);
        (self.gallery, self.indexing) = (None, None);
        self.open(book, None, cx);
        cx.notify();
    }

    /// Index of the open book.
    pub fn book(&self) -> Option<usize> {
        self.book.as_ref().map(|b| b.key)
    }

    /// Another size, width, number of columns, colour. The place stays, also through many changes and back again. The same
    /// style again costs nothing, so a screen may say it with every frame.
    pub fn set_style(&mut self, style: PageStyle, cx: &mut Context<Self>) {
        let layout = style.layout();
        let same = *self.layout == layout && self.openings_for(&style) == *self.openings;
        let colours = |s: &PageStyle| (s.ink, s.quiet, s.drop_ink, s.veil);
        let recoloured = self.style.as_ref().map(colours) != Some(colours(&style));
        self.style = Some(style);
        if same && (self.seen.is_some() || self.wanted.is_some()) {
            if recoloured {
                cx.notify();
            }
            return;
        }
        self.layout = Arc::new(layout);
        self.set_anew(false, cx);
    }

    fn openings_for(&self, style: &PageStyle) -> Vec<f32> {
        let chapters = self.book.as_ref().map_or(0, |b| b.chapters.len());
        (0..chapters).map(|n| (style.opening)(n)).collect()
    }

    /// The text must be set again: another book or another page. `empty`: the old pages are not to be seen meanwhile.
    fn set_anew(&mut self, empty: bool, cx: &mut Context<Self>) {
        self.era += 1;
        self.now.store(self.era, Ordering::Relaxed);
        self.sets.clear();
        self.busy.clear();
        self.turn = None;
        self.pull = None;
        self.survey = None;
        let (Some(book), Some(style)) = (&self.book, &self.style) else { return };
        let measure = book.measure.clone();
        self.openings = self.openings_for(style).into();
        let key = Memo::key(&book.id, &self.layout, &self.openings);
        match self.memo.recall(&key).filter(|pages| pages.len() == measure.chapters()) {
            Some(pages) => self.numbers = Numbers::exact(&pages),
            None => {
                self.guess(&measure);
                self.count_pages(key, cx);
            }
        }
        // A turn that waits for its chapter goes on, everything else shows the same place again. While the text is read by
        // itself, that is the line with the light.
        let place = self.lit().unwrap_or(self.place);
        if empty {
            self.seen = None;
        }
        let wanted = self.wanted.filter(|w| w.1 != How::Again).unwrap_or((self.goal_of(place), How::Again));
        self.want(wanted.0, wanted.1, cx);
    }

    /// Numbers of pages before the book was set: from the letters of the chapters, and from how the chapters fell out that
    /// are set already.
    fn guess(&mut self, measure: &Measure) {
        let layout = &self.layout;
        let rows = layout.rows() as f32;
        // Letters are about half as wide as high, and a quarter of the lines of a story are not full. A chapter loses the
        // opening and, on average, half a page at its end; a guess is rounded up, which gives the half page back.
        let lost = self.openings.first().map_or(0., |o| o / layout.line / rows);
        let known: Vec<(usize, usize)> = self.sets.iter().map(|s| (s.chapter, s.sheets.len())).collect();
        let letters: usize = known.iter().map(|k| measure.length(k.0)).sum();
        let pages: f32 = known.iter().map(|k| (k.1 as f32 - lost - 0.5).max(0.2)).sum();
        let fits = if letters > 9000 { letters as f32 / pages } else { rows * layout.width / layout.size * 1.9 * 0.76 };
        self.numbers = Numbers::guess(measure, &known, fits, lost);
    }

    /// Sets the whole book once in the background, only to count its pages.
    fn count_pages(&mut self, key: String, cx: &mut Context<Self>) {
        let Some(job) = self.job(cx) else { return };
        self.survey = Some(cx.spawn(async move |this, cx| {
            // Not for a size that is passed by on the way to another one.
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let pages = cx.background_executor().spawn_with_priority(Priority::Low, async move { job.survey() }).await;
            let Some(pages) = pages else { return };
            this.update(cx, |this, cx| {
                this.numbers = Numbers::exact(&pages);
                this.memo.remember(key, pages, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// Somebody goes to another place, and its text is not set yet.
    pub fn is_going(&self) -> bool {
        self.wanted.is_some_and(|(_, how)| how != How::Again)
    }

    /// What is to be seen is there: the wanted page is set, its pictures are drawn.
    pub fn is_there(&self) -> bool {
        self.wanted.is_none() && self.pictures.ready()
    }

    // ---- Setting ----------------------------------------------------------------------------------------------------

    fn job(&self, cx: &App) -> Option<Job> {
        let book = self.book.as_ref()?;
        Some(Job {
            texts: book.texts.clone(),
            layout: self.layout.clone(),
            openings: self.openings.clone(),
            system: cx.text_system().clone(),
            era: self.era,
            now: self.now.clone(),
            quiet: self.quiet.clone(),
        })
    }

    fn ready(&mut self, chapter: usize) -> Option<Arc<Set>> {
        let n = self.sets.iter().position(|s| s.chapter == chapter)?;
        // The last one used is the last one to go.
        let set = self.sets.remove(n);
        self.sets.push(set.clone());
        Some(set)
    }

    fn keep(&mut self, set: Set) -> Arc<Set> {
        let set = Arc::new(set);
        self.sets.retain(|s| s.chapter != set.chapter);
        self.sets.push(set.clone());
        let extra = self.sets.len().saturating_sub(KEPT);
        self.sets.drain(..extra);
        if !self.numbers.exact
            && let Some(measure) = self.book.as_ref().map(|b| b.measure.clone())
        {
            self.guess(&measure);
        }
        set
    }

    /// The set chapter, if it is there or is ready in a moment; otherwise it comes later.
    fn fetch(&mut self, chapter: usize, urgent: bool, cx: &mut Context<Self>) -> Option<Arc<Set>> {
        if let Some(set) = self.ready(chapter) {
            return Some(set);
        }
        if self.busy.contains(&chapter) {
            return None;
        }
        let job = self.job(cx).filter(|job| chapter < job.texts.len())?;
        let era = self.era;
        self.busy.insert(chapter);
        let priority = if urgent { Priority::High } else { Priority::Medium };
        let task = cx.background_executor().spawn_with_priority(priority, async move { job.set(chapter, !urgent) });
        let patience = match self.wanted {
            _ if self.seen.is_none() => FIRST_PATIENCE,
            Some((_, How::Again)) => Duration::ZERO,
            _ => PATIENCE,
        };
        let rest: Pin<Box<dyn Future<Output = Option<Set>>>> = if urgent {
            match give_way(|| cx.foreground_executor().block_with_timeout(patience, task)) {
                Ok(set) => {
                    self.busy.remove(&chapter);
                    return set.map(|set| self.keep(set));
                }
                Err(rest) => Box::pin(rest),
            }
        } else {
            Box::pin(task)
        };
        cx.spawn(async move |this, cx| {
            let set = rest.await;
            this.update(cx, |this, cx| {
                if this.era != era {
                    return;
                }
                this.busy.remove(&chapter);
                if let Some(set) = set {
                    this.keep(set);
                    this.settle(cx);
                }
            })
            .ok();
        })
        .detach();
        None
    }

    fn page_of(&self, set: &Arc<Set>, index: usize, cx: &Context<Self>) -> Rc<Page> {
        Rc::new(Page::new(set.clone(), index, self.pictures.clone(), cx.entity_id()))
    }

    fn seen_at(&self, set: &Arc<Set>, page: usize, cx: &Context<Self>) -> Seen {
        let left = left_page(page, self.layout.columns);
        let pages = (left..(left + self.layout.columns).min(set.sheets.len())).map(|n| self.page_of(set, n, cx)).collect();
        Seen { era: self.era, set: set.clone(), left, pages }
    }

    fn want(&mut self, goal: Goal, how: How, cx: &mut Context<Self>) {
        self.wanted = Some((goal, how));
        if self.fetch(goal.chapter(), true, cx).is_none() {
            self.quiet.hurry();
        }
        self.settle(cx);
    }

    /// Shows what is wanted, if its chapter is set.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let Some((goal, how)) = self.wanted else { return };
        let Some(set) = self.ready(goal.chapter()) else { return };
        self.wanted = None;
        let page = match goal {
            Goal::At(place) => page_at(&set, place.offset),
            Goal::EndOf(_) => set.sheets.len() - 1,
        };
        let new = self.seen_at(&set, page, cx);
        let old = self.seen.replace(new.clone());
        if how != How::Again {
            let forward = matches!(how, How::Turn { forward: true, .. });
            self.tell(old.as_ref().filter(|_| forward).map_or(0, |s| s.words()), cx);
            self.place = match goal {
                Goal::At(place) if how == How::Jump => place,
                _ => new.start(),
            };
            self.report(cx);
        }
        self.turn = None;
        self.pull = None;
        if matches!(how, How::Turn { .. }) {
            self.since += 1;
            if self.since >= SETTLED {
                self.back = None;
            }
        }
        // Who came there by himself needs no way back.
        if self.back.is_some_and(|place| self.sees(place)) {
            self.back = None;
        }
        self.tell_back(how == How::Jump, cx);
        if let (How::Turn { forward, from }, Some(old)) = (how, old) {
            self.begin_turn(old, new, forward, from, cx);
        }
        let lit = match goal {
            Goal::At(place) if how == How::Again => Some(place.offset),
            _ => None,
        };
        self.start_light(lit, cx);
        self.prepare(cx);
        cx.notify();
    }

    /// Chapters and pictures that may be needed next.
    fn prepare(&mut self, cx: &mut Context<Self>) {
        let Some(seen) = self.seen.clone() else { return };
        let chapter = seen.set.chapter;
        self.fetch(chapter + 1, false, cx);
        if chapter > 0 {
            self.fetch(chapter - 1, false, cx);
        }
        for near in [self.beside(true, cx), self.beside(false, cx)].into_iter().flatten() {
            for page in &near.pages {
                page.prepare(cx);
            }
        }
    }

    /// The pages after or before those that are seen, if they are set.
    fn beside(&self, forward: bool, cx: &Context<Self>) -> Option<Seen> {
        let seen = self.seen.as_ref()?;
        let set = |chapter: usize| self.sets.iter().find(|s| s.chapter == chapter);
        match step(seen.left, seen.set.sheets.len(), self.layout.columns, forward) {
            Some(page) => Some(self.seen_at(&seen.set, page, cx)),
            None if forward && self.book.as_ref()?.behind == Some(seen.set.chapter + 1) => None,
            None if forward => set(seen.set.chapter + 1).map(|s| self.seen_at(s, 0, cx)),
            None => set(seen.set.chapter.checked_sub(1)?).map(|s| self.seen_at(s, s.sheets.len() - 1, cx)),
        }
    }

    /// Memory of the set chapters, of the texts and of the pictures, in bytes: for the meter.
    pub fn weight(&self) -> (usize, usize, usize) {
        (self.sets.iter().map(|s| s.weight()).sum(), self.book.as_ref().map_or(0, |b| b.texts.weight()), self.pictures.bytes())
    }
}

/// The left one of the pages that are seen together with a page.
fn left_page(page: usize, columns: usize) -> usize {
    page / columns * columns
}

/// The page that holds a character; the last one for the end of the chapter.
fn page_at(set: &Set, offset: usize) -> usize {
    set.sheets.partition_point(|s| s.chars.end as usize <= offset).min(set.sheets.len() - 1)
}

/// The left page after or before this one in the same chapter.
fn step(left: usize, pages: usize, columns: usize, forward: bool) -> Option<usize> {
    if forward { Some(left + columns).filter(|next| *next < pages) } else { left.checked_sub(columns) }
}
