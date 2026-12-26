//! What the program knows: the shelf over `orbit_core::shelf` in one data folder, places and bookmarks, hours of reading and
//! their reports, pictures of the covers. The screens read it and ask it for changes; they never see a file.
//!
//! ```ignore
//! let model = cx.new(|cx| Model::new(data, example, cx));        // some milliseconds: the first frame has the shelf
//! let pictures = cx.new(|cx| Pictures::new(&model, cx));
//! ```
//! A cold disk is slower. Who starts `Loaded::open` on a thread before the platform and gives the result to `Model::with` does
//! not wait for it.
//!
//! | file | |
//! |---|---|
//! | `desk` | everything in the memory, without the window |
//! | `keeper` | brings changes to the disk; `fresh` is what comes back from there after a round of the exchange |
//! | `places` | whose place in a book holds, and when somebody is asked |
//! | `parked` | the shelf that is not seen just now, and its return |
//! | `ledger` | hours of reading and reports |
//! | `ends` | on which day a book was read to its end |
//! | `about` | names, files, what lies elsewhere |
//! | `bell`, `bin` | work beside the window; the recycle bin |
mod about;
mod arrange;
mod bell;
mod bin;
pub mod clock;
mod desk;
mod ends;
#[cfg(test)]
mod exchange;
#[cfg(test)]
mod files_tests;
pub mod fill;
mod fresh;
mod index;
mod keeper;
mod ledger;
mod parked;
mod period;
mod pictures;
mod places;
mod shelf;
mod store;
#[cfg(test)]
mod tests;
mod texts;

pub use about::{Away, Elsewhere, FileFacts, Known, Words};
pub use arrange::{Counts, Group, Section, Sort, View, Where};
pub use bell::{Bell, Gate, aside, lock};
pub use desk::{Import, News, arrived};
#[cfg(test)]
pub use ends::{days_until, read_days};
#[cfg(test)]
pub use ledger::Session;
pub use ledger::{Bar, BookDays, BookShare, Device, Piece, Report, Today, speed};
pub use orbit_core::{
    history::{Day, Span, Streak},
    statistics::Counters,
};
pub use period::{Period, span_name};
pub use pictures::{Paper, Pictures};
pub use shelf::{Book, FINISHED, Shelf, State};
pub use store::{CloudBook, Loaded, There, shelf_folder};
pub use texts::Texts;

use crate::{
    book::Place,
    disk, start,
    told::{alone, reason, told},
    ui::{fill as fill_in, t},
};
use desk::Desk;
use fresh::Fresh;
use gpui::{AppContext as _, Context, EventEmitter, SharedString, Subscription, Task, WeakEntity};
use keeper::Flusher;
use orbit_core::{
    progress, shelf as core,
    trouble::{Code, Trouble},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

/// Lies in the data folder, for all its shelves.
const PROGRAM: &str = "program.json";
/// What the background finds within this time is told together.
const LOT: Duration = Duration::from_millis(300);
/// Files that are read at the same time when many of them come.
const READERS: usize = 3;
/// What stands in the log when a thread that worked on a file came to no end.
const BROKEN: &str = "the thread that did it is gone";

/// Told besides `cx.notify()`: what a screen may want to answer once.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Another shelf is in this model now, the example or the own one: every index means another book.
    Swapped,
    /// A file was added: the index of its book.
    Added(usize),
    /// The same for a book that stood on the shelf already.
    Known(usize),
    /// A file could not be added, read or deleted; a sentence for the reader.
    Refused(SharedString),
}

/// Told to the parts behind the screens: the exchange, and the reader that has the book open.
#[derive(Clone, Debug, PartialEq)]
pub enum Stir {
    /// Somebody begins to read this book.
    Opened(usize),
    /// A page, a bookmark, a name, a star: something that the other devices do not know yet.
    Changed,
    /// Somebody is reading.
    Read,
    /// The book is at another place, which was read on another device.
    Moved(usize, Place),
    /// Another device has read on in this book, which is not the present one, after everything that was done here.
    Newer(usize),
    /// The book has another text now.
    Renewed(usize),
    /// The book is not on the shelf any more.
    Gone(usize),
    /// The books folder or the shelf have other files than before.
    Files,
    /// Books or covers have come that nobody has seen yet.
    Covers,
}

/// The shelf on the disk, for work behind the window.
#[derive(Clone)]
pub struct Library {
    flusher: Flusher,
    folder: PathBuf,
}

impl Library {
    pub fn shelf(&self) -> &Arc<Mutex<core::Shelf>> {
        self.flusher.shelf()
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Everything that the window has changed is on the disk when this returns.
    pub fn flush(&self) {
        self.flusher.flush();
    }

    /// Whether it is the same one: another shelf may be seen by now.
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(self.shelf(), other.shelf())
    }
}

