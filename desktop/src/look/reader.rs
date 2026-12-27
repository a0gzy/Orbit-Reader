//! Reading. The page comes first: it is set like a printed book in the light of its own cover, and while somebody reads there
//! is nothing else on the screen. Otherwise the whole book lies on the horizon under the page, a chapter beside the other, with the lamp
//! where the reader is; and on the ground below stands a bar.
//!
//! | file | |
//! |---|---|
//! | `paper` | the colours |
//! | `page` | type, margins, the title of a chapter, folios, corners for bookmarks, the lamp of the automatic reading |
//! | `horizon` | the whole book as an arc of chapters under the page: places, heights |
//! | `arc` | the hand on it |
//! | `drawn` | what is seen of it |
//! | `lens` | how wide its chapters are, and the glass that opens them |
//! | `calm` | the page alone: how everything else goes and comes back |
//! | `bar` | the bar, the corners below, the top of the window |
//! | `layers` | contents, bookmarks, search, type |
//! | `elsewhere` | the question about a place from another device |
//! | `footnote` | the words of a footnote beside its sign |
//! | `picture` | a picture of the book, large |
//! | `empty` | the screen without a book |
//! | `end` | behind the last page: the ring closes, and the next volume waits |
//! | `waiting` | the line on an empty page whose text is still on its way |
//! | here | what is open, keys, going from place to place |
mod arc;
mod bar;
mod calm;
mod drawn;
mod elsewhere;
mod empty;
mod end;
mod footnote;
pub(super) mod horizon;
mod layers;
mod lens;
mod page;
pub mod paper;
mod picture;
mod waiting;

use super::*;
use crate::{
    book::{Heading, Mark, Place, minutes},
    keys, model,
    prefs::{self, Prefs, prefs},
    reader::{DropCap, FASTEST, Finished, Footnote, Hit, MOST, Page, PageStyle, Rests, Row, SLOWEST, Spread, Wheel, stepped},
    ui::{self, Fitted, Mix, Moves, sentence},
};
use arc::{Arc, Scene};
use calm::Calm;
use elsewhere::News;
use end::End;
use footnote::Foot;
use horizon::Horizon;
use layers::{CHAPTER, FOUND, Line, SHOWN, SHOWN_FOUND};
use page::{Leap, Openings, Sides, Type};
use paper::{Paper, Sort};
use picture::Looking;
use std::{
    cell::RefCell,
    ops::Range,
    time::{Duration, Instant},
};
use waiting::Waiting;

#[derive(Clone, PartialEq)]
pub enum Open {
    Contents,
    Pictures,
    Marks,
    Search,
    Type,
    /// A picture of the book, large.
    Picture(SharedString),
    /// The right button on the text, or words that were marked: what can be done with them.
    Words(Chosen),
}

/// Words of a chapter that somebody has marked.
#[derive(Clone, PartialEq, Debug)]
pub struct Chosen {
    pub chapter: usize,
    pub chars: Range<usize>,
    /// As they are copied.
    pub text: SharedString,
}

impl Chosen {
    fn of(page: &Page, chars: Range<usize>) -> Self {
        Self { chapter: page.chapter(), text: page.text(chars.clone()).into(), chars }
    }

    pub fn place(&self) -> Place {
        Place { chapter: self.chapter, offset: self.chars.start }
    }
}

/// So long a closed book waits for its page at most.
const PATIENCE: Duration = Duration::from_millis(1500);

pub fn view(kit: Kit, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Reading::new(kit, window, cx)).into()
}

/// The size that the cover of a book has here before it opens.
pub fn cover_size(cx: &App) -> (f32, f32) {
    let high = prefs(cx).page.shape(ui::scale::book_room()).high + page::AROUND;
    (high / 1.5, high)
}

/// The land of this screen in a room of this size.
pub fn ground(room: Room) -> Bow {
    Horizon::new(room).bow()
}

