//! Statistics. On the left the book that is read: its cover throws light on the day when it will be finished, and that day
//! follows the hand. On the right a period, and at its heart the ring of the year: the days in the colours of their books, the
//! hours of the day inside. Beside a month the ring is small and says where in the year it lies; for a year it grows, and the columns go
//! down to the ground under it. All time belongs to the pile of all books: it comes into the middle and is measured, beside it stand the
//! records.
//!
//! One thing lies under the mouse (`Under`). It becomes a `Light`, a light becomes a `Sum`, and ring, columns, hours, pile, the
//! last days of the book and the words in the middle all show their part of that same sum.
mod brush;
mod chart;
mod heart;
mod left;
mod light;
mod near;
mod notes;
mod pile;
mod places;
mod plate;
mod right;
mod ring;
mod row;
mod scene;
mod series;
mod share;
mod side;
mod stage;
mod swap;
mod told;
mod week;
mod words;
mod year;

use super::{
    about::{About, again},
    palette::chart_tones,
    sync::SyncSign,
    *,
};
use crate::{
    cloud::CloudEvent,
    keys,
    model::{Bar, BookDays, BookShare, Counters, Day, Device, Event, Model, Period, Piece, Report, Span, State, span_name, speed},
    reader::Wheel,
};
use brush::painted;
use chart::{Lit, Plan};
use light::{Light, Sum};
use pile::Pile;
use places::Places;
use plate::{Plate, Thing, Told};
use right::{heading, label, remark};
use ring::{Cells, Ring, Year};
use row::{Content, Lengths, Row};
use scene::{Lead, Scene, When};
use share::{Keeps, OfDay};
use side::{Ending, Forecast, Side, Usual};
use stage::Stage;
use std::time::Duration;
use swap::Swap;
use year::Around;

/// What was chosen: everything else goes dark.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lens {
    Book(usize),
    Device(Device),
}

/// What is under the mouse.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Under {
    /// A column of the chart and a piece of the ribbon under it.
    Column(usize),
    Strip(usize),
    /// A day: in the ring, on the left, in the week of the goal, in the row of the month around it.
    Day(u32),
    /// 202612
    Month(u32),
    /// An hour of the day and how many from there on: one in the ring, a stretch of reading in the diary of a day.
    Hours(u32, u32),
    /// All Mondays, all Tuesdays.
    Weekday(usize),
    /// The hours with the most reading, the days in a row until today, the longest row, the longest day.
    Peak,
    Row,
    Record,
    Best,
    /// The days of one shade of the ring; all days with reading.
    Shade(usize),
    Active,
    Book(usize),
    Device(Device),
    /// The middle of the ring.
    Hub,
    /// The number of words; how high they would lie as paper.
    Words,
    Paper,
    Goal,
    /// The days that come, or the words about them.
    Plan,
}

/// The big figure and what stands under it.
#[derive(Clone, PartialEq, Default)]
struct Head {
    minutes: u32,
    /// Words that were read in this time, and on how many of its days.
    count: u64,
    active: u32,
    /// How many days it has of which somebody knows, and the minutes on them. No days when most of the time has no date.
    known: u32,
    dated: u32,
    /// Words a minute, by the seconds and not by the full minutes: the book on the left says the same.
    speed: u32,
    words: SharedString,
    /// More or less than before.
    more: SharedString,
    /// It is the time of the book that throws the light.
    warm: bool,
}

pub struct Stats {
    kit: Kit,
    passage: Passage,
    /// Today and the goal of the day, as the model said them last.
    today: u32,
    daily: u32,
    period: Period,
    /// The periods one came from by pressing something in them.
    outer: Vec<Period>,
    lens: Option<Lens>,
    under: Option<Under>,
    /// The area that the mouse is in: when it goes from one to the next, the new one may speak before the old one is left.
    area: &'static str,
    /// What a press began on.
    pressed: Option<Under>,
    stage: Stage,
    /// The month around a single day.
    near: Option<Rc<Report>>,

    /// All reading hour by hour; what of it belongs to the period and to what was chosen; what is under the mouse.
    pieces: Rc<[Piece]>,
    whole: Rc<Sum>,
    told: Option<(Light, Rc<Sum>)>,
    /// The minutes that are said about what is under the mouse, and those of its books.
    said: (u32, Vec<(usize, u32)>),
    /// The minutes of a single day by book and hour.
    of_day: OfDay,
    /// The days of this week; the hours of a single day with their books.
    this_week: Rc<Sum>,
    diary: Vec<near::Entry>,
    /// The ring and everything on it.
    around: Around,
    /// How far the ring has grown, 0 beside a month, 1 for a year; how far the pile of all books has come into the middle.
    grown: Ease,
    piled: Ease,
    /// Seconds that reach the upper edge of the chart.
    most: Ease,
    /// The book at the foot of every column.
    foot: Swap<Option<usize>>,
    tones: Vec<Option<Ease<Hsla>>>,
    colours: Ease<Night>,
    /// The light on the left: how strong it is, and the colours. The circles of the week.
    light: Kept<(f32, Night)>,
    circles: Kept<week::Circles>,
    /// The light on the columns, how strong it is, and that on the days that come.
    lit: (Option<Lit>, Ease),
    coming: Ease,
    side: Side,
    pile: Pile,
    /// The books of the period, with minutes that add up to its own.
    books: Vec<BookShare>,
    row: Row,
    lengths: Lengths,
    /// Seconds on every device in the period.
    devices: [f32; 4],
    /// Seconds that are usually read on a Monday, a Tuesday, see `notes`.
    usual: [f32; 7],
    /// Days with reading that all time has: with the first ones there is nothing to compare yet.
    days_read: u32,
    /// All time has no chart: it is too short, or its hours have no days.
    bare: bool,
    head: Swap<Head>,
    plate: Plate,
    /// Minutes of the goal while they are dragged.
    goal: Option<u32>,
    sync: Entity<SyncSign>,
    /// The menu of a book in the pile.
    menu: Layer<usize>,
    about: Entity<About>,
    note: Note,
    wheel: Wheel,
    /// The book that `Kit::told_book` named last.
    told_book: usize,
    /// The model has something new, or this is another room.
    stale: bool,
    room: Room,
    _watch: [Subscription; 7],
}