pub struct Model {
    desk: Desk,
    /// The other shelf, the example or the own one, when it was seen before.
    parked: Option<Desk>,
    data: PathBuf,
    example: bool,
    /// `program.json`
    remembered: BTreeMap<String, serde_json::Value>,
    adding: usize,
    /// Of those only a few are read at the same time.
    gate: Gate,
    /// The invented shelf is being made.
    making: bool,
    /// Books of the old library that have come over already, and all of them.
    moving: Option<(usize, usize)>,
    trouble: Option<SharedString>,
    /// Something is not on the disk, as long as that is so.
    unsaved: Option<SharedString>,
    /// Hears the keeper of the present shelf.
    ear: Task<()>,
    /// Wakes the clock on the screens.
    _minute: Task<()>,
    _quit: Subscription,
}

impl EventEmitter<Event> for Model {}
impl EventEmitter<Stir> for Model {}

/// What was remembered in this data folder, for somebody who needs it before there is a model.
pub fn recall<T: DeserializeOwned>(data: &Path, key: &str) -> Option<T> {
    let mut remembered: BTreeMap<String, serde_json::Value> = disk::read_kept(&data.join(PROGRAM))?;
    serde_json::from_value(remembered.remove(key)?).ok()
}

/// `recall` from the file itself, and not from its copy: whether something has really come to the disk.
pub fn is_written<T: DeserializeOwned>(data: &Path, key: &str, is: impl FnOnce(T) -> bool) -> bool {
    let remembered: Option<BTreeMap<String, serde_json::Value>> = disk::read(&data.join(PROGRAM));
    let value = remembered.and_then(|mut remembered| serde_json::from_value(remembered.remove(key)?).ok());
    value.is_some_and(is)
}

/// The sentence about a file that did not become a book. Only those that are broken are called so.
fn refused(error: &Trouble, file: &str) -> SharedString {
    let why = match error.code {
        Code::Locked => "model.refused.locked",
        Code::NoText => "model.refused.empty",
        Code::TooLarge => "model.refused.large",
        _ => "model.refused",
    };
    fill_in(why, &[("file", file)])
}

/// The sentence about a shelf that cannot be read. What Windows or the parser found is for the log.
fn not_opened(error: &Trouble) -> SharedString {
    fill_in("model.trouble.open", &[("error", alone(error).trim_end_matches('.'))])
}

impl Model {
    /// Opens the own shelf of a data folder or the example, see `shelf_folder`. A folder that cannot be read gives an empty shelf and
    /// a sentence in `trouble`.
    pub fn new(data: PathBuf, example: bool, cx: &mut Context<Self>) -> Self {
        let old = start::old_library(&data);
        let folder = shelf_folder(&data, example);
        let waits = !example && orbit_core::legacy::waits(&old, &folder);
        let (loaded, trouble) = match if waits { Ok(Loaded::nothing()) } else { Loaded::open(&folder) } {
            Ok(loaded) => (loaded, None),
            Err(error) => {
                eprintln!("{}: {error}", folder.display());
                (Loaded::nothing(), Some(not_opened(&error)))
            }
        };
        let mut this = Self::begin(loaded, data, cx);
        this.example = example;
        this.trouble = trouble.or(this.trouble.take());
        if waits {
            this.move_in(old, folder, cx);
        }
        this
    }