pub struct Reading {
    kit: Kit,
    passage: Passage,
    book: Option<usize>,
    /// The page of the settings, as this screen wants it, and the one that the pages before the eyes were set for: until the text is set anew
    /// both may be different.
    letters: Type,
    shown: Type,
    openings: Openings,
    leap: Leap,
    /// The colours of the window. The page has its paper from the first moment on, also while a book is still flying through the room of
    /// another screen.
    paper: Ease<Paper>,
    sheet: Paper,
    /// As long as this waits a book that is opened waits for its page.
    patience: Option<Task<()>>,
    arc: Arc,
    hand: Hand,
    /// Whether there is anything but the page.
    calm: Calm,
    /// The mouse is on something of the page that a press answers: a picture, the text under the light.
    on_page: bool,
    /// Words under the hand that marks them; afterwards they belong to their menu.
    marking: Option<Chosen>,
    /// When the page was pressed last, and whether it was alone before. A second press takes back what the first one did.
    pressed: Option<(Instant, bool)>,
    /// When a press beside a layer closed it: that press means nothing else.
    closed: Option<Instant>,
    /// Strokes of the wheel while Ctrl is held: they change the size.
    zoom: Rc<RefCell<Wheel>>,
    sides: Sides,
    layer: Layer<Open>,
    /// Height of the open list.
    tall: Ease,
    /// The dot of the size under the hand, between two sizes.
    size_held: Option<f32>,
    list: Scroll,
    filter: Entity<Field>,
    fitting: RefCell<layers::Fitting>,
    search: Entity<Field>,
    /// The line of the contents that Enter takes.
    picked: Option<usize>,
    /// The found place that was shown last.
    hit: Option<usize>,
    /// How far the list of the search stands beside its usual place: it never lies over that word.
    aside: Ease,
    /// The bookmark that was taken away last, as long as the list is open.
    removed: Option<Mark>,
    /// The one that was set last, and how new it is.
    struck: (Option<Place>, Ease),
    /// The automatic reading: how much the other lines are darkened, the line in the light counted through both pages, and the
    /// lamp: the page it belongs to, its height, its brightness.
    glow: Ease,
    /// It went on until a layer was opened.
    interrupted: bool,
    line: Ease,
    lamp_page: Option<(usize, usize, usize)>,
    lamp_y: Ease,
    lamp_seen: Ease,
    note: Note,
    /// What is wrong with the shelf or its disk, said once also over the bars.
    trouble: (Option<SharedString>, Note),
    /// What another device says about this book.
    news: News,
    /// The footnote under the mouse.
    foot: Foot,
    looking: Looking,
    /// Behind the last page.
    end: End,
    waiting: Waiting,
    _subscriptions: Vec<Subscription>,
}

impl Reading {
    fn book_type(kit: &Kit, book: Option<usize>, cx: &App) -> Type {
        let mut page = prefs(cx).page.clone();
        let shelf = kit.model.read(cx).shelf();
        if book.and_then(|n| shelf.books.get(n)).is_some_and(|b| b.fixed_pages()) {
            page.columns = prefs::Columns::One;
            page.width = prefs::Width::Wide;
        }
        page
    }