pub fn view(kit: Kit, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Stats::new(kit, window, cx)).into()
}

/// From so many days with reading on there are habits and records.
const HABIT: u32 = 3;

/// The period that is seen first: this month. For somebody who has just moved in it is all time: as long as hardly any day has reading, "0
/// minutes" would be the first thing he is told, though he has read for many hours.
fn first_period(model: &Model) -> Period {
    // He sees them come in, too.
    let has_moved_in = model.moving_in().is_some() || has_moved_in(&model.report(Span::All, 0, None));
    Period::new(if has_moved_in { Span::All } else { Span::Month }, model.today().date)
}

/// Whether most hours come from an older program, which wrote down no days, and there are hardly any new ones.
fn has_moved_in(all: &Report) -> bool {
    let undated = words::undated(all);
    all.active_days < HABIT && undated > 0 && undated * 2 > all.minutes
}

impl Stats {
    fn new(kit: Kit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (about, sync) = (cx.new(|cx| About::new(kit.clone(), cx)), SyncSign::new(&kit, window, cx));
        let watch = [
            cx.subscribe_in(&about, window, |this: &mut Self, _, Asked::Find(words): &Asked, window, cx| this.kit.find(words, window, cx)),
            // The sign in the bar says why.
            cx.subscribe_in(&kit.cloud, window, |this: &mut Self, _, event: &CloudEvent, window, cx| {
                if matches!(event, CloudEvent::Failed(_)) && this.kit.is_shown(cx) {
                    this.sync.update(cx, |sync, cx| sync.open(window, cx));
                }
            }),
            cx.observe(&kit.cloud, |_, _, cx| cx.notify()),
            cx.observe(&kit.model, |this: &mut Self, _, cx| {
                this.stale = true;
                cx.notify();
            }),
            cx.subscribe(&kit.model, |this: &mut Self, _, event: &Event, cx| match event {
                // Every index means another book now.
                Event::Swapped => this.forget(cx),
                // The page about a book could not do what was asked for.
                Event::Refused(why) if this.kit.is_shown(cx) => this.note.say(why.clone(), cx, |this| &mut this.note),
                _ => {}
            }),
            cx.observe(&kit.pictures, |_, _, cx| cx.notify()),
            cx.observe(&kit.app, |this: &mut Self, _, cx| {
                if this.passage.leaves(cx) {
                    cx.notify();
                }
            }),
        ];
        let model = kit.model.read(cx);
        let (today, shelf) = (model.today().date, model.shelf());
        let period = first_period(model);
        let percent = shelf.open_book().map_or(0., |book| book.percent);
        let soft = |ms: u64| Ease::new(0.).time(Duration::from_millis(ms));
        let mut this = Self {
            passage: Passage::new(&kit),
            today,
            daily: 0,
            period,
            outer: Vec::new(),
            lens: None,
            under: None,
            area: "",
            pressed: None,
            stage: Stage::new(Scene::new(period, model, &OfDay::default())),
            near: None,
            pieces: model.pieces(),
            whole: Rc::default(),
            told: None,
            said: (0, Vec::new()),
            of_day: OfDay::default(),
            this_week: Rc::default(),
            diary: Vec::new(),
            around: Around::new(Year::of(today)),
            grown: soft(460).curve(curve::both),
            piled: soft(460).curve(curve::both),
            most: Ease::new(1800.).time(Duration::from_millis(260)),
            foot: Swap::new(None, 260),
            tones: Vec::new(),
            colours: lamp(shelf.current),
            light: Kept::default(),
            circles: Kept::default(),
            lit: (None, soft(150)),
            coming: soft(150),
            side: Side::new(shelf.current, percent),
            pile: Pile::new(),
            books: Vec::new(),
            row: Row::new(),
            lengths: Lengths::new(),
            devices: [0.; 4],
            usual: [0.; 7],
            days_read: 0,
            bare: false,
            head: Swap::new(Head::default(), 240),
            plate: Plate::new(),
            goal: None,
            sync,
            menu: Layer::new(cx),
            about,
            note: Note::default(),
            wheel: Wheel::default(),
            told_book: kit.told_book(cx),
            stale: false,
            room: room(),
            kit,
            _watch: watch,
        };
        this.refresh(true, cx);
        this.head.set(this.head_now());
        this
    }

    /// Another shelf: everything begins anew.
    fn forget(&mut self, cx: &mut Context<Self>) {
        let model = self.kit.model.read(cx);
        let (today, shelf) = (model.today().date, model.shelf());
        self.period = first_period(model);
        self.stage = Stage::new(Scene::new(self.period, model, &OfDay::default()));
        self.around = Around::new(Year::of(today));
        (self.lens, self.under, self.told, self.pile) = (None, None, None, Pile::new());
        self.foot.set(None);
        self.outer.clear();
        self.tones.clear();
        self.side = Side::new(shelf.current, shelf.open_book().map_or(0., |book| book.percent));
        self.stale = true;
        cx.notify();
    }

    // --------------------------------------------------------------------------------------------------- what is shown

    fn report(&self) -> Rc<Report> {
        self.stage.scene().report.clone()
    }

    /// The report of the period for the chosen book, or for all of them.
    fn read(&self, cx: &App) -> Rc<Report> {
        match self.lens {
            Some(Lens::Book(_)) => self.kit.model.read(cx).report(self.period.span, self.period.date, self.chosen()),
            _ => self.report(),
        }
    }