    /// Takes over the library of the old program, in the background: until it is here an empty shelf that lies nowhere is seen.
    fn move_in(&mut self, old: PathBuf, folder: PathBuf, cx: &mut Context<Self>) {
        self.moving = Some((0, 0));
        let (bell, done) = (Bell::default(), Arc::new(Mutex::new((0, 0))));
        let (rings, told, target) = (bell.clone(), done.clone(), folder.clone());
        let taken = aside("moving in", move || {
            orbit_core::legacy::take_over(&old, &target, &mut |books, all| {
                *lock(&told) = (books, all);
                rings.ring();
            })
            .map(|carried| carried.from_backup)
        });
        // How far it is, as long as it goes on.
        cx.spawn(async move |this, cx| {
            loop {
                bell.rung().await;
                let step = *lock(&done);
                let goes_on = this.update(cx, |this, cx| {
                    let goes_on = this.moving.is_some();
                    if goes_on {
                        this.moving = Some(step);
                        cx.notify();
                    }
                    goes_on
                });
                if !goes_on.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let taken = taken.await.unwrap_or_else(|| Err(Code::Inner.into()));
            // A library that did not come leaves an empty one, and the next start tries again as long as nobody has used that.
            let loaded = cx.background_spawn(async move { Loaded::open(&folder) }).await;
            let _ = this.update(cx, |this, cx| {
                this.moving = None;
                match taken {
                    // What was done last there is missing, and nobody else will say so.
                    Ok(true) => this.trouble = Some(t("model.trouble.backup")),
                    Ok(false) => {}
                    Err(error) => {
                        eprintln!("the old library: {error}");
                        let why = if error.code == Code::Inner { t("model.moving.broken") } else { reason(&error).into() };
                        this.trouble = Some(fill_in("model.trouble.moving", &[("error", &why)]));
                    }
                }
                match loaded {
                    Ok(loaded) => {
                        this.put(loaded, cx);
                        // The empty shelf that was seen until now; its keeper has nothing left to write.
                        let gone = cx.background_executor().timer(Duration::from_secs(2));
                        cx.background_spawn(async move {
                            gone.await;
                            let _ = std::fs::remove_dir_all(store::nowhere());
                        })
                        .detach();
                    }
                    Err(error) => this.trouble = Some(not_opened(&error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Another shelf from now on: every index means another book.
    fn put(&mut self, loaded: Loaded, cx: &mut Context<Self>) {
        self.desk = Desk::new(loaded, clock::now());
        self.seen_anew(cx);
    }

    /// Reads what was remembered in this data folder. The state of a good start is kept beside it, for one that finds the file broken.
    fn remember_all(&mut self) {
        let file = self.data.join(PROGRAM);
        self.remembered = disk::read_kept(&file).unwrap_or_default();
        if disk::is_held(&file) {
            self.trouble.get_or_insert_with(|| t("model.trouble.held"));
        } else {
            self.keep_copy();
        }
    }

    /// Everything that is remembered now, beside its file.
    pub fn keep_copy(&self) {
        if !self.remembered.is_empty() {
            self.desk.save_file(disk::copy_of(&self.data.join(PROGRAM)), &self.remembered);
        }
    }

    /// A shelf that was read on another thread before.
    #[cfg(test)]
    pub fn with(loaded: Loaded, cx: &mut Context<Self>) -> Self {
        let data = loaded.folder().to_owned();
        Self::begin(loaded, data, cx)
    }

    fn begin(loaded: Loaded, data: PathBuf, cx: &mut Context<Self>) -> Self {
        let quit = cx.on_app_quit(|this, _| {
            // At once and not in the future that is returned: that one gets only 200 ms.
            this.flush_all();
            crate::ui::large::forgive();
            async {}
        });
        let minute = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            loop {
                let rest = 60 - clock::now().seconds % 60;
                crate::ui::rest(Duration::from_secs(u64::from(rest)), cx).await;
                if this.update(cx, |this, cx| this.changed(true, cx)).is_err() {
                    break;
                }
            }
        });
        let desk = Desk::new(loaded, clock::now());
        let mut this = Self {
            desk,
            parked: None,
            data,
            example: false,
            remembered: BTreeMap::new(),
            adding: 0,
            gate: Gate::new(READERS),
            making: false,
            moving: None,
            trouble: None,
            unsaved: None,
            ear: Task::ready(()),
            _minute: minute,
            _quit: quit,
        };
        this.remember_all();
        this.listen(cx);
        this.start_work(cx);
        this.look_after(cx);
        this
    }

    /// Hears what the keeper of the present shelf has to say.
    fn listen(&mut self, cx: &mut Context<Self>) {
        let bell = self.desk.keeper().bell();
        self.ear = cx.spawn(async move |this, cx| {
            loop {
                bell.rung().await;
                let heard = this.update(cx, |this, cx| {
                    if this.desk.keeper().refused() {
                        // Somebody has read on elsewhere, and a page that was turned here came upon it.
                        this.freshen(cx).detach();
                    }
                    if let Some(trouble) = this.desk.keeper().trouble() {
                        this.unsaved = trouble.map(|error| fill_in("model.trouble.save", &[("error", &reason(&error))]));
                        cx.notify();
                    }
                });
                if heard.is_err() {
                    return;
                }
            }
        });
    }

    /// The shelf could not be read, and the empty one that is seen instead lies nowhere: what came there would be lost.
    pub fn is_broken(&self) -> bool {
        self.moving.is_none() && self.desk.folder() == store::nowhere()
    }

    /// The shelf on the disk, for work behind the window.
    pub fn library(&self) -> Library {
        Library { flusher: self.desk.keeper().flusher(), folder: self.desk.folder().to_owned() }
    }

    /// Reads again what lies on the disk, after others have written there. Every book keeps its index, and nothing that was done in this
    /// window is lost. None when another shelf is seen by now.
    pub fn freshen(&mut self, cx: &mut Context<Self>) -> Task<Option<News>> {
        /// Somebody just does something: it is read again a little later.
        const PAUSE: Duration = Duration::from_millis(250);
        let library = self.library();
        cx.spawn(async move |this, cx| {
            loop {
                let from = library.clone();
                let read = move || from.flusher.read(|shelf, written| Fresh::of(&from.folder, shelf, written));
                let fresh = cx.background_spawn(async move { read() }).await;
                let news = this.update(cx, |this, cx| {
                    if !library.is(&this.library()) {
                        return Some(None);
                    }
                    let news = this.desk.refresh(fresh)?;
                    for &(book, place) in &news.goes {
                        cx.emit(Stir::Moved(book, place));
                    }
                    if let Some(book) = news.newer {
                        cx.emit(Stir::Newer(book));
                    }
                    if news.changed {
                        // Bookmarks from elsewhere have no words yet.
                        this.start_work(cx);
                        cx.notify();
                    }
                    Some(Some(news))
                });
                match news {
                    Ok(None) => cx.background_executor().timer(PAUSE).await,
                    Ok(Some(news)) => return news,
                    Err(_) => return None,
                }
            }
        })
    }

    /// Where the example lies, or will lie when it is made.
    pub fn example_folder(&self) -> PathBuf {
        shelf_folder(&self.data, true)
    }

    /// Makes the invented shelf: that takes some seconds. True when it is there; `Event::Refused` says why it is not.
    pub fn make_example(&mut self, cx: &mut Context<Self>) -> Task<bool> {
        let folder = self.example_folder();
        self.making = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let made = cx.background_spawn(async move { fill::make(&folder) }).await;
            let told = this.update(cx, |this, cx| {
                this.making = false;
                cx.notify();
                if let Err(error) = &made {
                    eprintln!("example: {error}");
                    cx.emit(Event::Refused(fill_in("model.refused.example", &[("error", &reason(error))])));
                }
            });
            told.is_ok() && made.is_ok()
        })
    }

    pub fn makes_example(&self) -> bool {
        self.making
    }

    /// The data folder of this shelf, for small files a screen keeps about its books.
    pub fn folder(&self) -> &Path {
        self.desk.folder()
    }

    /// Where `program.json` lies, for all shelves alike.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// Whether the example shelf is shown.
    pub fn example(&self) -> bool {
        self.example
    }

    /// Somebody looks at the example for a while: he wants to come back to his own books, and hears how.
    pub fn is_visited(&self) -> bool {
        self.example && !start::wants_example()
    }

    /// What is looked for once behind the window: where the files of the books are, and books that an older version has read worse than this
    /// one can.
    fn look_after(&mut self, cx: &mut Context<Self>) {
        let (library, places) = (self.library(), self.desk.file_places());
        cx.spawn(async move |this, cx| {
            let find = places.into_iter().map(|(book, places)| (book, places.into_iter().find(|place| place.is_file())));
            let shelf = library.shelf().clone();
            let (found, outdated) =
                cx.background_spawn(async move { (find.collect::<Vec<_>>(), keeper::with(&shelf, |shelf| shelf.outdated())) }).await;
            let same = this.update(cx, |this, _| {
                let same = library.is(&this.library());
                if same {
                    this.desk.files(found);
                }
                same
            });
            if !same.unwrap_or(false) {
                return;
            }
            for id in outdated {
                let renewed = this.update(cx, |this, cx| this.renew(id, cx));
                let Ok(renewed) = renewed else { return };
                if let Err(error) = renewed.await {
                    eprintln!("not read anew: {error}");
                }
            }
        })
        .detach();
    }

    fn start_work(&mut self, cx: &mut Context<Self>) {
        let work = self.desk.work();
        if work.is_empty() {
            return;
        }
        // Each lot of work goes on by itself: a bookmark set meanwhile must not stop the counting.
        cx.spawn(async move |this, cx| {
            let mut work = work.into_iter();
            loop {
                // On a shelf with hundreds of books nobody has to hear of every single one.
                let (done, rest) = cx.background_spawn(async move { desk::some_of(work, LOT) }).await;
                if done.is_empty() {
                    break;
                }
                work = rest;
                let told = this.update(cx, |this, cx| {
                    this.desk.done(done);
                    cx.notify();
                });
                if told.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn changed(&mut self, changed: bool, cx: &mut Context<Self>) {
        if changed {
            cx.notify();
        }
    }

    /// The same for something that the other devices shall hear of.
    fn stirred(&mut self, changed: bool, cx: &mut Context<Self>) {
        if changed {
            cx.emit(Stir::Changed);
        }
        self.changed(changed, cx);
    }

    // -------------------------------------------------------------- to see

    pub fn shelf(&self) -> Rc<Shelf> {
        self.desk.shelf()
    }

    /// The shelf grouped, filtered and sorted.
    pub fn arrange(&self, view: &View) -> Vec<Section> {
        self.desk.arrange(view)
    }

    /// Numbers beside the filters. The words of the search do not count here.
    pub fn counts(&self, view: &View) -> Counts {
        self.desk.counts(view)
    }

    pub fn today(&self) -> Today {
        self.desk.today(clock::now())
    }

    /// Reading of the period around a day (`date` is ignored for `Span::All`), of one book or of all. Kept until something is read.
    pub fn report(&self, span: Span, date: u32, book: Option<usize>) -> Rc<Report> {
        self.desk.report(span, date, book, clock::now())
    }

    pub fn streak(&self) -> Rc<Streak> {
        self.desk.streak(clock::now())
    }

    /// Every book with its seconds on one kind of device, also those of hours that have no days.
    pub fn read_on(&self, device: Device) -> Vec<(usize, f32)> {
        self.desk.read_on(device)
    }

    /// All reading hour by hour, the oldest first.
    pub fn pieces(&self) -> Rc<[Piece]> {
        self.desk.pieces(clock::now())
    }

    pub fn book_days(&self, book: usize) -> Rc<BookDays> {
        self.desk.book_days(book, clock::now())
    }

    /// The day on which a finished book was read to its end; None as well when nobody knows it. The rule stands in `ends`.
    pub fn ended(&self, book: usize) -> Option<u32> {
        self.desk.ended(book, clock::now())
    }

    /// The days that belong to the reading of a book: those of a finished one end with it, whatever was read in it since.
    pub fn days_of<'a>(&self, book: usize, days: &'a BookDays) -> &'a [Day] {
        match self.shelf().books.get(book) {
            Some(found) if found.state == State::Finished => ends::days_until(&days.days, self.ended(book)),
            _ => ends::read_days(&days.days),
        }
    }

    /// Minutes a day of this reader over the last two weeks, whatever he reads; 0 as long as nobody can know.
    pub fn pace(&self) -> u32 {
        self.desk.pace(clock::now())
    }

    /// Files that are being added now: a big one takes some seconds.
    pub fn adding(&self) -> usize {
        self.adding
    }

    /// A sentence about something that could not be opened or saved. It stays until `forget_trouble`, or until it is saved after all.
    pub fn trouble(&self) -> Option<SharedString> {
        self.unsaved.clone().or_else(|| self.trouble.clone())
    }

    pub fn forget_trouble(&mut self, cx: &mut Context<Self>) {
        (self.unsaved, self.trouble) = (None, None);
        cx.notify();
    }

    // ---------------------------------------------------------- to change

    pub fn favorite(&mut self, book: usize, on: bool, cx: &mut Context<Self>) {
        let changed = self.desk.favorite(book, on);
        self.stirred(changed, cx);
    }

    /// 0 takes the stars away.
    pub fn stars(&mut self, book: usize, stars: u8, cx: &mut Context<Self>) {
        let changed = self.desk.stars(book, stars);
        self.stirred(changed, cx);
    }

    /// Something a screen wants to find again at the next start and that is no setting (those are in `prefs`): how the shelf is
    /// arranged, that a hint was read. The same for both shelves. Keys begin with the name of their owner: "library.view".
    pub fn remember(&mut self, key: &str, value: &impl Serialize) {
        match serde_json::to_value(value) {
            Ok(value) if self.remembered.get(key) == Some(&value) => {}
            Ok(value) => {
                self.remembered.insert(key.to_owned(), value);
                self.desk.save_file(self.data.join(PROGRAM), &self.remembered);
            }
            Err(error) => eprintln!("{key}: {error}"),
        }
    }

    /// What was remembered under this key; None as well when it does not fit any more.
    pub fn recall<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        serde_json::from_value(self.remembered.get(key)?.clone()).ok()
    }

    /// Minutes the reader wants to read every day.
    pub fn goal(&mut self, minutes: u32, cx: &mut Context<Self>) {
        self.desk.goal(minutes);
        self.changed(true, cx);
    }

    /// Copies a book file into the data folder and puts it on the shelf, in the background. `Event::Added` or `Event::Refused`
    /// says how it went. The answer is the index of the book, None when it did not come.
    pub fn bring(&mut self, path: &Path, cx: &mut Context<Self>) -> Task<Option<usize>> {
        if self.moving.is_some() {
            return self.bring_later(path.to_owned(), cx);
        }
        if self.is_broken() {
            cx.emit(Event::Refused(t("model.refused.broken")));
            return Task::ready(None);
        }
        if path.is_dir() {
            // Somebody has dropped all his books at once: there is a place for that.
            cx.emit(Event::Refused(t("model.refused.folder")));
            return Task::ready(None);
        }
        let (library, path) = (self.library(), path.to_owned());
        self.adding += 1;
        cx.notify();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let pass = self.gate.line_up();
        cx.spawn(async move |this, cx| {
            pass.comes_in().await;
            let from = library.clone();
            let import = aside("adding a book", move || {
                // It may just have been taken off the shelf: that has to be on the disk before it comes back.
                from.flush();
                desk::import(from.shelf(), from.folder(), &path)
            });
            let import = import.await.unwrap_or_else(|| Err(BROKEN.into()));
            drop(pass);
            this.update(cx, |this, cx| {
                this.adding -= 1;
                cx.notify();
                match import {
                    // Another shelf is seen meanwhile: the book waits on its own.
                    _ if !library.is(&this.library()) => None,
                    Ok(import) => {
                        let known = this.desk.has(&import);
                        let book = this.desk.add(import, None);
                        cx.emit(if known { Event::Known(book) } else { Event::Added(book) });
                        cx.emit(Stir::Files);
                        Some(book)
                    }
                    Err(error) => {
                        eprintln!("not added: {error}");
                        cx.emit(Event::Refused(refused(&error, &name)));
                        None
                    }
                }
            })
            .ok()
            .flatten()
        })
    }

    /// While the library of the old program comes over, the shelf that is seen lies nowhere: a file waits for the end of that.
    fn bring_later(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<Option<usize>> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                match this.update(cx, |this, cx| this.moving.is_none().then(|| this.bring(&path, cx))) {
                    Ok(Some(coming)) => return coming.await,
                    Ok(None) => {}
                    Err(_) => return None,
                }
            }
        })
    }

    // ------------------------------------------------------ names and files

    /// The names of a book, to be changed.
    pub fn words(&self, book: usize) -> Words {
        self.desk.words(book)
    }

    /// The same as the file says them.
    pub fn words_in_file(&self, book: usize) -> Words {
        self.desk.words_in_file(book)
    }

    /// Other names. The sentence says what is wrong with them; then nothing has changed.
    pub fn set_words(&mut self, book: usize, words: Words, cx: &mut Context<Self>) -> Result<(), SharedString> {
        let changed = self.desk.set_words(book, &words)?;
        self.stirred(changed, cx);
        Ok(())
    }

    /// Series, tags, categories and authors that there are, for suggestions.
    pub fn known_words(&self) -> Known {
        self.desk.known_words()
    }

    /// The file of a book that is here.
    pub fn file(&self, book: usize) -> Option<FileFacts> {
        self.desk.file(book)
    }

    /// By this Dropbox knows its contents.
    pub fn hash(&self, book: usize) -> Option<String> {
        self.desk.hash(book)
    }

    pub fn digest(&self, book: usize) -> Option<&str> {
        self.desk.digest(book)
    }

    /// Reads the file once more, for a book that came out wrong: its place and its bookmarks follow their words. A second in the background.
    pub fn read_anew(&mut self, book: usize, cx: &mut Context<Self>) {
        let Some(id) = self.shelf().books.get(book).filter(|book| book.here()).map(|book| book.id.clone()) else { return };
        let renewed = self.renew(id, cx);
        cx.spawn(async move |this, cx| {
            if let Err(error) = renewed.await {
                let why = if error.code == Code::Inner { t("model.trouble.anew") } else { told(&error) };
                let _ = this.update(cx, |_, cx| cx.emit(Event::Refused(why)));
            }
        })
        .detach();
    }

    fn renew(&mut self, id: String, cx: &mut Context<Self>) -> Task<Result<(), Trouble>> {
        self.install_edition(id, None, cx)
    }

    pub fn install_edition(
        &mut self, id: String,
        replacement: Option<(orbit_core::edition::Replacement, Option<Arc<orbit_core::dropbox::Dropbox>>)>,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), Trouble>> {
        let library = self.library();
        cx.spawn(async move |this, cx| {
            let from = library.clone();
            let previous = id.clone();
            let import = aside("reading a book anew", move || {
                // The place that was read last is on the disk before the text changes under it.
                from.flush();
                let installed = if let Some((replacement, client)) = replacement {
                    replacement.confirm(from.shelf(), client.as_deref())?.id
                } else {
                    keeper::with(from.shelf(), |shelf| shelf.read_anew(&id))?;
                    id
                };
                desk::arrived(from.shelf(), from.folder(), &installed)
            });
            let import = import.await.unwrap_or_else(|| Err(BROKEN.into()))?;
            let _ = this.update(cx, |this, cx| {
                if library.is(&this.library())
                    && let Some(book) = this.desk.renew_from(&previous, import)
                {
                    this.start_work(cx);
                    cx.emit(Stir::Renewed(book));
                    this.stirred(true, cx);
                }
            });
            Ok(())
        })
    }

    /// Off the shelf; its file, places and hours stay.
    pub fn take_off(&mut self, book: usize, cx: &mut Context<Self>) {
        let changed = self.desk.take_off(book);
        self.went(book, changed, cx);
    }

    /// Back onto the shelf after `take_off`, at the same index: its files, its place, its bookmarks and what was written about it never went
    /// away. `current`: it was the book that is read. True when it is there again.
    pub fn put_back(&mut self, book: usize, id: String, current: bool, cx: &mut Context<Self>) -> Task<bool> {
        let library = self.library();
        cx.spawn(async move |this, cx| {
            let from = library.clone();
            let import = aside("putting a book back", move || {
                // That it went is on the disk before it comes back.
                from.flush();
                keeper::with(from.shelf(), |shelf| shelf.unhide(&id).map(drop))?;
                desk::arrived(from.shelf(), from.folder(), &id)
            });
            let import = import.await.unwrap_or_else(|| Err(BROKEN.into()));
            let there = this.update(cx, |this, cx| match import {
                _ if !library.is(&this.library()) => false,
                Ok(import) => {
                    let book = this.desk.add(import, Some(book));
                    if current {
                        this.open(book, cx);
                    }
                    cx.emit(Stir::Files);
                    this.changed(true, cx);
                    true
                }
                Err(error) => {
                    eprintln!("not put back: {error}");
                    cx.emit(Event::Refused(fill_in("model.trouble.back", &[("error", &reason(&error))])));
                    false
                }
            });
            there.unwrap_or(false)
        })
    }

    fn went(&mut self, book: usize, changed: bool, cx: &mut Context<Self>) {
        if changed {
            cx.emit(Stir::Gone(book));
            cx.emit(Stir::Files);
        }
        self.changed(changed, cx);
    }

    /// Away with the book and, when somebody wants it, with its file, which goes into the recycle bin. Its place, its bookmarks and its
    /// hours stay: when the same file is added again they are back. `Event::Refused` says why nothing was deleted.
    pub fn delete(&mut self, book: usize, with_file: bool, cx: &mut Context<Self>) {
        let Some(id) = self.shelf().books.get(book).filter(|book| book.here()).map(|book| book.id.clone()) else {
            return self.take_off(book, cx);
        };
        self.desk.keep_page(book);
        let library = self.library();
        cx.spawn(async move |this, cx| {
            let from = library.clone();
            let deleted = aside("deleting a book", move || {
                from.flush();
                let doomed = keeper::with(from.shelf(), |shelf| {
                    let facts = shelf.file(&id)?;
                    if let (true, None, Some(copy)) = (with_file, facts.original, facts.kept) {
                        // The only file there is lies in the library, under a name that says nothing to anybody.
                        let name = facts.name.unwrap_or_else(|| format!("book.{}", facts.format.to_lowercase()));
                        let named = copy.with_file_name(name.replace(|c: char| c.is_control() || "<>:\"/\\|?*".contains(c), "_"));
                        std::fs::copy(&copy, &named).map_err(|error| Trouble::new(Code::Save).because(error))?;
                        return Ok(Some(named));
                    }
                    if with_file { shelf.deletable(&id) } else { Ok(None) }
                })?;
                // Without holding the shelf: Windows may ask somebody about a disk that has no recycle bin, and pages that are turned meanwhile
                // have to be written.
                if let Some(file) = doomed {
                    bin::throw_away(&file)?;
                }
                keeper::with(from.shelf(), |shelf| shelf.remove(&id))
            });
            let deleted = deleted.await.unwrap_or_else(|| Err(BROKEN.into()));
            let _ = this.update(cx, |this, cx| match deleted {
                _ if !library.is(&this.library()) => {}
                Ok(()) => {
                    let changed = this.desk.gone(book);
                    this.desk.forget_cover(book);
                    this.went(book, changed, cx);
                }
                Err(error) => {
                    eprintln!("not deleted: {error}");
                    cx.emit(Event::Refused(fill_in("model.trouble.delete", &[("error", &format!("{}.", reason(&error)))])));
                }
            });
        })
        .detach();
    }

    /// Writes everything that was read, on all devices, into one file: places, bookmarks, hours, names that were changed. It is the file of
    /// the exchange, `orbit-progress-v1.json`.
    pub fn save_progress(&mut self, file: PathBuf, cx: &mut Context<Self>) -> Task<Result<(), Trouble>> {
        let library = self.library();
        cx.background_spawn(async move {
            let snapshot = library.flusher.read(|shelf, _| shelf.snapshot_to_keep());
            disk::write_json(&file, &snapshot)
        })
    }

    /// Takes over what is newer in such a file, like a round of the exchange. Tells for how many books that was so, also when it was only
    /// hours, bookmarks or names, and for books that are not on this shelf (yet): on another computer that is all of it.
    pub fn load_progress(&mut self, file: PathBuf, cx: &mut Context<Self>) -> Task<Result<usize, Trouble>> {
        let library = self.library();
        cx.spawn(async move |this, cx| {
            let from = library.clone();
            let read = move || {
                let snapshot = progress::read_snapshot(&file)?;
                from.flush();
                keeper::with(from.shelf(), |shelf| shelf.merge_kept(snapshot))
            };
            let news = cx.background_spawn(async move { read() }).await?;
            if let Ok(fresh) = this.update(cx, |this, cx| this.freshen(cx)) {
                fresh.await;
            }
            let _ = this.update(cx, |_, cx| cx.emit(Stir::Changed));
            Ok(news)
        })
    }

    // ------------------------------------------------------ books elsewhere

    /// What is known about the file of a book that is not here.
    pub fn away(&self, book: usize) -> Option<CloudBook> {
        self.desk.away(book).cloned()
    }

    /// What lies in the books folder and in the clouds, see `Desk::lie`.
    pub fn lie(&mut self, found: Vec<CloudBook>, asked: Away, cx: &mut Context<Self>) {
        let changed = self.desk.lie(found, asked);
        if changed {
            cx.emit(Stir::Covers);
        }
        self.changed(changed, cx);
    }

    /// A book that was fetched is on the shelf on the disk; it stands at the same index here.
    pub fn arrive(&mut self, import: Import, at: usize, cx: &mut Context<Self>) -> usize {
        let book = self.desk.add(import, Some(at));
        cx.emit(Stir::Covers);
        self.changed(true, cx);
        book
    }

    // ------------------------------------------------------ places of all devices

    /// Whether the reader is before somebody's eyes. A newer place of a book that nobody sees is taken without a question.
    pub fn present(&mut self, shown: bool) {
        self.desk.present(shown);
    }

    /// Whether there are other devices that can be asked: then a page that is turned gives way to them until they were asked after it, see
    /// `places`.
    pub fn others(&mut self, there: bool) {
        self.desk.others(there);
    }

    /// The reader has gone away from this page of a book, to look something up; None when he is back or has settled where he is. `left` tells
    /// it when the book is opened the next time.
    pub fn jumped(&mut self, book: usize, from: Option<Place>) {
        self.desk.jumped(book, from);
    }

    /// A newer place of this book on another device, as long as nobody has said yes or no.
    pub fn elsewhere(&self, book: usize) -> Option<Elsewhere> {
        self.desk.elsewhere(book)
    }

    /// Yes: the book is at that place from now on, and `left` tells the one before; whoever shows its pages goes there with
    /// `Reader::go`. No: it stays where it is, and the other devices hear of that.
    pub fn answer(&mut self, book: usize, go: bool, cx: &mut Context<Self>) {
        let changed = self.desk.answer(book, go);
        self.stirred(changed, cx);
    }

    /// Whether a question is open about a place that was read earlier than the page here.
    pub fn is_ahead(&self, book: usize) -> bool {
        self.desk.is_ahead(book)
    }

    /// The page this computer was on before a place from another device was taken, or before somebody went to look something up. It is
    /// forgotten some pages later.
    pub fn left(&self, book: usize) -> Option<Place> {
        self.desk.left(book)
    }

    /// Whether somebody has left that page himself, to look something up: then it stays the one to come back to, also after another jump.
    pub fn has_jumped(&self, book: usize) -> bool {
        self.desk.has_jumped(book)
    }

    /// The library of the old program is being taken over: books that have come over, and all of them (0 until they are counted).
    pub fn moving_in(&self) -> Option<(usize, usize)> {
        self.moving
    }

    /// For plays, see `play`: as if the tablet had read the open book up to this share of it.
    pub fn pretend_elsewhere(&mut self, share: f32, cx: &mut Context<Self>) {
        let current = self.shelf().current;
        self.desk.pretend_elsewhere(current, share);
        self.changed(true, cx);
    }

    pub fn pretend_moving(&mut self, moving: Option<(usize, usize)>, cx: &mut Context<Self>) {
        self.moving = moving;
        self.changed(true, cx);
    }

    // ------------------------------------------------------ for the reader

    /// The text of a book, to be read in the background; None for one that is not here.
    pub fn texts(&self, book: usize) -> Option<Texts> {
        self.desk.texts(book)
    }

    /// The book is on the desk now: it becomes the current one. Its place stays.
    pub fn open(&mut self, book: usize, cx: &mut Context<Self>) {
        let changed = self.desk.opened(book);
        if changed {
            cx.emit(Stir::Opened(book));
        }
        self.changed(changed, cx);
    }

    /// The book that was read last on another device is the present one here too: `Stir::Newer` told of it, and nobody is busy with another.
    pub fn goes_on_with(&mut self, book: usize, cx: &mut Context<Self>) {
        let changed = self.desk.goes_on_with(book);
        self.changed(changed, cx);
    }

    /// The reader is at this place now. It is on the disk half a second later, together with what follows.
    pub fn go(&mut self, book: usize, place: Place, cx: &mut Context<Self>) {
        let changed = self.desk.go(book, place);
        self.stirred(changed, cx);
    }

    /// Sets a bookmark, with the first words of the text there, or takes it away.
    pub fn mark(&mut self, book: usize, place: Place, on: bool, words: SharedString, cx: &mut Context<Self>) {
        let changed = self.desk.mark(book, place, on, words);
        self.stirred(changed, cx);
    }

    /// Reading that ends now. It is in `today` and in every report at once.
    pub fn count(&mut self, book: usize, seconds: f64, words: usize, cx: &mut Context<Self>) {
        let changed = self.desk.count(book, seconds, words, clock::now());
        if changed {
            cx.emit(Stir::Read);
        }
        self.changed(changed, cx);
    }
}