    pub fn new(kit: Kit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let book = kit.reader.read(cx).book();
        let letters = Self::book_type(&kit, book, cx);
        let paper = letters.paper.paper(book.unwrap_or(0));
        let filter = cx.new(|cx| Field::new(t("reader.filter"), field_look(&paper), cx));
        let search = cx.new(|cx| Field::new(t("reader.search.hint"), field_look(&paper), cx));
        let subscriptions = vec![
            cx.observe(&kit.reader, |this, _, cx| {
                this.other_book(cx);
                this.follow_reader(cx);
                this.follow_elsewhere(cx);
                this.follow_end(cx);
                cx.notify();
            }),
            cx.subscribe_in(&kit.reader, window, |this, _, _: &Finished, window, cx| this.finished(window, cx)),
            // Nobody has touched anything for so long: the light waits, and says so.
            cx.subscribe(&kit.reader, |this, _, _: &Rests, cx| {
                this.wake(LONG, false, cx);
                this.trouble.1.say(t("reader.light.rests"), cx, |this| &mut this.trouble.1);
            }),
            // The next volume may still have to come.
            cx.observe(&kit.cloud, |this, _, cx| {
                if this.end.is_on() {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&kit.cloud, window, Self::heed_cloud),
            cx.observe(&kit.app, |this, _, cx| {
                this.arrive(cx);
                if this.passage.leaves(cx) {
                    cx.notify();
                }
            }),
            // Covers that are looked at later give their books other colours, and another device may have read on.
            cx.observe(&kit.model, |this, model, cx| {
                this.light(cx);
                this.follow_elsewhere(cx);
                let trouble = model.read(cx).trouble();
                if let Some(words) = trouble.clone().filter(|_| this.trouble.0 != trouble) {
                    this.trouble.1.say(words, cx, |this| &mut this.trouble.1);
                }
                this.trouble.0 = trouble;
            }),
            // Whoever adds a book here wants to read it here, and hears of a file that did not open.
            cx.subscribe_in(&kit.model, window, |this, _, event: &model::Event, window, cx| match event {
                _ if !this.kit.is_shown(cx) => {}
                model::Event::Added(book) | model::Event::Known(book) if this.book.is_none() => {
                    _ = this.kit.clone().read(*book, None, window, cx)
                }
                model::Event::Refused(why) => this.trouble.1.say(why.clone(), cx, |this| &mut this.trouble.1),
                _ => {}
            }),
            cx.observe_global::<Prefs>(Self::follow_prefs),
            cx.subscribe_in(&filter, window, Self::on_filter),
            cx.subscribe_in(&search, window, Self::on_search),
        ];
        let left = kit.reader.read(cx).left();
        let slow = |ms: u64| Ease::new(0.).time(Duration::from_millis(ms));
        let mut this = Self {
            passage: Passage::new(&kit),
            book,
            shown: letters.clone(),
            letters,
            openings: Openings::default(),
            leap: Leap::new(),
            paper: Ease::new(paper).time(Duration::from_millis(360)).curve(curve::both),
            sheet: paper,
            patience: None,
            arc: Arc::new(left.share, left.section),
            hand: Hand::default(),
            calm: Calm::default(),
            on_page: false,
            marking: None,
            pressed: None,
            closed: None,
            zoom: Default::default(),
            sides: Sides { right: false, seen: slow(160) },
            layer: Layer::new(cx),
            tall: slow(180),
            size_held: None,
            list: Scroll::new(),
            filter,
            fitting: RefCell::default(),
            search,
            picked: None,
            hit: None,
            aside: slow(300).curve(curve::both),
            removed: None,
            struck: (None, slow(1800).curve(curve::even)),
            glow: slow(420),
            interrupted: false,
            line: slow(280).curve(curve::both),
            lamp_page: None,
            lamp_y: slow(280).curve(curve::both),
            lamp_seen: slow(300),
            note: Note::default(),
            trouble: Default::default(),
            news: News::default(),
            foot: Foot::default(),
            looking: Looking::default(),
            end: End::default(),
            waiting: Waiting::new(),
            kit,
            _subscriptions: subscriptions,
        };
        this.follow_marks(true, cx);
        this.tell_missing(cx);
        this
    }

    /// Whoever begins a book is told when some of its chapters cannot be read: a file that was opened in the Explorer is on the page before he
    /// has seen the shelf, where the same is said.
    fn tell_missing(&mut self, cx: &mut Context<Self>) {
        let shelf = self.kit.model.read(cx).shelf();
        let book = self.book.and_then(|book| shelf.books.get(book));
        if let Some(book) = book.filter(|book| book.missing > 0 && book.state == State::Unread) {
            self.trouble.1.say(super::library::added(book), cx, |this| &mut this.trouble.1);
        }
    }

    /// Another book was opened: the reader has forgotten what was looked for, the fields must too.
    fn other_book(&mut self, cx: &mut Context<Self>) {
        let reader = self.kit.reader.read(cx);
        let (book, left) = (reader.book(), reader.left());
        let fresh = std::mem::replace(&mut self.book, book) != book;
        if fresh {
            self.letters = Self::book_type(&self.kit, book, cx);
            (self.hit, self.removed, self.picked, self.lamp_page) = (None, None, None, None);
            self.search.update(cx, |field, cx| field.set_text("", cx));
            self.news.forget();
            self.end.forget();
            self.light(cx);
            self.tell_missing(cx);
        }
        self.arc.follow(left.share, left.section, fresh);
        self.follow_marks(fresh, cx);
    }

    // ---- Paper and type ---------------------------------------------------------------------------------------------

    /// The window takes the colours of the open book, on the paper that was chosen.
    fn light(&mut self, cx: &mut Context<Self>) {
        let paper = self.letters.paper.paper(self.book.unwrap_or(0));
        if self.paper.target() != paper {
            self.paper.to(paper);
            for field in [&self.filter, &self.search] {
                field.update(cx, |field, cx| field.set_look(field_look(&paper), cx));
            }
            cx.notify();
        }
    }

    /// Somebody has set something, here or on the page of the settings.
    fn follow_prefs(&mut self, cx: &mut Context<Self>) {
        let letters = Self::book_type(&self.kit, self.book, cx);
        if self.letters != letters {
            self.letters = letters;
            self.light(cx);
        }
        cx.notify();
    }

    fn choose_paper(&mut self, sort: Sort, cx: &mut Context<Self>) {
        self.change_type(|letters| letters.paper = sort, cx);
    }

    /// The settings keep it and tell all who need to know, also this screen.
    fn change_type(&mut self, change: impl FnOnce(&mut Type), cx: &mut Context<Self>) {
        prefs::change(cx, |prefs| {
            change(&mut prefs.page);
            prefs.page.size = prefs.page.size.clamp(page::SMALLEST, page::LARGEST);
        });
    }

    fn bigger(&mut self, by: f32, cx: &mut Context<Self>) {
        self.change_type(|letters| letters.size += by, cx);
    }

    // ---- Layers -----------------------------------------------------------------------------------------------------

    /// The light waits while something lies over the page, and goes on after it if it did before.
    fn hold(&mut self, cx: &mut Context<Self>) {
        let runs = self.kit.reader.read(cx).auto().is_some_and(|auto| !auto.held);
        if self.layer.is_open() {
            self.interrupted |= runs;
            self.kit.reader.update(cx, |reader, cx| reader.hold_auto(true, cx));
        } else if std::mem::take(&mut self.interrupted) {
            self.kit.reader.update(cx, |reader, cx| reader.hold_auto(false, cx));
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.layer.close(window, cx);
        self.removed = None;
        self.hold(cx);
        self.beside_bars(cx);
        cx.notify();
    }

    fn toggle(&mut self, what: Open, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_end(cx);
        let was_open = self.layer.is_open();
        self.layer.toggle(what.clone(), Spot::Above, window, cx);
        self.removed = None;
        if self.layer.is_open() {
            self.arc.leave();
            // The lists are one after the other in the same place.
            self.list = Scroll::new();
            let aside = if what == Open::Search { self.list_aside(cx) } else { 0. };
            if was_open {
                self.aside.to(aside)
            } else {
                self.aside.set(aside)
            }
            let height = self.list_height(&what, cx);
            if was_open {
                self.tall.to(height)
            } else {
                self.tall.set(height)
            }
            match what {
                Open::Contents => {
                    self.filter.update(cx, |field, cx| {
                        field.set_text("", cx);
                        field.focus(window, cx);
                    });
                    self.pick_here(cx);
                }
                Open::Pictures => {
                    self.kit.reader.update(cx, |reader, cx| reader.index_pictures(cx));
                }
                Open::Search => {
                    self.search.update(cx, |field, cx| field.focus(window, cx));
                    self.reveal_hit(cx);
                }
                _ => {}
            }
        }
        self.hold(cx);
        self.wake(REST, true, cx);
        cx.notify();
    }

    /// The chapter one reads stands in the middle of the contents.
    fn pick_here(&mut self, cx: &App) {
        let here = self.here(cx);
        self.picked = Some(here);
        // Whole lines at both ends.
        self.list.to(here.saturating_sub(5) as f32 * CHAPTER);
    }

    fn on_filter(&mut self, _: &Entity<Field>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed(words) if words.is_empty() => self.pick_here(cx),
            FieldEvent::Changed(_) => {
                self.picked = Some(0);
                self.list.set(0.);
            }
            FieldEvent::Enter => {
                let (rows, found) = self.chapters(cx);
                if let Some(&n) = self.picked.and_then(|at| found.get(at)).or(found.first()) {
                    self.jump(rows[n].place, window, cx);
                }
            }
            FieldEvent::Down | FieldEvent::Up => {
                let last = self.chapters(cx).1.len().saturating_sub(1);
                let at = self.picked.map_or(0, |at| if *event == FieldEvent::Down { at + 1 } else { at.saturating_sub(1) }).min(last);
                self.picked = Some(at);
                self.show_line(at, CHAPTER, SHOWN, 1);
            }
            FieldEvent::Left => {}
        }
        cx.notify();
    }

    // ---- Going ------------------------------------------------------------------------------------------------------

    fn jump(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.kit.reader.update(cx, |reader, cx| reader.go(place, cx));
        self.close(window, cx);
    }

    fn on_search(&mut self, _: &Entity<Field>, event: &FieldEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed(words) => {
                self.hit = None;
                self.list.set(0.);
                self.kit.reader.update(cx, |reader, cx| reader.search(words, cx));
            }
            FieldEvent::Enter | FieldEvent::Down => self.next_hit(true, cx),
            FieldEvent::Up => self.next_hit(false, cx),
            FieldEvent::Left => {}
        }
    }

    /// To the next found place after this page, or before it; after the last one comes the first.
    fn next_hit(&mut self, forward: bool, cx: &mut Context<Self>) {
        let reader = self.kit.reader.read(cx);
        let count = reader.found().len();
        if count == 0 {
            return;
        }
        let next = match self.hit {
            Some(hit) if forward => (hit + 1) % count,
            Some(hit) => (hit + count - 1) % count,
            None => reader.hit_from_here(forward).unwrap_or(if forward { 0 } else { count - 1 }),
        };
        self.show_hit(next, cx);
    }

    fn show_hit(&mut self, hit: usize, cx: &mut Context<Self>) {
        let Some(place) = self.kit.reader.read(cx).found().get(hit).map(Hit::place) else { return };
        self.hit = Some(hit);
        self.reveal_hit(cx);
        self.kit.reader.update(cx, |reader, cx| reader.go(place, cx));
        cx.notify();
    }

    fn reveal_hit(&mut self, cx: &App) {
        let lines = self.found_lines(cx);
        if let Some(at) = self.hit.and_then(|hit| lines.iter().position(|line| *line == Line::Hit(hit))) {
            self.show_line(at, FOUND, SHOWN_FOUND, 2);
        }
    }

    fn forget_search(&mut self, cx: &mut Context<Self>) {
        self.hit = None;
        self.search.update(cx, |field, cx| field.set_text("", cx));
        self.kit.reader.update(cx, |reader, cx| reader.search("", cx));
    }

    /// Escape: a pulled dot, then the bars, then the lamp, then the search, then the way to the library.
    fn step_back(&mut self, _: &keys::Back, _: &mut Window, cx: &mut Context<Self>) {
        if self.drop_dot(cx) {
            return;
        } else if self.end.is_on() {
            return cx.propagate();
        } else if self.calm.is_alone() {
            return self.wake(LONG, true, cx);
        }
        let reader = self.kit.reader.read(cx);
        if reader.auto().is_some() {
            self.kit.reader.update(cx, |reader, cx| reader.stop_auto(cx));
        } else if !reader.query().is_empty() {
            self.forget_search(cx);
        } else {
            cx.propagate();
        }
    }

    // ---- Reading by itself ------------------------------------------------------------------------------------------

    /// The lamp begins, waits, or goes on; with an open layer it closes that first.
    fn play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layer.is_open() {
            let goes_on = self.interrupted;
            self.close(window, cx);
            if goes_on {
                return;
            }
        }
        self.kit.reader.update(cx, |reader, cx| match reader.auto() {
            Some(auto) => reader.hold_auto(!auto.held, cx),
            None => reader.toggle_auto(cx),
        });
    }

