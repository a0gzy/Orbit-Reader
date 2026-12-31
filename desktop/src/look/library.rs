//! The library: the open book hangs on its orbit and is the light of the night, its neighbours on the outer orbit, today on the
//! horizon, and all others stand as spines on the ground.
//!
//! One movement is the heart of it, `light_up`: a book leaves the shelf, flies up and becomes the light; the one before it comes down
//! and stands among the others; sky, title, ring and the beam that falls into the empty place go over with them.
//!
//! | file | |
//! |---|---|
//! | `orbit`, `ring` | the ring of the open book, and what the hand does with it |
//! | `planets`, `covers` | the neighbours on the outer orbit, and what the hand does with them |
//! | `hero` | title, chapter, what is left, the buttons |
//! | `today` | the horizon |
//! | `row`, `shelf` | where every book stands, and how it looks |
//! | `hand`, `flight` | a book in the hand, books between ground and sky |
//! | `fetch`, `coming` | books that are not here: asking for them, what is seen of them on their way |
//! | `came` | files that somebody has added |
//! | `begin`, `news` | the empty shelf, the old library on its way in; one line for what has to be told |
//! | `light` | the glow, the beam, the first moment |
//! | `grid` | all books at once |
//! | `bars` | the tools above and below |
mod bars;
mod begin;
mod came;
mod coming;
mod covers;
mod fetch;
mod flight;
mod grid;
mod hand;
mod hero;
mod light;
mod news;
/// The end of a book in the reader closes the same ring.
pub(super) mod orbit;
mod planets;
mod ring;
mod row;
mod shelf;
mod today;

use super::{
    about::{About, Returned, again, hours_read},
    art::{Light, over},
    spines::{FOIL, Form, Spine},
    sync::SyncSign,
    *,
};
use crate::{
    book::{Place, minutes},
    cloud::{Account, Cloud, CloudEvent, Kind},
    disk, keys,
    model::{Event, Group, Model, Shelf, Sort, Stir, Today, View, Where},
};
use came::Came;
/// The reader says the same when somebody begins such a book.
pub(super) use came::added;
use coming::Coming;
use covers::Pull;
use fetch::Wish;
use flight::{Carried, Flight, Seat};
use grid::Grid;
use hand::{Hand, Means, PULLED};
use hero::Hero;
use news::News;
use orbit::{Away, Sky};
use planets::{PLANET, Planets, Shown, slots};
use row::{Books, EMPTY, FLAP, HINGE, Key, PULL, Row, Slot};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use today::{Horizon, Piece};

pub fn view(kit: Kit, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Library::new(kit, window, cx)).into()
}

/// The horizon meets both sides of the window here. Of the height that a window has more, a little over a half goes to the sky.
const LOW: f32 = 538.;

/// Every book stands on this line.
fn floor() -> f32 {
    room().bottom(802.)
}

/// Orbit and words hang lower in a higher window.
fn drop() -> f32 {
    room().high() * 0.3
}

/// So long the library waits with what changes while another screen is shown.
const CALM: Duration = Duration::from_millis(400);

/// The ring of the open book in a room of this size: its middle and its radius.
pub fn ring(room: Room) -> (f32, f32, f32) {
    let sky = Sky::of(room);
    (sky.x, sky.y, sky.r)
}

/// The land of this screen, with the books on it.
#[cfg(test)]
pub fn ground(room: Room) -> Bow {
    Horizon::of(room, 0.).bow()
}

/// The name under which the arrangement of this shelf is remembered, and whether somebody was told that a book can be carried.
const VIEW: &str = "library.view";
const TOLD: &str = "library.told";

#[derive(Clone, PartialEq)]
enum Open {
    Menu(usize),
    Sort,
    Goal,
}

/// What stays as it is under the mouse as long as its menu is open: a spine, a cover among all of them, a neighbour in the sky.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    Spine(Key),
    Cover(Key),
    Near(usize),
}

/// Everything the ticks depend on: the book, how many chapters it has, those that the dot hides, the percent, the size, the colours.
type Ticks = (usize, usize, orbit::Hidden, Vec<usize>, Sky, Night);
/// The same of the horizon: its line, the day on it, the piece under the mouse, its edge, the open book and how much is seen, the colours.
type Day = (Horizon, Rc<Today>, Option<(Piece, f32)>, Option<Skyline>, (usize, f32), Night);
/// And of the beam: where it falls and how strong it is, from where to where it is drawn, the colours.
type Ray = (Sky, (f32, f32), (f32, f32), Option<Horizon>, Night);

/// Drawings that stay as long as nothing in them changes.
#[derive(Default)]
struct Drawings {
    disc: Kept<(Sky, bool, bool, Night)>,
    ticks: Kept<Ticks>,
    land: Kept<(Horizon, f32, Night)>,
    edge: Kept<Day>,
    /// In the sky and on the ground.
    rays: [Kept<Ray>; 2],
    /// The beam over the sky to the name of the book.
    name: Kept<(Sky, f32, f32, Night)>,
}

pub struct Library {
    kit: Kit,
    passage: Passage,
    shelf: Arranged,
    books: Rc<Shelf>,
    /// The colours of everything, by the open book.
    light: Ease<Night>,