    fn chosen(&self) -> Option<usize> {
        if let Some(Lens::Book(book)) = self.lens { Some(book) } else { None }
    }

    /// The book on the left: the one that was chosen, or the open one.
    fn lit_book(&self, cx: &App) -> usize {
        self.chosen().unwrap_or_else(|| self.kit.told_book(cx))
    }

    /// Whether the ring is the heart of this period.
    fn is_large(&self) -> bool {
        self.period.span == Span::Year
    }

    /// Whether the pile is.
    fn is_piled(&self) -> bool {
        self.period.span == Span::All
    }

    /// Where everything stands in this frame.
    fn places(&self) -> Places {
        Places::now(room(), self.grown.at, self.piled.at, self.bare)
    }

    /// Where it comes to rest.
    fn rest(&self) -> Places {
        Places::now(room(), self.is_large() as u8 as f32, self.is_piled() as u8 as f32, self.bare)
    }

    /// Whether there are only one or two days with reading in all.
    fn is_young(&self) -> bool {
        self.days_read < HABIT
    }

    /// Takes everything anew from the model and sends it to its places.
    fn refresh(&mut self, at_once: bool, cx: &mut Context<Self>) {
        self.stale = false;
        let model = self.kit.model.clone();
        let model = model.read(cx);
        let now = model.today();
        // Midnight: who looks at today, or at the week that goes on, looks at the new one.
        if self.period.date == self.today && self.period.span != Span::All && !self.shows(now.date) {
            self.period.date = now.date;
        }
        (self.today, self.daily) = (now.date, now.goal);
        self.pieces = model.pieces();
        let ever = model.report(Span::All, now.date, None);
        (self.days_read, self.bare) = (ever.active_days, ever.active_days == 0 || scene::is_short(ever.from, now.date));
        let (large, all) = (self.is_large() as u8 as f32, self.is_piled() as u8 as f32);
        if at_once {
            self.grown.set(large);
            self.piled.set(all);
        } else {
            self.grown.to(large);
            self.piled.to(all);
        }
        let places = self.rest();
        let same = self.stage.scene().period == self.period && !at_once;
        let (shelf, open) = (model.shelf(), self.kit.told_book(cx));
        let keeps = Keeps { open, shelf: &shelf };
        self.of_day = match self.period.span {
            Span::Day => OfDay::new(&self.pieces, self.period.date, model.report(Span::Day, self.period.date, None).minutes, keeps),
            _ => OfDay::default(),
        };
        self.stage.show(Scene::new(self.period, model, &self.of_day));
        self.near = (self.period.span == Span::Day).then(|| model.report(Span::Month, self.period.date, None));
        let report = self.report();
        // What was not read, or not read on, in this period cannot stay chosen: nobody could let it go.
        let there = match self.lens {
            Some(Lens::Book(book)) => report.books.iter().any(|share| share.book == book && share.minutes > 0),
            Some(Lens::Device(device)) => report.devices.iter().any(|share| share.device == device && share.minutes > 0),
            None => true,
        };
        if !there {
            self.lens = None;
        }
        self.whole = Rc::new(Sum::of(&self.pieces, &[&self.light_of_period(), &self.light_of_lens()]));
        let monday = numbers::shift(self.today, -(numbers::weekday(self.today) as i32));
        self.this_week = Rc::new(Sum::of(&self.pieces, &[&Light::days(monday, numbers::shift(monday, 6))]));
        self.diary = if self.near.is_some() { near::diary(&self.pieces, self.period.date, &self.of_day) } else { Vec::new() };
        self.usual = notes::usual_week(&self.pieces, &self.light_of_lens(), ever.from, report.to.min(self.today));
        let lit = self.lit_book(cx);
        self.books = shares(&report, &self.of_day, keeps);
        self.pile.lay(&self.books, (places.pile, self.is_piled() && self.bare), self.chosen(), at_once);
        // A chosen device is one of all: its own light would leave nothing else of the bar.
        let lens = Light { device: None, ..self.light_of_lens() };
        self.devices =
            if self.is_piled() { devices_of(&self.read(cx)) } else { Sum::of(&self.pieces, &[&self.light_of_period(), &lens]).devices };
        // Some seconds in which a book was looked into are no reading.
        if words::minutes(self.devices.iter().sum()) == 0 {
            self.devices = [0.; 4];
        }
        self.lengths.show(self.on_devices(cx), places.narrow, at_once);
        let content = self.row_now(cx);
        self.row.show(content, at_once);
        let percent = model.shelf().books.get(lit).map_or(0., |book| book.percent);
        if at_once && lit != self.side.book() {
            self.side = Side::new(lit, percent);
        }
        self.side.show(lit, percent);
        if !same {
            self.most.set(self.stage.scene().most);
        }
        self.fit_plan(cx);
        if at_once {
            self.foot.set(Some(lit));
            self.colours.set(night(lit));
        } else {
            self.foot.show(Some(lit));
            self.colours.to(night(lit));
        }
        self.paint_books(cx);
        let under = self.under.take();
        self.point(under, cx);
        self.shine(at_once, cx);
        // Over a large ring the head is gone: it goes with the words it had, and comes back with the new ones.
        let head = self.head_now();
        if self.grown.at > 0.5 {
            self.head.set(head);
        } else if !self.is_large() || at_once {
            self.head.show(head);
        }
    }

    /// The chart is as high as its longest column, or as the days that come when somebody means to read more than ever.
    fn fit_plan(&mut self, cx: &App) {
        let scene = self.stage.scene();
        let plan = self.plan(cx).filter(|_| scene.ahead().is_some()).map_or(0., |plan| plan.pace * 60. * 1.04);
        self.most.to(scene.most.max(plan));
    }