    /// Quicker or slower; with a hidden bar a word tells how much.
    fn pace(&mut self, more: bool, cx: &mut Context<Self>) {
        let speed = stepped(self.kit.reader.read(cx).auto_speed(), more);
        self.kit.reader.update(cx, |reader, cx| reader.set_speed(speed, cx));
        if self.calm.is_alone() {
            self.note.say(plural("ui.speed", speed as u64), cx, |this| &mut this.note);
        }
    }

    fn touched(&mut self, touched: Touched, window: &mut Window, cx: &mut Context<Self>) {
        match touched {
            Touched::Picture(file) => {
                self.looking = Looking::default();
                self.layer.open(Open::Picture(file), Spot::Middle, window, cx);
                self.hold(cx);
                self.beside_bars(cx);
            }
            Touched::Marks { chars, twice, done } => self.mark_words(chars, twice, done, window, cx),
            // It only closed the menu of the marked words.
            _ if self.closed.take().is_some_and(|closed| since(closed) < Duration::from_millis(600)) => {}
            Touched::Margin { right } => self.turn_page(right, cx),
            Touched::Text(offset) if self.follow_footnote(offset, cx) => {}
            Touched::Paper => self.press_page(None, window, cx),
            Touched::Text(offset) => self.press_page(Some(offset), window, cx),
        }
    }