    // The sky.
    planets: Planets,
    /// The books on the orbit in their order, and whether they have to be asked for again: the shelf is another one.
    line: Vec<usize>,
    refill: bool,
    /// A cover on an orbit is pressed or pulled.
    pull: Option<Pull>,
    /// The last click that chose a neighbour: when and where.
    clicked: Option<(Instant, (f32, f32))>,
    /// Percent of the open book, and of the dot: it can be somewhere else.
    home: Glide,
    dot: Glide,
    away: Option<Away>,
    /// The dot is held: how far beside its middle, as a share of the book.
    held: Option<f32>,
    grip: Ease,
    /// What a touch pad has turned since the last chapter.
    turned: f32,
    /// The chapter ticks rise around this share of the book.
    wave: (f32, Ease),
    /// Where the percent stands in this frame. When it changes to the other side of the orbit it goes where it stood last, and comes there.
    told: Option<orbit::Label>,
    side: Option<orbit::Label>,
    slip: Ease,
    /// Books on their way here, and the one that somebody waits for.
    coming: Coming,
    came: Came,
    wish: Option<Wish>,
    hero: Hero,
    news: News,
    piece: (Option<Piece>, Ease),
    /// The book on the orbits under the mouse, its cover or its words.
    near: Option<usize>,

    /// The model has told of something that is not seen here yet.
    late: Option<Task<()>>,

    // The ground.
    spines: Rc<[Arc<Spine>]>,
    /// What the spines were made of, and those before them: their pictures stand in until the new ones are drawn.
    measured: u64,
    former: Rc<[Arc<Spine>]>,
    form: Form,
    row: Row,
    pulled: Option<Key>,
    hand: Option<Hand>,
    /// The last press moved a book: the click that follows means nothing.
    moved: bool,
    /// The last click that pulled a book out: when, where, which.
    twice: Option<(Instant, Point<Pixels>, usize)>,
    /// The spine under the mouse, and all that rise or sink.
    under: Option<Key>,
    lifts: HashMap<Key, Ease>,
    /// The mouse has gone from there into the menu.
    menu_of: Option<Held>,
    scroll: Scroll,
    flights: Vec<Flight>,
    /// The book that the hand carries.
    carried: Option<Carried>,
    /// The colours that were seen last: with a hand that brings another book they are half-way to those of that one.
    seen: Night,
    /// The beam goes from the place it fell on before to the one of the open book; and how strong it is.
    beam_from: f32,
    beam_way: Ease,
    beam_light: Ease,
    grid: Grid,

    /// The first moment: the lamp is lit, the arc runs to its place, the books come up. Once, when the library is seen first.
    dawn: Ease,
    /// Nothing was drawn yet, or for another window: things stand where they belong and do not go there.
    fresh: bool,
    room: Room,
    layer: Layer<Open>,
    sync: Entity<SyncSign>,
    about: Entity<About>,
    pending_editions: bool,
    search: Entity<Field>,
    note: Note,
    /// The hint of the first minutes, under the book that is pulled out.
    carry: Note,
    kept: Drawings,
    _subscriptions: Vec<Subscription>,
}

impl Library {
    pub fn new(kit: Kit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut shelf = Arranged::new(VIEW, &kit, cx);
        if kit.model.read(cx).recall::<View>(VIEW).is_none() {
            shelf.change(|view| (view.group, view.sort) = (Group::Series, Sort::Order), cx);
        }
        let light = lamp(shelf.chosen());
        let search = cx.new(|cx| Field::new(t("library.search"), field_look(&light.at), cx));
        let (about, sync) = (cx.new(|cx| About::new(kit.clone(), cx)), SyncSign::new(&kit, window, cx));
        let subscriptions = vec![
            cx.observe(&kit.pictures, |_, _, cx| cx.notify()),
            cx.observe(&kit.app, |this, _, cx| {
                if this.passage.leaves(cx) {
                    this.send_along(cx);
                    cx.notify();
                }
            }),
            cx.observe(&kit.model, |this, _, cx| {
                if this.kit.is_shown(cx) {
                    return this.follow_model(cx);
                }
                // Nobody sees it: a page that is turned in the reader does not wait for a shelf of a thousand books. It follows when the hand rests.
                this.late = Some(cx.spawn(async move |this, cx| {
                    rest(CALM, cx).await;
                    let _ = this.update(cx, |this, cx| this.follow_model(cx));
                }));
            }),
            cx.subscribe(&kit.model, Self::on_model),
            cx.subscribe(&kit.model, |this, _, stir: &Stir, cx| {
                if let Stir::Newer(book) = *stir {
                    this.goes_on_with(book, cx);
                }
            }),
            cx.subscribe_in(&kit.cloud, window, Self::on_cloud),
            cx.observe(&kit.cloud, |this, _, cx| this.heed_cloud(cx)),
            cx.observe(&kit.updates, |_, _, cx| cx.notify()),
            cx.subscribe_in(&search, window, Self::on_search),
            cx.subscribe(&about, |this, _, Asked::Find(words): &Asked, cx| this.find(words, cx)),
            // The book that was the light is back: it rises from the shelf as it went.
            cx.subscribe(&about, |this, _, Returned(book): &Returned, cx| this.light_up(*book, true, cx)),
        ];
        let books = kit.model.read(cx).shelf();
        let percent = books.books.get(shelf.chosen()).map_or(0., Book::read);
        let quick = |ms| Ease::new(0.).time(Duration::from_millis(ms));
        Self {
            passage: Passage::new(&kit),
            planets: Planets::new(),
            line: Vec::new(),
            refill: true,
            pull: None,
            clicked: None,
            home: Glide::new(percent, 9.).grain(0.02),
            dot: Glide::new(percent, 9.).grain(0.02),
            away: None,
            held: None,
            grip: quick(140),
            turned: 0.,
            // Softly at first: a mouse that only crosses the orbit wakes nothing.
            wave: (0., quick(220).curve(curve::both)),
            told: None,
            side: None,
            slip: Ease::new(1.).time(Duration::from_millis(280)).curve(curve::even),
            coming: Coming::default(),
            came: Came::default(),
            wish: None,
            hero: Hero::new(shelf.chosen()),
            news: News::default(),
            piece: (None, quick(120)),
            near: None,
            late: None,
            spines: Rc::new([]),
            measured: 0,
            former: Rc::new([]),
            form: Form { wide: 1., high: 1. },
            row: Row::new(),
            pulled: None,
            hand: None,
            moved: false,
            twice: None,
            under: None,
            lifts: HashMap::new(),
            menu_of: None,
            scroll: Scroll::new(),
            flights: Vec::new(),
            carried: None,
            seen: light.at,
            beam_from: 0.,
            beam_way: Ease::new(1.).time(TURN).curve(weighty),
            beam_light: Ease::new(1.).time(Duration::from_millis(300)),
            grid: Grid::new(false),
            light,
            dawn: Ease::new(0.).time(Duration::from_millis(1000)).curve(curve::even),
            fresh: true,
            room: room(),
            layer: Layer::new(cx),
            sync,
            about,
            pending_editions: false,
            search,
            note: Note::default(),
            carry: Note::default(),
            kept: Drawings::default(),
            shelf,
            books,
            kit,
            _subscriptions: subscriptions,
        }
    }