    /// The days around the one that is shown, with the part of the chosen book.
    fn row_now(&self, cx: &App) -> Content {
        let Some(month) = &self.near else { return Content::default() };
        let days = |report: &Report| report.bars.iter().map(|bar| f64::from(words::drawn(bar.read.seconds as f32))).collect();
        let own = self.chosen().map(|book| self.kit.model.read(cx).report(Span::Month, self.period.date, Some(book)));
        // A name for the first day of every seven.
        let name = |bar: &Bar| (bar.key % 100 % 7 == 1).then(|| (bar.key % 100).to_string().into());
        Content {
            all: days(month),
            own: own.map(|own| days(&own)),
            names: month.bars.iter().map(name).collect(),
            lit: month.bars.iter().position(|bar| bar.key == self.period.date),
            passed: month.days as usize,
        }
    }

    /// Every book has its colour in the charts, the same one in every period; those that are not chosen go dark.
    fn paint_books(&mut self, cx: &App) {
        let lit = self.lit_book(cx);
        let model = self.kit.model.read(cx);
        let all = model.report(Span::All, self.today, None);
        let mut books: Vec<usize> = all.books.iter().map(|share| share.book).collect();
        if !books.contains(&lit) {
            books.push(lit);
        }
        let only = if let Some(Under::Book(book)) = self.under { Some(book) } else { self.chosen() };
        let room = night(lit).room;
        // An empty shelf has no book, but a light.
        let count = model.shelf().books.len().max(lit + 1);
        self.tones.resize_with(count.max(self.tones.len()), || None);
        self.around.inks.resize(self.tones.len(), night(lit).act);
        for (&book, tone) in books.iter().zip(chart_tones(&books, lit)) {
            self.around.inks[book] = tone;
            let dark = only.is_some_and(|only| only != book) || matches!(self.lens, Some(Lens::Device(_)));
            let tone = if dark { room.mix(tone, 0.34) } else { tone };
            match &mut self.tones[book] {
                Some(ease) => ease.to(tone),
                new => *new = Some(Ease::new(tone).time(Duration::from_millis(200))),
            }
        }
    }

    fn tones(&self) -> Rc<[Hsla]> {
        let act = self.colours.at.act;
        self.tones.iter().map(|tone| tone.as_ref().map_or(act, |tone| tone.at)).collect()
    }

    fn head_now(&self) -> Head {
        let (report, today) = (self.report(), self.today);
        let title = words::title(self.period, &report, self.around.begun, today);
        let part = |seconds: f64| numbers::share((seconds / report.total.seconds.max(1.)) as f32);
        let (active, dated) = (self.whole.active(), words::minutes(self.whole.seconds as f32));
        let head = |minutes: u32, read: Counters, words: SharedString| {
            let known = if dated * 2 >= minutes { self.known_days() } else { 0 };
            Head { minutes, count: read.words as u64, active, known, dated, speed: speed(read), words, ..Head::default() }
        };
        // Since when days are written down belongs to all books together.
        let title = if self.lens.is_some() && self.is_piled() && words::undated(&report) > 0 { t("stats.of.ever") } else { title };
        match self.lens {
            Some(Lens::Book(book)) => {
                let share = self.books.iter().find(|share| share.book == book);
                let (minutes, read) = share.map_or((0, Counters::default()), |share| (share.minutes, share.read));
                let words = fill("stats.with.book", &[("share", &part(read.seconds)), ("title", &title)]);
                Head { warm: true, ..head(minutes, read, words) }
            }
            Some(Lens::Device(device)) => {
                let read = report.devices.iter().find(|share| share.device == device).map_or(Counters::default(), |share| share.read);
                let on = pick("stats.devices.on", device as usize);
                let words = fill("stats.with.device", &[("device", &on), ("share", &part(read.seconds)), ("title", &title)]);
                head(self.minutes_on_devices()[device as usize], read, words)
            }
            None => {
                let more = words::compared(self.period, &report, today).map(|more| format!(", {more}").into());
                Head { more: more.unwrap_or_default(), ..head(report.minutes, report.total, title) }
            }
        }
    }

    // ------------------------------------------------------------------------------------------------------- the hand

    fn go(&mut self, period: Period, cx: &mut Context<Self>) {
        // Another day of the same month is no other month: the chart stays where it is.
        if period.span != self.period.span || !self.shows(period.date) {
            self.period = period;
        }
        self.point(None, cx);
        self.refresh(false, cx);
        cx.notify();
    }

    /// Whether the time that is shown holds this day.
    fn shows(&self, date: u32) -> bool {
        let report = self.report();
        (report.from..=report.to).contains(&date)
    }

    fn turn(&mut self, by: i32, cx: &mut Context<Self>) {
        let report = self.report();
        if if by < 0 { report.has_earlier } else { report.has_later } {
            // A day that is left for its neighbour is still a day of the month one came from, unless that is another one now.
            let next = self.period.moved(by);
            let holds = |outer: &Period| model_holds(&self.kit, *outer, next, cx);
            if !self.outer.last().is_some_and(holds) {
                self.outer.clear();
            }
            self.go(next, cx);
        } else {
            self.stage.knock(by);
            cx.notify();
        }
    }

    /// To the period of today, or to the first one with reading.
    fn jump(&mut self, last: bool, cx: &mut Context<Self>) {
        let first = self.kit.model.read(cx).report(Span::All, self.today, None).from;
        let date = if last { self.today } else { first };
        if !self.shows(date) {
            self.outer.clear();
            self.go(Period::new(self.period.span, date), cx);
        }
    }