    fn press_page(&mut self, on: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed = Some((now(), self.calm.is_alone()));
        self.pressed(on, window, cx);
    }

    /// What is marked now, by the hand or for the menu.
    fn chosen(&self) -> Option<&Chosen> {
        self.marking.as_ref().or(match self.layer.get() {
            Some(Open::Words(chosen)) => Some(chosen),
            _ => None,
        })
    }

    /// The menu of marked words goes with their page: the wheel turns that also under an open menu.
    fn check_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Open::Words(chosen)) = self.layer.get() else { return };
        let spread = self.kit.reader.read(cx).spread().map(|spread| (spread.chapter, spread.chars()));
        let here = |(chapter, chars): (usize, Range<usize>)| {
            chapter == chosen.chapter && chars.start < chosen.chars.end && chosen.chars.start < chars.end
        };
        if !spread.is_some_and(here) {
            self.close(window, cx);
        }
    }

    /// The hand goes over the text and takes word after word; when it lets go, the menu tells what can be done with them.
    fn mark_words(&mut self, chars: Range<usize>, twice: bool, done: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.kit.reader.read(cx).spread().and_then(|spread| spread.pages.into_iter().next()) else { return };
        // The first of two presses has sent the bars away, or called them.
        if let Some((_, alone)) = self.pressed.take().filter(|(then, _)| twice && since(*then) < Duration::from_millis(700)) {
            self.turn_back(alone, cx);
        }
        let chosen = Chosen::of(&page, chars);
        if !done {
            self.marking = Some(chosen);
        } else {
            self.marking = None;
            if let Some(under) = self.under(&chosen, cx) {
                self.layer.open(Open::Words(chosen), Spot::At(under), window, cx);
                self.hold(cx);
                self.beside_bars(cx);
            }
        }
        cx.notify();
    }

    /// Ctrl+C: the marked words into the clipboard, and the menu has done its work.
    fn copy(&mut self, _: &keys::Copy, window: &mut Window, cx: &mut Context<Self>) {
        let Some(words) = self.chosen().map(|chosen| chosen.text.to_string()) else { return };
        ui::clipboard::write(words, cx);
        self.close(window, cx);
    }

    /// The right button: what can be done with this place and with this word.
    fn right_button(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.end.is_on() {
            return;
        }
        let Some(word) = self.word_at(design(event.position.x), design(event.position.y), cx) else { return };
        self.layer.open(Open::Words(word), Spot::At(event.position), window, cx);
        self.hold(cx);
        self.beside_bars(cx);
        cx.notify();
    }

    /// What the page itself hears and shows: Ctrl with the wheel makes the letters larger, and the arrow of the mouse becomes a hand
    /// where a press does something.
    fn feel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (view, zoom) = (cx.entity(), self.zoom.clone());
        let arrow = if self.marking.is_some() {
            Some(CursorStyle::IBeam)
        } else {
            (self.on_page || self.sides.seen.target() > 0.).then_some(CursorStyle::PointingHand)
        };
        let listen = move |_: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
            arrow.into_iter().for_each(|arrow| window.set_window_cursor_style(arrow));
            window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture || !event.modifiers.control {
                    return;
                }
                let (lines, precise) = match event.delta {
                    ScrollDelta::Lines(lines) => (lines.y, false),
                    ScrollDelta::Pixels(way) => (f32::from(way.y) / 20., true),
                };
                let step = zoom.borrow_mut().step(lines, precise, now());
                if step != 0 {
                    view.update(cx, |this, cx| this.bigger(-step as f32, cx));
                }
                cx.stop_propagation();
            });
        };
        canvas(|_, _, _| (), listen).absolute().size_0()
    }
}