    fn say(&mut self, words: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.note.say(words, cx, |this| &mut this.note);
    }

    /// The model has told of a change.
    fn follow_model(&mut self, cx: &mut Context<Self>) {
        self.late = None;
        let shelf = self.kit.model.read(cx).shelf();
        self.tell_gone(&shelf, cx);
        self.shelf.refresh(cx);
        self.arrange(Some(PULL), cx);
        self.heed_cloud(cx);
        self.leave_gone(cx);
        self.settle_dot(cx);
        self.recolour(cx);
    }

    fn on_search(&mut self, _: &Entity<Field>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed(words) => {
                self.shelf.search(words, cx);
                self.scroll.to(0.);
                self.arrange(Some(PULL), cx);
            }
            // The first book that was found comes out.
            FieldEvent::Enter => {
                self.search.update(cx, |field, cx| field.leave(window, cx));
                let found = self.shelf.row.iter().find(|&&book| book != self.shelf.chosen()).map(|&book| (book, 0));
                self.pull(found, cx);
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------------------------------------ the shelf

    fn view_as(&mut self, change: impl FnOnce(&mut View), cx: &mut Context<Self>) {
        self.shelf.change(change, cx);
        self.arrange(Some(PULL), cx);
        self.scroll.to(0.);
    }

    /// Takes away whatever hides books: words, place, states.
    fn show_all(&mut self, cx: &mut Context<Self>) {
        self.search.update(cx, |field, cx| field.clear(cx));
        self.shelf.search("", cx);
        let group = self.shelf.view().group;
        let group = if group == Group::Favorites { Group::Series } else { group };
        self.view_as(|view| *view = View { group, sort: view.sort, ..View::default() }, cx);
    }

    /// What a search has found shall be seen: the filters go, the words stay.
    fn show_found(&mut self, cx: &mut Context<Self>) {
        let words = self.shelf.view().query.clone();
        self.find(&words, cx);
    }

    /// All books with these words, whatever hid them before.
    fn find(&mut self, words: &str, cx: &mut Context<Self>) {
        // Emptied by hand it would tell of that later, and the new words would go with the old ones.
        self.search.update(cx, |field, cx| field.set_text("", cx));
        self.show_all(cx);
        self.search.update(cx, |field, cx| field.set_text(words, cx));
        self.shelf.search(words, cx);
        self.arrange(Some(PULL), cx);
    }

    /// Sizes of the spines. They are reckoned anew when a book, its title or its length changes, and for another window. While somebody
    /// drags the edge of the window they stay.
    fn measure(&mut self, cx: &App) {
        let shelf = self.kit.model.read(cx).shelf();
        if self.spines.is_empty() || picture_scale() == scale() {
            // The highest of them stays under the horizon.
            let free = floor() - Horizon::of(room(), 0.).y(0.) - 6.;
            let most = (free / 350.).clamp(0.6, 1.05);
            // In a high window the books of a small shelf give up some of that for their covers.
            let others = shelf.books.iter().filter(|book| book.state != State::Gone).count().saturating_sub(1);
            self.form.high = row::high_with_faces(Self::view(), others).map_or(most, |high| most.min(high));
            // One series alone has wider books, and larger letters on them.
            let alone =
                shelf.books.first().is_some_and(|one| one.series.is_some() && shelf.books.iter().all(|book| book.series == one.series));
            let most = if alone { 1.35 } else { 1. };
            self.form.wide = spines::wide(&shelf.books, Self::view() - 110.).min(most);
        }
        let Form { wide, high } = self.form;
        // Whether it is read is nothing to its spine: the first page of a new book changes none of them.
        let kind = |book: &'_ Book| {
            disk::name(&(
                book.short.as_ref(),
                book.series.as_deref(),
                book.author.as_ref(),
                book.words,
                book.state == State::Gone,
                book.number.map(f32::to_bits),
            ))
        };
        let what = disk::name(&(shelf.books.iter().map(kind).collect::<Vec<_>>(), wide.to_bits(), high.to_bits()));
        if self.measured != what {
            let new = spines::all(&shelf.books, self.form, cx).into();
            (self.former, self.measured) = (std::mem::replace(&mut self.spines, new), what);
        }
    }

    /// Height of the zone over the ground that belongs to the shelf.
    fn zone(&self) -> f32 {
        (350. * self.form.high).round() + 40.
    }

    /// Width between the margins.
    fn view() -> f32 {
        room().w - 2. * MARGIN
    }

    /// Puts every book where it belongs, in one movement or at once.
    fn arrange(&mut self, time: Option<Duration>, cx: &mut Context<Self>) {
        self.measure(cx);
        self.books = self.kit.model.read(cx).shelf();
        self.refill = true;
        let books = self.books.clone();
        let note = |list: &[usize]| {
            let done = list.iter().filter(|&&book| books.books[book].state == State::Finished).count();
            let books = plural("ui.count.books", list.len() as u64);
            if done == 0 { books } else { fill("library.books.read", &[("books", &books), ("n", &done.to_string())]) }
        };
        let open = self.shelf.chosen();
        self.pulled = self.pulled.filter(|key| key.0 != open && self.shelf.row.contains(&key.0));
        let books = Books {
            sections: &self.shelf.sections,
            spines: &self.spines,
            open,
            pulled: self.pulled,
            note: &note,
            rest: t(match self.shelf.view().group {
                Group::Tag => "library.no.tags",
                Group::Author => "library.no.author",
                // Nothing but books without a series: then these are simply all.
                _ if self.shelf.sections.len() == 1 => "ui.books.all",
                _ => "library.no.series",
            }),
            whole: match self.shelf.view() {
                view if view.group == Group::Favorites => t("ui.group.favorites"),
                view if view.place == Where::Cloud => self.away_words(cx),
                _ => t("ui.books.all"),
            },
            room: Self::view(),
        };
        self.row.arrange(&books, time, cx);
        let rest = books.rest.clone();
        self.grid.lay(&self.shelf, &rest, time.is_some());
        // When the shelf gets shorter the place in it jumps; the books shall not.
        let before = self.scroll.at();
        self.scroll.size(if self.row.scrolls { self.row.width + 2. * MARGIN } else { room().w }, room().w);
        self.row.shift(self.scroll.at() - before);
        cx.notify();
    }

    /// Brings a book of the shelf into view, with some of its neighbours.
    fn reveal(&self, key: Key) {
        if let (Some(slot), Some(spine)) = (self.row.find(key), self.spines.get(key.0)) {
            let stand = self.row.goal(slot);
            self.scroll.reveal(MARGIN + stand.x, MARGIN + stand.x + stand.width(spine), 60.);
        }
    }

    fn reveal_open(&self) {
        if let Some(slot) = self.row.slots.iter().find(|slot| slot.key.0 == self.shelf.chosen()) {
            self.reveal(slot.key);
        }
    }

    // --------------------------------------------------------------------------------------------- the open book

    fn book(&self) -> Option<&Book> {
        self.books.books.get(self.shelf.chosen())
    }

    /// Another book becomes the light of the night. From the shelf it flies up, and the one before it comes down; a neighbour on the
    /// outer orbit travels along it to the middle.
    fn light_up(&mut self, book: usize, from_shelf: bool, cx: &mut Context<Self>) {
        let old = self.shelf.chosen();
        if book == old {
            return;
        }
        self.forget_wish(Some(book));
        let (came, went, beam) = (self.seat(book), self.seat(old), self.beam().0);
        self.light.set(self.seen);
        self.shelf.choose(book);
        self.pulled = None;
        self.arrange(Some(TURN), cx);
        // What was said about the last one is done, unless it was that it is gone.
        if self.books.books.get(old).is_some_and(|book| book.state != State::Gone) {
            self.note = Note::default();
        }
        if from_shelf {
            self.take_off(came, went, old, book);
        } else {
            self.flights.clear();
        }
        self.beam_from = beam;
        self.beam_way.set(0.);
        self.beam_way.to(1.);
        // The cover under the mouse moves away from it.
        (self.away, self.held, self.near, self.under) = (None, None, None, None);
        self.lifts.values_mut().for_each(|lift| lift.to(0.));
        self.settle_dot(cx);
        self.reveal_open();
        self.recolour(cx);
    }

    /// Another device has read on in another book since anything was done here: he comes with that one. Whoever has a book of his own choice in
    /// the sky, or is busy with something, keeps what he sees; at the next start it stands there.
    fn goes_on_with(&mut self, book: usize, cx: &mut Context<Self>) {
        let hand = self.wish.is_some() || self.planets.is_held() || self.held.is_some() || self.away.is_some() || self.pulled.is_some();
        let busy = hand || self.grid.open.target() > 0. || !self.shelf.view().query.trim().is_empty();
        if busy || !self.is_free(cx) || self.shelf.chosen() != self.books.current {
            return;
        }
        self.kit.model.update(cx, |model, cx| model.goes_on_with(book, cx));
        self.kit.reader.update(cx, |reader, cx| reader.reopen(book, cx));
        self.light_up(book, true, cx);
    }

    /// The colours of the open book; also after its cover was measured.
    fn recolour(&mut self, cx: &mut Context<Self>) {
        let own = night(self.shelf.chosen());
        if self.light.target() != own {
            // Somebody changes the theme on the page of the settings: here it is there already when he comes back.
            if self.kit.is_shown(cx) {
                self.light.to(own)
            } else {
                self.light.set(own)
            }
            self.search.update(cx, |field, cx| field.set_look(field_look(&own), cx));
        }
        cx.notify();
    }

    /// Opened by the reader or by the statistics, or the window has another size: everything stands there already.
    fn stand_still(&mut self, cx: &mut Context<Self>) {
        self.flights.clear();
        self.arrange(None, cx);
        self.reveal_open();
        self.beam_way.set(1.);
        let own = night(self.shelf.chosen());
        self.light.set(own);
        self.search.update(cx, |field, cx| field.set_look(field_look(&own), cx));
        self.settle_dot(cx);
    }

    /// Enter: the book that is pulled out becomes the light, in the grid the one under the mouse or the keys; without one, the open book
    /// is read.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.grid.on, self.grid.under, self.pulled) {
            (true, Some((book, _)), _) => self.take(book, cx),
            (false, _, Some((book, _))) => self.light_up(book, true, cx),
            _ => self.read_from_dot(window, cx),
        }
    }

    /// Opens a book, or brings it here first and opens it then.
    fn read(&mut self, book: usize, at: Option<Place>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.books.books.get(book).is_some_and(Book::here) {
            return self.fetch(book, true, window, cx);
        }
        // It comes from where it stands: from the sky, the shelf or the grid. A cover that is still on its way back into the sky turns round
        // where it is.
        let flies = book == self.shelf.chosen() && self.passage.has(Along::Cover, cx);
        if let Some(seat) = self.seat_in_grid(book).or_else(|| self.seat(book)).filter(|_| !flies) {
            passage::starts(seat.cover(book));
        }
        self.kit.clone().read(book, at, window, cx);
    }

    /// A book was opened from outside, a file of the command line for example: it comes from where it stands here.
    fn send_along(&self, cx: &App) {
        let reads = self.kit.app.read(cx).screen() == Screen::Reader;
        let Some(book) = self.kit.reader.read(cx).book().filter(|book| reads && passage::taken() != Some(*book)) else { return };
        if let Some(seat) = self.seat_in_grid(book).or_else(|| self.seat(book)) {
            passage::starts(seat.cover(book));
        }
    }

    /// Reading, by the bar or by its key: the open book at its place, wherever the dot is.
    fn read_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.away = None;
        self.settle_dot(cx);
        to_reader(&self.kit.clone(), self.shelf.chosen(), window, cx);
    }

    fn read_from_dot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A finished book begins anew, unless the dot says where.
        let at = self.book().and_then(|book| self.away.map(|away| away.place(&book.measure)).or_else(|| again(book)));
        self.read(self.shelf.chosen(), at, window, cx);
        self.away = None;
        self.settle_dot(cx);
    }

    fn tell(&mut self, book: usize, window: &mut Window, cx: &mut Context<Self>) {
        // What was said about the shelf does not belong over that page.
        self.note = Note::default();
        self.about.update(cx, |about, cx| about.open(book, window, cx));
    }

    /// Where the dot and the percent belong now; they glide there.
    fn settle_dot(&mut self, cx: &App) {
        let percent = self.reached(cx);
        self.home.to(percent);
        self.dot.to(self.away.map_or(percent, |away| away.share * 100.));
    }

    /// Escape: puts the book back, lets the dot go home, then empties the search, then closes the grid.
    fn back(&mut self, cx: &mut Context<Self>) {
        if self.pulled.is_some() {
            self.pull(None, cx);
        } else if self.go_home(cx) {
        } else if !self.shelf.view().query.is_empty() {
            self.search.update(cx, |field, cx| field.clear(cx));
        } else if self.grid.on {
            self.open_grid(false, cx);
        }
    }

    // --------------------------------------------------------------------------------------------------- drawing

    /// The right button of the mouse on a book.
    fn opens_menu(book: usize, cx: &Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + use<> {
        let this = cx.entity();
        move |event, window, cx| this.update(cx, |this, cx| this.layer.open(Open::Menu(book), Spot::At(event.position), window, cx))
    }

    /// Whether the menu of this book is open: then it stays lit, and nobody has to ask whose menu it is.
    fn has_menu(&self, book: usize) -> bool {
        self.layer.get() == Some(&Open::Menu(book))
    }

    /// The menu is closed: what it was about goes back into the half-dark, unless the mouse is there again.
    fn let_menu_go(&mut self, cx: &mut Context<Self>) {
        let Some(held) = self.menu_of else { return };
        let book = match held {
            Held::Spine(key) | Held::Cover(key) => key.0,
            Held::Near(book) => book,
        };
        if self.has_menu(book) {
            return;
        }
        self.menu_of = None;
        match held {
            Held::Spine(key) => self.touch(key, false, cx),
            Held::Cover(key) => self.touch_cover(key, false, cx),
            Held::Near(book) if self.near == Some(book) => self.near = None,
            Held::Near(_) => {}
        }
    }

    fn popover(&self, frame: Frame, cx: &Context<Self>) -> Popover {
        popover(frame, cx.listener(|this, _: &Close, window, cx| this.layer.close(window, cx)))
    }

    /// Not a single book: only then the shelf itself is said to be empty. Books that were taken off it are still known by their hours.
    fn is_empty(&self) -> bool {
        self.books.books.iter().all(|book| book.state == State::Gone)
    }

    /// A book has left the shelf: a word says that it was this one.
    fn tell_gone(&mut self, now: &Shelf, cx: &mut Context<Self>) {
        let gone = |(old, new): (&Book, &Book)| old.id == new.id && old.state != State::Gone && new.state == State::Gone;
        let gone = self.books.books.iter().zip(&now.books).position(gone);
        // The page about it offers it back, and says it with that.
        if let Some(book) = gone.filter(|&book| !self.about.read(cx).offers_back(book)) {
            let title = self.books.books[book].short.clone();
            self.say(fill("library.gone", &[("title", &title)]), cx);
        }
    }

    /// The open book was taken off the shelf: the one that stands next to its place becomes the light.
    fn leave_gone(&mut self, cx: &mut Context<Self>) {
        if self.is_empty() || self.book().is_none_or(|book| book.state != State::Gone) {
            return;
        }
        let next = self.shelf.nearest().or_else(|| self.books.books.iter().position(|book| book.state != State::Gone));
        if let Some(next) = next {
            self.light_up(next, true, cx);
        }
    }

    /// One step for a notch of the wheel, forward when it is turned down; a touch pad tells many small ways.
    fn notch(&mut self, event: &ScrollEvent) -> Option<bool> {
        const WAY: f32 = 26.;
        self.turned += match event.delta {
            ScrollDelta::Lines(lines) if lines.y == 0. => 0.,
            ScrollDelta::Lines(lines) => WAY.copysign(lines.y),
            ScrollDelta::Pixels(way) => way.y.into(),
        };
        let forward = self.turned < 0.;
        (self.turned.abs() >= WAY).then(|| {
            self.turned = 0.;
            forward
        })
    }

    /// The whole sky: everything over the horizon.
    fn sky(&mut self, sky: &Sky, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut shown = self.planets.shown(sky);
        // The open book may be on its way: from the shelf, between here and the grid, or from another screen.
        let away = self.passage.has(Along::Cover, cx);
        let flies = self.grid.open.at > 0. || self.flights.iter().any(|flight| flight.to.is_none()) || away;
        let mut parts = self.drawings(sky, c, cx);
        parts.extend(self.lantern(sky).map(IntoElement::into_any_element));
        parts.extend(shown.iter().filter(|shown| !(flies && shown.chosen)).map(|shown| self.planet(shown, sky, c, window, cx)));
        if self.is_empty() {
            parts.push(self.beginning(sky, c, cx).into_any_element());
        }
        let (old, new) = self.hero.lights();
        let new = new.min(1. - self.pulled_away());
        if let Some(before) = self.hero.before.filter(|_| old > 0. && !self.is_empty()) {
            parts.extend(self.words(before, old, c, cx).map(IntoElement::into_any_element));
        }
        if !self.is_empty() {
            parts.extend(self.words(self.shelf.chosen(), new, c, cx).map(IntoElement::into_any_element));
        }
        // Large letters that were never drawn before take a slow frame. Those of the book that may be next are made while it waits.
        let next = self.pulled.filter(|key| self.row.find(*key).is_some_and(|slot| self.row.now(slot).out == 1.)).map(|key| key.0);
        if let Some(next) = next.or(self.near).filter(|&book| book != self.shelf.chosen() && self.flights.is_empty()) {
            parts.extend(self.words(next, 0.002, c, cx).map(IntoElement::into_any_element));
        }
        if !self.is_empty() {
            self.fit_button(cx);
            parts.push(self.buttons(c, cx).into_any_element());
        }
        // The place of the open book answers also while its cover still flies there. Not while all books are shown.
        shown.retain(|shown| !(shown.chosen && self.grid.open.at > 0.));
        parts.extend(self.cover_hands(sky, shown, cx));
        parts.extend(self.hands(sky, cx));
        let told = self.planets.told();
        parts.extend(told.into_iter().filter_map(|told| self.beside(told, sky, c, cx)).map(IntoElement::into_any_element));
        parts.extend(self.numbers(sky, c).map(IntoElement::into_any_element));
        parts.extend(self.percent(c, cx).map(IntoElement::into_any_element));
        div().absolute().size_full().children(parts)
    }

    /// The same while nothing of it is seen yet, because somebody is just coming from another screen: whoever presses the book or its button
    /// once more is quicker than the light.
    fn dark_sky(&mut self, sky: &Sky, c: &Night, cx: &mut Context<Self>) -> Div {
        let mut open = self.planets.shown(sky);
        open.retain(|shown| shown.chosen);
        self.fit_button(cx);
        let hands = div().absolute().size_full().children(self.cover_hands(sky, open, cx)).children(self.hands(sky, cx));
        hands.child(self.buttons(c, cx).opacity(0.))
    }

    /// Everything that moves, one frame further.
    fn step(&mut self, window: &Window) {
        let mut moving: Vec<&mut dyn Moves> = vec![
            &mut self.passage,
            &mut self.light,
            &mut self.home,
            &mut self.dot,
            &mut self.planets,
            &mut self.hero.turn,
            &mut self.hero.button,
            &mut self.grip,
            &mut self.wave.1,
            &mut self.slip,
            &mut self.coming,
            &mut self.news,
            &mut self.piece.1,
            &mut self.scroll,
            &mut self.row,
            &mut self.beam_way,
            &mut self.beam_light,
            &mut self.grid,
            &mut self.dawn,
            &mut self.note,
            &mut self.carry,
        ];
        moving.extend(self.lifts.values_mut().map(|lift| lift as &mut dyn Moves));
        moving.extend(self.flights.iter_mut().map(|flight| &mut flight.way as &mut dyn Moves));
        moving.extend(self.carried.as_mut().map(|carried| &mut carried.grip as &mut dyn Moves));
        step(window, &mut moving);
        self.lifts.retain(|_, lift| lift.moving() || lift.at > 0.);
        self.flights.retain(|flight| flight.way.moving());
    }
}