    /// One notch of the wheel is one period: up is earlier.
    fn roll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let by = notches(&mut self.wheel, event);
        if by != 0 && self.pressed.is_none() {
            self.turn(by, cx);
        }
    }

    /// The wheel over the forecast: up for more minutes.
    fn roll_pace(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let by = notches(&mut self.wheel, event);
        let Some((book, days)) = self.on_the_left(cx).filter(|_| by != 0) else { return };
        if let Some(forecast) = self.forecast(&book, &days, cx) {
            let step = if forecast.pace >= 60 + 5 * (by > 0) as u32 { 15. } else { 5. };
            self.side.wanted = Some(side::snapped(((forecast.pace as f32 / step).round() - by as f32) * step));
            self.fit_plan(cx);
            self.tell(cx);
        }
    }

    fn enter(&mut self, inside: Period, cx: &mut Context<Self>) {
        // A neighbour is no way inside: the way out stays the same.
        if inside.span != self.period.span {
            self.outer.push(self.period);
        }
        self.go(inside, cx);
    }

    fn leave(&mut self, cx: &mut Context<Self>) -> bool {
        let outer = self.outer.pop();
        if let Some(outer) = outer {
            self.go(outer, cx);
        }
        outer.is_some()
    }

    /// The next larger period, whether one came from there or not; None from all time, unless one came from somewhere.
    fn larger(&self) -> Option<Period> {
        let larger = match self.period.span {
            // The ring beside a month is that of its year.
            Span::Day | Span::Week | Span::Month => Span::Year,
            Span::Year => Span::All,
            Span::All => return self.outer.last().copied(),
        };
        Some(self.outer.last().copied().unwrap_or(Period::new(larger, self.period.date)))
    }

    /// A press on the middle of the ring.
    fn go_up(&mut self, cx: &mut Context<Self>) {
        if !self.leave(cx)
            && let Some(larger) = self.larger()
        {
            self.go(larger, cx);
        }
    }

    /// Chooses a book or a device; the same one again lets it go.
    fn choose(&mut self, lens: Option<Lens>, cx: &mut Context<Self>) {
        self.lens = if self.lens == lens { None } else { lens };
        if let Some(Lens::Book(book)) = self.lens {
            self.pile.reveal(book);
        }
        self.refresh(false, cx);
        cx.notify();
    }

    fn walk(&mut self, down: bool, cx: &mut Context<Self>) {
        let now = self.chosen();
        if let Some(next) = self.pile.next(now, down).filter(|next| Some(*next) != now) {
            self.choose(Some(Lens::Book(next)), cx);
        }
    }

    fn light_of_period(&self) -> Light {
        let report = self.report();
        Light::days(report.from, report.to)
    }

    fn light_of_lens(&self) -> Light {
        match self.lens {
            Some(Lens::Book(book)) => Light { book: Some(book), ..Light::default() },
            Some(Lens::Device(device)) => Light { device: Some(device), ..Light::default() },
            None => Light::default(),
        }
    }

    /// The reading that is under the mouse; None for what is no reading.
    fn light_under(&self, under: Under, cx: &App) -> Option<Light> {
        let scene = self.stage.scene();
        let period = self.light_of_period();
        let days = |from: u32, to: u32| Some(Light::days(from, to));
        match under {
            Under::Column(i) => scene.light_of(i),
            Under::Strip(i) => scene.light_under(i),
            Under::Day(day) => days(day, day),
            Under::Month(month) => days(month * 100 + 1, numbers::shift(words::next_month(month * 100 + 1), -1)),
            Under::Hours(from, count) => Some(Light { hours: Some((from, count)), ..period }),
            Under::Weekday(weekday) => Some(Light { weekday: Some(weekday), ..period }),
            Under::Peak => self.whole.best_hours().map(|(from, count, _)| Light { hours: Some((from, count)), ..period }),
            Under::Row => self.row_of_days(cx).and_then(|(from, to)| days(from, to)),
            Under::Record => self.whole.longest_row().and_then(|(from, to, _)| days(from, to)),
            Under::Best => self.whole.best_day().and_then(|(day, _)| days(day, day)),
            Under::Shade(shade) => Some(Light { some: Some(self.around.days_of_shade(shade)), ..Light::default() }),
            Under::Active => {
                let read = self.whole.days.iter().filter(|(_, day)| day.0 >= 59.95).map(|(date, _)| *date);
                Some(Light { some: Some(read.collect()), ..period })
            }
            Under::Book(book) => Some(Light { book: Some(book), ..period }),
            Under::Device(device) => Some(Light { device: Some(device), ..period }),
            Under::Hub | Under::Words | Under::Paper | Under::Goal | Under::Plan => None,
        }
    }

    /// Something else is under the mouse now.
    fn point(&mut self, under: Option<Under>, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.under, under) == under {
            return;
        }
        // A light that is told about takes the place of a chosen book only when it is one itself.
        self.told = under.and_then(|under| self.light_under(under, cx)).map(|light| {
            let lens = if light.book.is_some() || light.device.is_some() { Light::default() } else { self.light_of_lens() };
            let sum = Sum::of(&self.pieces, &[&light, &lens]);
            (light, Rc::new(sum))
        });
        // Only where days that come are shown a plan is seen.
        let coming = under == Some(Under::Plan) && self.stage.scene().ahead().is_some();
        self.coming.to(coming as u8 as f32);
        self.light_columns();
        self.said = self.minutes_told(cx);
        match self.told.as_ref().map(|(light, _)| light.book) {
            // Of a book all hours count here, also those that have no days.
            Some(Some(book)) => self.pile.single(self.chosen(), book),
            Some(None) => self.pile.pull(self.chosen(), Some(&self.said.1)),
            None => self.pile.pull(self.chosen(), None),
        }
        self.lengths.show(self.on_devices(cx), self.rest().narrow, false);
        self.paint_books(cx);
        self.shine(false, cx);
        self.tell(cx);
    }

    /// The minutes of what is under the mouse and of its books: the same that stand there without the mouse.
    fn minutes_told(&self, cx: &App) -> (u32, Vec<(usize, u32)>) {
        let Some((light, sum)) = &self.told else { return (0, Vec::new()) };
        let (model, chosen) = (self.kit.model.read(cx), self.chosen());
        let (shelf, of_day) = (model.shelf(), &self.of_day);
        let keeps = Keeps { open: self.kit.told_book(cx), shelf: &shelf };
        // Hours of the single day that is open, whatever shows them.
        if let Some(hours) = light.hours.filter(|_| self.period.span == Span::Day && !matches!(self.lens, Some(Lens::Device(_)))) {
            let books = sum.books.iter().map(|part| (part.0, of_day.of(Some(part.0), hours))).collect();
            return (of_day.of(chosen, hours), books);
        }
        // Of all time a device has hours without days too.
        let ever = light.device.filter(|_| self.is_piled()).map(|device| model.read_on(device));
        let parts = ever.as_deref().unwrap_or(&sum.books);
        let whole = match (light.device, self.under) {
            (Some(device), _) if chosen.is_none() => self.minutes_on_devices()[device as usize],
            // Working days and free ones have their part of the week, as it stands over them.
            (_, Some(Under::Strip(i))) if self.lens.is_none() => self.stage.scene().strips.get(i).map_or(0, |strip| strip.minutes),
            _ => words::minutes(parts.iter().map(|part| part.1).sum()),
        };
        // A book that was read nowhere else in this time has the minutes that lie in the pile.
        let usual = |&(book, seconds): &(usize, f32)| {
            let share = self.books.iter().find(|share| share.book == book)?;
            ((share.read.seconds as f32 - seconds).abs() < 0.5).then_some(share.minutes)
        };
        let books = share::among(whole, parts, keeps).into_iter().zip(parts);
        (whole, books.map(|((book, minutes), part)| (book, usual(part).unwrap_or(minutes))).collect())
    }

    /// The light on the columns: of what is under the mouse, or of a chosen device.
    fn light_columns(&mut self) {
        let scene = self.stage.scene();
        let lens = self.light_of_lens();
        let light = match (&self.told, self.lens) {
            (Some((light, sum)), _) => Some((light, sum.clone())),
            (None, Some(Lens::Device(_))) => Some((&lens, self.whole.clone())),
            _ => None,
        };
        // A single book is told by its colour.
        let light = light.filter(|(light, _)| light.book.is_none());
        self.lit.1.to(light.is_some() as u8 as f32);
        // What was told about last keeps its light while the others come back.
        if let Some((light, sum)) = light {
            let parts = scene.lit(&sum);
            let in_hours = scene.period.span == Span::Day;
            // Some days from here to there; all Mondays of them are not all of them.
            let whole_days = light.is_of_days() && light.some.is_none() && light.weekday.is_none() && !in_hours;
            let bright = |(i, column): (usize, &scene::Column)| match light.days {
                Some((from, to)) if whole_days => column.days.0 <= to && from <= column.days.1,
                _ => column.seconds > 0. && parts[i] >= column.seconds * 0.98,
            };
            let bright: Rc<[bool]> = scene.columns.iter().enumerate().map(bright).collect();
            let part = |(i, seconds): (usize, f32)| if bright[i] { 0. } else { seconds };
            let parts = parts.iter().copied().enumerate().map(part).map(|part| if whole_days { 0. } else { part }).collect();
            let c = &self.colours.at;
            let hue = if light.device.is_some() { c.bar[2] } else { c.title };
            self.lit.0 = Some(Lit { period: scene.period, bright, parts, hue });
        }
    }

    /// Lets the plate say what is under the mouse, in the numbers of this moment.
    fn tell(&mut self, cx: &mut Context<Self>) {
        // The plate stays over the part of the screen that it tells about; the book on the left always keeps its light.
        let places = self.rest();
        let of_chart = matches!(self.under, Some(Under::Column(_) | Under::Strip(_) | Under::Plan));
        let edges = (places.side + 12., if of_chart { places.right - 8. } else { room().w - 8. });
        match self.under.and_then(|under| self.told(under, cx)) {
            Some((told, thing)) => self.plate.tell(told, thing, edges, cx),
            None => self.plate.hide(),
        }
        cx.notify();
    }

    /// Where a press on this leads.
    fn lead(&self, under: Under) -> Lead {
        let scene = self.stage.scene();
        let main = || self.told.as_ref().and_then(|(_, sum)| scene::main_book(&sum.books)).map_or(Lead::Nowhere, Lead::Book);
        let day = |day: u32| {
            let known = (self.around.begun..=self.today).contains(&day) && self.period != Period::new(Span::Day, day);
            if known { Lead::Time(Period::new(Span::Day, day)) } else { Lead::Nowhere }
        };
        let month = |month: u32| {
            let (first, last) = (month * 100 + 1, month * 100 + 31);
            let known = last >= self.around.begun && first <= self.today;
            let here = self.period.span == Span::Month && self.period.date / 100 == month;
            if known && !here { Lead::Time(Period::new(Span::Month, first.min(self.today))) } else { Lead::Nowhere }
        };
        match under {
            // An hour has no inside: it leads to the book that was read then most.
            Under::Hours(..) => main(),
            Under::Column(i) => scene.columns.get(i).map_or(Lead::Nowhere, |column| column.leads),
            Under::Strip(i) => scene.strips.get(i).map_or(Lead::Nowhere, |strip| strip.leads),
            Under::Day(date) => day(date),
            Under::Best => self.whole.best_day().map_or(Lead::Nowhere, |best| day(best.0)),
            Under::Month(shown) => month(shown),
            // A row of days is seen best in the month in which it ends.
            Under::Row | Under::Record => {
                let last = self.told.as_ref().filter(|_| self.under == Some(under)).and_then(|(light, _)| light.days);
                last.map_or(Lead::Nowhere, |(_, last)| month(last / 100))
            }
            Under::Book(book) => Lead::Book(book),
            Under::Hub => self.larger().map_or(Lead::Nowhere, Lead::Time),
            _ => Lead::Nowhere,
        }
    }

    fn press(&mut self, under: Under, cx: &mut Context<Self>) {
        // The second click of a double one would fall into the period that is just coming.
        if self.stage.is_zooming() {
            return;
        }
        match self.lead(under) {
            Lead::Time(_) if under == Under::Hub => self.go_up(cx),
            Lead::Time(period) => self.enter(period, cx),
            Lead::Book(book) => self.choose(Some(Lens::Book(book)), cx),
            Lead::Nowhere => {}
        }
    }

    /// The form of the mouse over what lies under it.
    fn cursor(&self) -> CursorStyle {
        match self.under {
            Some(Under::Plan) => CursorStyle::ResizeUpDown,
            Some(under) if self.lead(under) != Lead::Nowhere => CursorStyle::PointingHand,
            _ => CursorStyle::Arrow,
        }
    }

    /// An area of which `find` tells what lies under a point of it. A press leads there when it ends where it began.
    fn area(&self, id: &'static str, find: impl Fn(&Self, f32, f32, &App) -> Option<Under> + 'static, cx: &mut Context<Self>) -> ScrubArea {
        let view = cx.entity();
        let area = scrub(id, move |s, _, cx| {
            view.update(cx, |this, cx| {
                if s.phase == Phase::Leave && this.area != id {
                    return;
                }
                this.area = id;
                let found = if s.phase == Phase::Leave { None } else { find(this, s.x, s.y, cx) };
                // The days that come go up and down with the hand that took them, wherever it goes; a mere click leaves them.
                if s.phase == Phase::Down && found == Some(Under::Plan) {
                    this.side.grabbed = this.plan(cx).map(|plan| (plan.pace, s.y));
                }
                if let (Some(Under::Plan), Phase::Move, Some((start, y))) = (this.pressed, s.phase, this.side.grabbed) {
                    let (high, most) = (this.rest().high, this.most.target());
                    let minutes = start + (y - s.y) / this.stage.scene().scale(high, most) / 60.;
                    // Not over the edge: the chart keeps its scale while the hand is in it.
                    this.side.wanted = Some(side::snapped(minutes.min(most / 60.)));
                    this.tell(cx);
                    return;
                }
                this.pointed(s.phase, found, cx);
            });
        });
        area.cursor(self.cursor())
    }

    /// The mouse is over something, was pressed on it or let go: what every area does then.
    fn pointed(&mut self, phase: Phase, found: Option<Under>, cx: &mut Context<Self>) {
        match phase {
            Phase::Down => self.pressed = found,
            Phase::Up => {
                let pressed = self.pressed.take();
                self.side.grabbed = None;
                self.fit_plan(cx);
                if let Some(under) = found.filter(|_| found == pressed) {
                    self.press(under, cx);
                    // Something else lies there now.
                    return;
                }
            }
            _ => {}
        }
        // Nothing is told about what goes by under the mouse.
        let still = !self.stage.is_zooming() && !self.grown.moving() && !self.piled.moving();
        self.point(found.filter(|_| still), cx);
    }
}