impl Render for Reading {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.arrive(cx);
        // The reader tells of another book only when its first page is there. That may take a moment, and the lamp comes along at once.
        if self.kit.reader.read(cx).book() != self.book {
            self.other_book(cx);
        }
        let has_book = self.kit.reader.read(cx).book().is_some();
        if let Some(what) = self.layer.get().cloned() {
            self.tall.to(self.list_height(&what, cx));
            if what == Open::Search {
                self.aside.to(self.list_aside(cx));
            }
        }
        self.follow_size(false, cx);
        self.follow_light(cx);
        self.check_sign(cx);
        self.check_words(window, cx);
        if self.passage.is_new(cx) {
            // The book stays closed until its page is there. One that does not come at all opens all the same.
            self.patience = Some(cx.spawn(async move |this, cx| {
                rest(PATIENCE, cx).await;
                let _ = this.update(cx, |this, cx| {
                    this.patience = None;
                    if !this.kit.reader.read(cx).is_there() {
                        cx.notify();
                    }
                });
            }));
            // Who reads a finished book again has left its end already, also while the first page is still being set.
            if self.kit.reader.read(cx).is_going() { self.end.forget() } else { self.end.arrives() }
        }
        let sunk = Horizon::new(room()).sunk(self.calm.arc_down).bow();
        // At its end a book hangs in its closed ring already, as in the library.
        let band = Some(if self.end.page_seen() > 0. { 1. } else { 0. });
        self.passage.follow(Shared { seat: self.seat_now(), ground: sunk, band }, cx);
        self.passage.wait(self.patience.is_some() && !self.kit.reader.read(cx).is_there());
        self.passage.bar(self.calm.top_seen());
        self.prepare_end(window, cx);
        let mut moving = self.arc.moving();
        moving.push(&mut self.passage);
        moving.extend(self.calm.moving());
        moving.extend::<[&mut dyn Moves; 20]>([
            &mut self.aside,
            &mut self.end,
            &mut self.struck.1,
            &mut self.waiting.seen,
            &mut self.leap.way,
            &mut self.paper,
            &mut self.sides.seen,
            &mut self.tall,
            &mut self.glow,
            &mut self.line,
            &mut self.lamp_y,
            &mut self.lamp_seen,
            &mut self.note,
            &mut self.trouble.1,
            &mut self.news.seen,
            &mut self.news.x,
            &mut self.foot.seen,
            &mut self.looking.near,
            &mut self.looking.x,
            &mut self.looking.y,
        ]);
        step(window, &mut moving);
        self.calm.place(window);
        self.hide_arrow(window);
        self.sheet = self.paper.at;
        if let Some(room) = self.passage.room() {
            // The next step takes the colours of the paper again. From the end of a book the room is this screen itself.
            let room = self.passage.before().map_or_else(|| Paper::like(room, self.book.unwrap_or(0)), |(paper, _)| paper);
            self.paper.at = room.mix(self.sheet, self.passage.dawns());
        }
        let style = self.style(cx);
        self.kit.set_style(style, cx);
        self.follow_leaps(window, cx);
        self.wait_for_pages(cx);
        let paper = self.paper.at;
        // Shadows are those of the paper, also while the bar of the window is away, which tells it otherwise.
        ui::set_day(paper.day);
        let (mut opened, mut large) = (self.layer.show(window, cx), None);
        // What lies over the page itself; the rest hangs on the bar.
        if let Some((open, frame)) = opened.take_if(|(open, _)| matches!(open, Open::Picture(_) | Open::Words(_))) {
            let close = cx.listener(|this, _: &Close, window, cx| {
                if matches!(this.layer.get(), Some(Open::Words(_))) {
                    this.closed = Some(now());
                }
                if matches!(this.layer.get(), Some(Open::Picture(_))) {
                    this.dismiss_picture(window, cx);
                } else {
                    this.close(window, cx);
                }
            });
            let layer = popover(frame, close);
            large = Some(match open {
                Open::Picture(file) => layer.veil(hsla(0., 0., 0., 0.7)).child(self.large_picture(&file, window, cx)),
                // The press that closes it may be the first of two on another word.
                Open::Words(chosen) => layer.light().child(self.word_menu(chosen, cx)),
                _ => layer,
            });
        }
        let hand = cx.entity();
        let touch = move |touched, window: &mut Window, cx: &mut App| hand.update(cx, |this, cx| this.touched(touched, window, cx));
        let page = self
            .kit
            .page()
            .bg(paper.sky(self.calm.page_seen()))
            .text_color(paper.text)
            .typeface(Face::Sans, 600., 15., 18.)
            .when(self.kit.reader.read(cx).auto().is_some(), |page| page.key_context("Reader Light"))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::right_button))
            .on_key_down(cx.listener(Self::picture_key))
            .on_action(cx.listener(|this, _: &keys::Contents, window, cx| this.toggle(Open::Contents, window, cx)))
            .on_action(cx.listener(|this, _: &keys::ShowContents, window, cx| {
                if this.layer.get() != Some(&Open::Contents) {
                    this.toggle(Open::Contents, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::Find, window, cx| this.toggle(Open::Search, window, cx)))
            .on_action(cx.listener(
                |this, _: &keys::Next, _, cx| {
                    if this.end.is_on() { this.go_behind(cx) } else { this.turn_page(true, cx) }
                },
            ))
            .on_action(cx.listener(|this, _: &keys::Previous, _, cx| {
                if !this.leave_end(cx) {
                    this.turn_page(false, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::Open, window, cx| this.enter(window, cx)))
            .on_action(cx.listener(|this, _: &keys::Bigger, _, cx| this.bigger(1., cx)))
            .on_action(cx.listener(|this, _: &keys::Smaller, _, cx| this.bigger(-1., cx)))
            .on_action(cx.listener(|this, _: &keys::Pause, window, cx| this.play(window, cx)))
            .on_action(cx.listener(|this, _: &keys::Faster, _, cx| this.pace(true, cx)))
            .on_action(cx.listener(|this, _: &keys::Slower, _, cx| this.pace(false, cx)))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::step_back));
        if !has_book {
            let own = Own { lamp: None, night: *self.paper.at, edge: Some(self.edge()), band: None, over: None };
            let passing = self.passage.flying(own, window, cx);
            let trouble = self.trouble.1.get().map(|(words, seen)| told(words, seen, 140., &paper));
            return page.child(self.no_book(cx)).child(self.top(window, cx)).children(trouble).children(passing);
        }
        // Behind the last page everything goes that belongs to the pages. What is gone cannot be pressed.
        let (own, ends) = (self.end.page_seen(), self.end.is_on());
        let fades = |part: AnyElement| match own {
            1. => Some(part),
            0. => None,
            _ => Some(div().absolute().top_0().left_0().size_full().opacity(own).child(part).into_any_element()),
        };
        // What belongs to this screen alone comes when the last one has gone. The pages come to light under the cover that opens.
        let (comes, uncovers) = (self.passage.comes(), self.passage.uncovers().is_some());
        let sheet = self.passage.sheet().filter(|_| uncovers);
        let seen = comes * own;
        let pages = (sheet.is_some() || !uncovers && seen > 0.)
            .then(|| at(0., self.search_shift(cx)).size_full().children(self.pages(window, cx)).children(self.waiting_line()));
        let pages = match sheet {
            Some(sheet) => Some(sheet.show(pages, window)),
            None => pages.map(|pages| pages.when(seen < 1., |pages| pages.opacity(seen))),
        };
        let scene = self.scene(cx);
        let news = self.news_line(scene.as_ref(), cx);
        if self.news.x.moving() || self.arc.is_making_way() {
            // They have learned only now where they go.
            window.request_animation_frame();
        }
        // The horizon with all that stands on it; nothing of it while somebody reads.
        let horizon = scene.as_ref().filter(|_| self.calm.arc_seen() > 0.);
        let ground = horizon.map(|scene| Rc::new(self.arc_ground(scene.line.sunk(scene.bend.sunk), cx)).show());
        let band = scene.as_ref().map(|scene| self.band(scene));
        let strip = horizon.filter(|_| own > 0.);
        let glow = strip.and_then(|scene| fades(self.arc_glow(scene).into_any_element()));
        let blocks = strip.zip(band.as_ref()).filter(|_| !self.passage.has(Along::Band, cx));
        let blocks = blocks.map(|(scene, band)| self.arc_blocks(scene, band)).and_then(|blocks| fades(blocks.into_any_element()));
        // What stands on the chapters comes when they lie there.
        let details = scene.as_ref().map_or(1., |scene| scene.bend.details()) * self.passage.rides() * own;
        let strip = strip.filter(|_| details > 0.);
        let things = strip.map(|scene| div().absolute().size_full().opacity(details).child(Rc::new(self.arc_drawing(scene, cx)).show()));
        let sparks = strip.and_then(|scene| self.sparks(scene, cx)).and_then(|sparks| fades(sparks.into_any_element()));
        let named = strip.map(|scene| self.arc_words(scene, window, cx)).unwrap_or_default();
        let named = (!named.is_empty()).then(|| div().absolute().size_full().opacity(details).children(named));
        // As long as the chapters fly their numbers fly with them.
        let (named, over) =
            if self.passage.has(Along::Band, cx) { (None, named.map(IntoElement::into_any_element)) } else { (named, None) };
        let lamp = scene.as_ref().map(|scene| self.end_lamp(&scene.line).unwrap_or_else(|| self.own_lamp(scene)));
        let passing = self.passage.flying(Own { lamp, night: *self.paper.at, edge: Some(self.edge()), band, over }, window, cx);
        // What is not to be seen cannot be pressed by accident.
        let area = scene.as_ref().filter(|_| !self.calm.is_alone() && !ends).map(|scene| self.arc_area(scene, cx));
        let held = scene.as_ref().and_then(|scene| self.held_at(scene));
        let words = self.note.get().map(|(words, share)| {
            // Replace the running heads briefly, keeping the progress and times visible.
            let share = share * (1. - 2.5 * self.calm.arc_seen()).max(0.);
            let shape = self.shape();
            at(0., shape.stand.top - 33.)
                .w_full()
                .flex()
                .justify_center()
                .opacity(share)
                .text_color(paper.hush)
                .child(say(600., 16., 22., words))
        });
        // A list is there at once: it has the keyboard, and the bar follows.
        let bar = (own > 0. && (self.calm.bar_seen() > 0. || opened.is_some())).then(|| self.bar(opened, cx));
        // Above the shield of an open layer, so another button works with one press; but not on a large picture.
        let bar = bar.and_then(|bar| match () {
            _ if large.is_some() || own < 1. => fades(bar.into_any_element()),
            _ => Some(above(bar)),
        });
        let line = scene.as_ref().map(|scene| scene.line);
        let behind = line.filter(|_| comes > 0.).and_then(|line| self.end_scene(&line, window, cx));
        let behind = behind.map(|behind| behind.when(comes < 1., |behind| behind.opacity(comes)));
        let behind = behind.or_else(|| self.stays_behind(window, cx));
        let closing = self.end_cover(window, cx);
        let beside: Vec<AnyElement> = if ends || own < 1. {
            Vec::new()
        } else {
            let (lamp, sign) = (self.lamp(), self.side_sign());
            let corners = self.corners(cx).into_iter().map(|corner| corner.opacity(comes));
            lamp.into_iter().chain(sign).chain(corners).map(IntoElement::into_any_element).collect()
        };
        // The menus cover the page temporarily; opening them must not repaginate the book.
        let [sky, foot] = paper.heights(self.calm.page_seen());
        let veil = self.book.is_some() && !ends && own > 0.;
        let upper = (veil && self.calm.top_seen() > 0.).then(|| {
            at(0., 0.)
                .w_full()
                .h(px(124.))
                .opacity(self.calm.top_seen() * own)
                .child(at(0., 0.).w_full().h(px(96.)).bg(sky))
                .child(at(0., 96.).w_full().h(px(20.)).bg(down(sky, sky.opacity(0.))))
        });
        let lower = (veil && self.calm.arc_seen() > 0.).then(|| {
            at(0., room().bottom(674.))
                .w_full()
                .h(px(226.))
                .opacity(self.calm.arc_seen() * own)
                .child(at(0., 0.).w_full().h(px(60.)).bg(down(foot.opacity(0.), foot)))
                .child(at(0., 60.).w_full().h(px(166.)).bg(foot))
        });
        page.child(self.hears(cx))
            .child(self.feel(cx))
            .child(self.hand.area(&self.kit.reader, self.shape().stand, touch))
            .children(pages)
            .children(self.footer(cx).filter(|_| !ends).and_then(|footer| fades(footer.into_any_element())))
            .children(upper)
            .children(lower)
            .children(glow)
            .children(beside)
            // The window can be moved here also while its bar is away.
            .child(drag_area(BAR))
            .children((self.calm.top_seen() > 0.).then(|| self.top(window, cx)))
            .children(ground)
            .children(blocks)
            .children(things)
            .children(sparks)
            .children(self.corners_below(held, cx).into_iter().filter_map(|corner| fades(corner.into_any_element())))
            .children(area)
            .children(named)
            .children(words)
            .children(news)
            .children(self.foot_card(cx))
            .children(bar)
            .children(behind)
            .children(closing)
            .children(self.trouble.1.get().map(|(words, seen)| told(words, seen, 140., &paper)))
            .children(passing)
            .children(large)
    }
}