impl Render for Library {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.late.is_some() {
            self.follow_model(cx);
        }
        // The screen that is left keeps its book; whoever comes back finds the one that was read.
        if !self.passage.is_left(cx) && self.shelf.follow() {
            self.fresh = true;
        }
        if let Some(words) = self.kit.asked.take() {
            self.find(&words, cx);
        }
        self.let_menu_go(cx);
        if self.pending_editions
            && self.is_free(cx)
            && !self.passage.is_moving()
            && !self.sync.read(cx).is_open()
            && !crate::ui::layer::is_any_open()
        {
            self.pending_editions = false;
            self.about.update(cx, |about, cx| about.offer_editions(false, window, cx));
        }
        // Another size of the window has another shelf. It is made exactly for it when the size stays.
        let settled = picture_scale() == scale();
        if self.fresh || (self.scroll.view() - room().w).abs() > 0.5 || settled && self.room != room() {
            self.fresh |= self.room != room();
            self.room = if settled { room() } else { self.room };
            self.stand_still(cx);
        }
        let chosen = self.shelf.chosen();
        // While a hand holds the orbit nobody else stands there.
        let refill = self.refill && !self.planets.is_held() && self.line != self.line(cx);
        self.refill &= self.planets.is_held();
        if chosen != self.hero.book || self.fresh || refill {
            self.line = self.line(cx);
            let forward = self.hero.goes_on(&self.shelf.row, chosen);
            // After a pull by hand the words of the last book are gone already as far as the covers are.
            let gone = if self.planets.moving() { (self.planets.share() * 1.6).min(1.) } else { 0. };
            let flies = !self.flights.is_empty();
            self.planets.turn(&self.line, chosen, forward, slots(room()), flies);
            self.hero.show(
                chosen,
                if self.planets.share() > 0. { gone } else { 0. },
                if flies { TURN } else { Duration::from_millis(300) },
            );
        }
        let comes_along = self.passage.is_new(cx) && self.kit.app.read(cx).leaves().is_some();
        if comes_along {
            // The lamp comes from the other screen with its number: nothing runs to its place, and there is no first moment any more.
            self.settle_dot(cx);
            (self.home.at, self.dot.at) = (self.home.target, self.dot.target);
            // The number too: it is on that side of the ring at once where it has its place now.
            (self.told, self.side) = (None, None);
            self.dawn.set(1.);
            // What was on its way when somebody left has arrived meanwhile.
            self.flights.clear();
            self.beam_way.set(1.);
            self.grid.open.set(self.grid.open.target());
        } else if self.dawn.target() == 0. {
            self.dawn.to(1.);
            self.home.set(0.);
            self.dot.set(0.);
            self.settle_dot(cx);
        }
        let on_shelf = self.row.slots.iter().any(|slot| slot.at.is_some() && slot.key.0 == chosen);
        self.beam_light.to(if on_shelf { 1. } else { 0. });
        let open = self.grid.open.at;
        let seat = (open == 0. && !self.is_empty()).then(|| self.in_the_sky().cover(chosen));
        // The ground rises over the whole sky when all books are shown, and so far out of the window that the lamp of a late evening goes too.
        let horizon = Horizon::of(room(), open * (LOW + room().high() * 0.55 + 28.));
        let band = (open == 0. && self.tells()).then_some(0.);
        self.passage.follow(Shared { seat, ground: horizon.bow(), band }, cx);
        self.ask_news(cx);
        self.step(window);
        self.seen = match self.brought() {
            Some((book, share)) => self.light.at.mix(night(book), share),
            None => self.light.at,
        };
        let c = &self.seen.clone();
        let sky = Sky::of(room());
        let today = Rc::new(self.kit.model.read(cx).today());
        // What belongs to this screen alone comes when the last one has gone; the land with the books on it comes from where it was there.
        let (seen, horizon, risen) = (self.passage.comes(), horizon.on(self.passage.ground()), self.passage.risen());
        // The hours and the light on the ground come last: they are drawn anew as long as the land moves.
        let hours = ((seen - 0.4) / 0.6).max(0.);
        self.place_percent(&sky, cx);
        // The small layers hang on their buttons, the others on the page.
        let (mut sort, mut goal, mut layer) = (None, None, None);
        match self.layer.show(window, cx) {
            Some((Open::Sort, frame)) => sort = Some(frame),
            Some((Open::Goal, frame)) => goal = Some(frame),
            Some((Open::Menu(book), frame)) => layer = Some(self.popover(frame, cx).light().child(self.menu(book, c, cx))),
            None => {}
        }
        let head = self.head(c, cx);
        let lit = self.piece.0.map(|piece| (piece, self.piece.1.at));
        let light = self.shine(&sky, c);
        let ray = self.ray(0, &sky, (sky.y, LOW + room().high() * 0.55), None, c).show();
        let name = (!self.is_empty()).then(|| self.beam_of_name(&sky, c).show());
        let under = div().absolute().size_full().children(light).children(name).child(ray).opacity(seen);
        let light = (1. - open * 1.8).max(0.) * self.dawned(0., 0.6) * seen;
        let above = match light {
            0. if open == 0. && !self.is_empty() => Some(self.dark_sky(&sky, c, cx)),
            0. => None,
            _ => Some(self.sky(&sky, c, window, cx).when(light < 1., |sky| sky.opacity(light))),
        };
        let land = self.kept.land.get((horizon, room().h, *c), |(horizon, high, c)| horizon.land(*high, c)).show();
        let line = Horizon::edge(sky.x, c);
        let edge = (horizon, today.clone(), lit, (!self.passage.has(Along::Skyline, cx)).then_some(line), (chosen, hours), *c);
        let edge = self.kept.edge.get(edge, |(horizon, today, lit, line, open, c)| horizon.draw(today, *lit, *line, *open, c)).show();
        let whole = (open == 0. && hours > 0.).then(|| {
            let ray = self.ray(1, &sky, (horizon.y(sky.x), floor()), Some(horizon), c).show();
            // The light under the lamp belongs to the ground: over the horizon the sky has its own.
            let top = horizon.y(sky.x);
            let glow = at(0., top).w_full().h(px(room().h - top)).overflow_hidden();
            let glow = glow.child(self.ground_light(&sky, &horizon, c).top(px(4. - 40.)));
            div().absolute().size_full().opacity(hours).child(glow).child(ray).children(self.hours(&horizon, c))
        });
        let minutes = at(room().w - MARGIN - 300., LOW + room().high() * 0.55 - 62.)
            .w(px(300.))
            .flex()
            .justify_end()
            .opacity(light)
            .child(self.today(&today, goal, Spot::Above, c, cx));
        let ground = (open == 0. && self.passage.wakes(2)).then(|| {
            let books = if self.is_empty() { self.outlines(c, cx) } else { self.ground(c, window, cx) };
            // They stand on the land and come up or down with it.
            div().absolute().size_full().when(seen < 1., |ground| ground.top(px(-risen.round())).opacity(seen)).child(books)
        });
        let grid = (open > 0.).then(|| self.grid(c, window, cx)).map(|grid| grid.when(seen < 1., |grid| grid.opacity(seen)));
        let pieces = (open == 0.).then(|| self.pieces(&today, horizon, cx));
        let tools = (!self.is_empty() && self.passage.wakes(3))
            .then(|| self.tools(sort, c, cx))
            .map(|tools| tools.when(seen < 1., |tools| tools.opacity(seen)));
        let news = (light > 0.).then(|| self.told_news(c)).flatten().map(|news| news.opacity(light));
        let tick = self.tick_tag(&sky, c).filter(|_| open == 0.);
        let piece = self.piece_tag(&today, &horizon, c).filter(|_| open == 0.);
        let flying = self.flying(window, cx);
        // Over the line of tools, where it hides neither a title nor the orbit.
        let note = self.note.get().map(|(words, share)| told(words, share, 46., c));
        self.fresh = false;
        // For the way into the book its cover is needed large, and shall not be made while it flies.
        let calm = !self.passage.is_moving() && self.flights.is_empty() && !self.planets.moving() && open == 0. && !self.is_empty();
        let large = calm.then(|| {
            let (w, h) = reader::cover_size(cx);
            let place = at(sky.x - w / 2., sky.y - h / 2.).opacity(0.002);
            place.child(picture(&self.kit, chosen, (w, h), (w, h), 1., window, cx))
        });
        // The bar of the window lies over all of it: the ground rises under it.
        let scene = div()
            .absolute()
            .size_full()
            .children(large)
            .child(under)
            .children(above)
            .child(land)
            .child(edge)
            .children(whole)
            .children(ground)
            .children((light > 0.).then_some(minutes))
            .children(news)
            .children(pieces)
            .children(grid)
            .children(tools)
            .children(tick)
            .children(piece)
            .children(flying);
        let own = Own { lamp: self.own_lamp(&sky), night: *c, edge: Some(line), band: None, over: None };
        let passing = self.passage.flying(own, window, cx);
        super::page(&self.passage, c, Some(scene.into_any_element()), head, window, cx)
            .on_action(cx.listener(|this, _: &keys::Left, _, cx| this.walk(-1, cx)))
            .on_action(cx.listener(|this, _: &keys::Right, _, cx| this.walk(1, cx)))
            .on_action(cx.listener(|this, _: &keys::Up, _, cx| this.climb(false, cx)))
            .on_action(cx.listener(|this, _: &keys::Down, _, cx| this.climb(true, cx)))
            .on_action(cx.listener(|this, _: &keys::First, _, cx| this.walk(isize::MIN, cx)))
            .on_action(cx.listener(|this, _: &keys::Last, _, cx| this.walk(isize::MAX, cx)))
            .on_action(cx.listener(|this, _: &keys::Open, window, cx| this.enter(window, cx)))
            .on_action(cx.listener(|this, _: &keys::ToReader, window, cx| this.read_open(window, cx)))
            .on_action(cx.listener(|this, _: &keys::Find, window, cx| this.search.update(cx, |field, cx| field.focus(window, cx))))
            .on_action(cx.listener(|this, _: &keys::Back, _, cx| this.back(cx)))
            // A press on nothing lets the dot go home.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| _ = this.go_home(cx)))
            // Also over the veil of the page about a book.
            .children(note.map(crate::ui::above))
            .children(layer)
            .children(passing)
            .child(self.about.clone())
    }
}