/// The books of a period with the minutes that are said about them, which add up to its own, see `share`.
fn shares(report: &Report, of_day: &OfDay, keeps: Keeps) -> Vec<BookShare> {
    let mut books: Vec<BookShare> = report.books.iter().copied().filter(|share| share.minutes > 0).collect();
    if report.span == Span::Day {
        books.iter_mut().for_each(|share| share.minutes = of_day.of(Some(share.book), (0, 24)));
        return books;
    }
    let parts: Vec<(usize, f32)> = books.iter().map(|share| (share.book, share.read.seconds as f32)).collect();
    books.iter_mut().zip(share::among(report.minutes, &parts, keeps)).for_each(|(share, (_, minutes))| share.minutes = minutes);
    books
}

/// Seconds on every device, also in hours that have no days.
fn devices_of(report: &Report) -> [f32; 4] {
    let mut devices = [0.; 4];
    report.devices.iter().for_each(|share| devices[share.device as usize] = share.read.seconds as f32);
    devices
}

/// Whether a longer period contains a shorter one.
fn model_holds(kit: &Kit, outer: Period, inner: Period, cx: &App) -> bool {
    let report = kit.model.read(cx).report(outer.span, outer.date, None);
    (report.from..=report.to).contains(&inner.date)
}

/// Notches of the wheel, below 0 for up; a stroke on a touch pad is one.
fn notches(wheel: &mut Wheel, event: &ScrollEvent) -> i32 {
    let (lines, precise) = match event.delta {
        ScrollDelta::Lines(lines) => (lines.x + lines.y, false),
        ScrollDelta::Pixels(way) => (f32::from(way.x + way.y) / 20., true),
    };
    wheel.step(lines, precise, now())
}

impl Render for Stats {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The screen that is left keeps its book. Whoever comes finds everything at its place, also after another book was opened.
        if !self.passage.is_left(cx) {
            let told = self.kit.told_book(cx);
            self.stale |= std::mem::replace(&mut self.told_book, told) != told;
            if self.stale || self.room != room() {
                let at_once = self.passage.is_new(cx) || self.room != room();
                self.room = room();
                self.refresh(at_once, cx);
            }
        }
        self.passage.follow(Shared { seat: Some(self.side.seat()), ground: passage::no_ground(), band: None }, cx);
        let mut moving: Vec<&mut dyn Moves> = vec![
            &mut self.passage,
            &mut self.stage,
            &mut self.grown,
            &mut self.piled,
            &mut self.most,
            &mut self.foot,
            &mut self.colours,
            &mut self.lit.1,
            &mut self.coming,
            &mut self.head,
            &mut self.note,
        ];
        moving.extend(self.around.moving());
        moving.extend(self.side.moving());
        moving.extend(self.plate.moving());
        moving.extend(self.pile.moving());
        moving.extend(self.row.moving());
        moving.extend(self.lengths.moving());
        moving.extend(self.tones.iter_mut().flatten().map(|tone| tone as &mut dyn Moves));
        step(window, &mut moving);
        if self.lit.1.at <= 0. {
            self.lit.0 = None;
        }
        self.around.settle();
        let (c, places) = (self.colours.at, self.places());
        let ground = self.ground(&places, &c, cx);
        let extra = self.bar(&c, cx);
        let menu = self.menu(&c, window, cx);
        // All time belongs to the pile: there is no ring then, and no lamp.
        let lamp = (!self.is_piled() && !self.piled.moving()).then(|| self.around.own_lamp(&places));
        let passing = self.passage.flying(Own { lamp, night: c, edge: None, band: None, over: None }, window, cx);
        // What belongs to this screen comes when the last one has gone.
        let comes = self.passage.comes();
        let content = (comes > 0.).then(|| {
            div()
                .absolute()
                .size_full()
                .when(comes < 1., |content| content.opacity(comes))
                .children(self.passage.wakes(3).then(|| self.ring(&places, &c, cx)))
                .child(self.left(&places, &c, window, cx))
                .child(self.head(&places, &c, cx))
                .children(self.passage.wakes(2).then(|| self.chart(&places, &c, cx)))
                .children(self.passage.wakes(3).then(|| self.beside(&places, &c, window, cx)).flatten())
                .children(self.passage.wakes(2).then(|| self.corners(&places, &c, cx)).flatten())
                .children(self.passage.wakes(3).then(|| self.records(&places, &c, cx)).flatten())
                .children(self.passage.wakes(4).then(|| self.books(&places, &c, window, cx)))
                .children(self.passage.wakes(4).then(|| self.devices(&places, &c, cx)))
                .children(self.passage.wakes(4).then(|| self.week(&places, &c, cx)).flatten())
        });
        page(&self.passage, &c, Some(ground), extra, window, cx)
            .on_action(cx.listener(|this, _: &keys::Left, _, cx| this.turn(-1, cx)))
            .on_action(cx.listener(|this, _: &keys::Right, _, cx| this.turn(1, cx)))
            .on_action(cx.listener(|this, _: &keys::Up, _, cx| this.walk(false, cx)))
            .on_action(cx.listener(|this, _: &keys::Down, _, cx| this.walk(true, cx)))
            .on_action(cx.listener(|this, _: &keys::First, _, cx| this.jump(false, cx)))
            .on_action(cx.listener(|this, _: &keys::Last, _, cx| this.jump(true, cx)))
            .on_action(cx.listener(|this, _: &keys::Open, window, cx| {
                let (kit, book) = (this.kit.clone(), this.side.book());
                let from = kit.model.read(cx).shelf().books.get(book).and_then(again);
                kit.read(book, from, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::ToReader, window, cx| to_reader(&this.kit.clone(), this.side.book(), window, cx)))
            .on_action(cx.listener(|this, _: &keys::Back, _, cx| {
                // Back to the true forecast, to all books, out of the time, and then the program leads to the library.
                if this.side.wanted.take().is_some() {
                    this.fit_plan(cx);
                    this.tell(cx);
                } else if this.lens.is_some() {
                    this.choose(None, cx);
                } else if !this.leave(cx) {
                    cx.propagate();
                }
            }))
            .child(
                at(places.side, BAR)
                    .id("time")
                    .w(px(room().w - places.side))
                    .h(px(room().h - BAR))
                    .on_scroll(cx.listener(|this, event, _, cx| this.roll(event, cx))),
            )
            .children(content)
            .children(self.plate.show(&c))
            .children(menu)
            .children(self.note.get().map(|(words, seen)| crate::ui::above(told(words, seen, 46., &c))))
            .children(passing)
            .child(self.about.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Shelf;
    use std::prelude::v1::test;

    fn report(span: Span, minutes: &[(usize, f64)], undated: u32, active_days: u32) -> Report {
        let share = |&(book, minutes): &(usize, f64)| {
            let read = Counters { seconds: minutes * 60., words: 0 };
            BookShare { book, read, minutes: minutes as u32 }
        };
        let seconds = minutes.iter().map(|part| part.1 * 60.).sum();
        Report {
            span,
            from: 20261201,
            to: 20261231,
            bars: Vec::new(),
            total: Counters { seconds, words: 0 },
            minutes: (seconds / 60.) as u32,
            words_per_minute: 0,
            previous: Counters::default(),
            has_earlier: false,
            has_later: false,
            active_days,
            days: 24,
            best_day: None,
            by_day: Vec::new(),
            hours: Vec::new(),
            week_hours: Vec::new(),
            books: minutes.iter().map(share).collect(),
            devices: Vec::new(),
            undated: Counters { seconds: f64::from(undated) * 60., words: 0 },
        }
    }

    #[test]
    fn who_moves_in_sees_all_his_hours_first() {
        let all = |minutes: f64, undated, days| has_moved_in(&report(Span::All, &[(0, minutes)], undated, days));
        // Before the first page, after the first evening, after the third.
        assert_eq!((all(2338., 2338, 0), all(2388., 2338, 1), all(2500., 2338, 3)), (true, true, false));
        // A new reader has nothing to look back on, and for some minutes without a date nobody looks at all time.
        assert_eq!((all(0., 0, 0), all(20., 0, 1), all(100., 4, 2)), (false, false, false));
    }

    #[test]
    fn books_add_up_to_their_time_and_what_was_only_looked_into_is_none() {
        let shelf = Shelf { books: vec![Book::default(); 3], ..Shelf::default() };
        let month = report(Span::Month, &[(0, 12.66), (1, 7.6), (2, 0.5)], 0, 1);
        let books = shares(&month, &OfDay::default(), Keeps { open: 9, shelf: &shelf });
        assert_eq!(books.iter().map(|share| (share.book, share.minutes)).collect::<Vec<_>>(), [(0, 13), (1, 7)]);
    }
}
