//! Brings changes to the disk on a thread of its own. `orbit_core::shelf::Shelf` writes its whole file and waits for the disk at
//! every change; the window must not wait with it. Changes that follow each other quickly are written together.
//!
//! Others write into the same shelf: a round of the exchange, a book that is being added. So every change says what this window knew when
//! it was made, and a place that is news to the window is never written over (`refused`). Every change has a number, and whoever reads the
//! shelf learns up to which one it holds (`read`).
use super::bell::{Bell, lock};
use crate::{book::Place, disk};
use orbit_core::{
    catalog::Edits,
    history::Hour,
    shelf::Shelf,
    trouble::{Code, Trouble},
};
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        mpsc,
    },
    time::{Duration, Instant},
};

/// A place, a bookmark and everything else that was done is written when nothing more came for this long,
const QUIET: Duration = Duration::from_millis(400);
/// and at the latest after this time.
const LATEST: Duration = Duration::from_secs(5);
/// Time that is only counted waits for the next page, or so long: not every second is worth a file.
const COUNTED: Duration = Duration::from_secs(15);
/// What could not be written is tried again after this time.
const AGAIN: Duration = Duration::from_secs(10);
/// At the end of the program: how long it waits for the disk. Only a big book that is just being added takes so long.
const GOODBYE: Duration = Duration::from_secs(10);

/// Names of a book that somebody has changed, and only these: what another device has changed meanwhile stays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names {
    pub title: Option<String>,
    pub author: Option<String>,
    pub series: Option<String>,
    pub number: Option<Option<f32>>,
    pub tags: Option<Vec<String>>,
    pub category: Option<String>,
}

impl Names {
    pub fn put(&self, edits: &mut Edits) {
        fn put<T: Clone>(new: &Option<T>, old: &mut Option<T>) {
            if new.is_some() {
                old.clone_from(new);
            }
        }
        put(&self.title, &mut edits.title);
        put(&self.author, &mut edits.author);
        put(&self.series, &mut edits.series);
        put(&self.tags, &mut edits.tags);
        if let Some(number) = self.number {
            edits.series_index = number;
        }
        if let Some(category) = &self.category {
            edits.category.clone_from(category);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The book is the current one.
    Opened(String),
    /// The reader has gone on. `from` is the place that the window knows to be on the disk: when another one is there, somebody has read
    /// elsewhere meanwhile, and nothing is written. `sure`: there are no other devices that could be asked, see `Shelf::move_position`.
    Place {
        id: String,
        from: Place,
        to: Place,
        sure: bool,
    },
    /// There is nobody to ask any more: pages that waited for an answer count as they were read.
    Count,
    /// A bookmark is set or taken away.
    Mark {
        id: String,
        place: Place,
        on: bool,
    },
    Read {
        id: String,
        hour: Hour,
        seconds: f64,
        words: usize,
    },
    Favorite {
        id: String,
        on: bool,
    },
    Stars {
        id: String,
        stars: u8,
    },
    Names {
        id: String,
        names: Box<Names>,
    },
    /// Off the shelf. Its files, its place and its hours stay.
    Hide(String),
    /// The same once more, because it could not be written. The shelf has it in its memory: a book that somebody has brought back meanwhile stays.
    StillHidden(String),
    /// One of the small files beside the shelf, or above it.
    File {
        path: PathBuf,
        bytes: Vec<u8>,
    },
}

impl Change {
    /// Reading goes on by itself, everything else somebody did.
    fn counted(&self) -> bool {
        match self {
            Change::Read { .. } => true,
            Change::File { path, .. } => path.ends_with("today.json"),
            _ => false,
        }
    }

    fn book(&self) -> Option<&str> {
        match self {
            Change::Opened(id) | Change::Hide(id) | Change::StillHidden(id) => Some(id),
            Change::Place { id, .. } | Change::Mark { id, .. } | Change::Read { id, .. } => Some(id),
            Change::Favorite { id, .. } | Change::Stars { id, .. } | Change::Names { id, .. } => Some(id),
            Change::Count | Change::File { .. } => None,
        }
    }

    /// Whether it has to be tried again when it could not be written. `Shelf::keep` writes the places, marks and hours that the shelf has in
    /// its memory; a small file is known only here, and what is said about a book lies in a file of its own.
    fn is_forgotten(&self) -> bool {
        use Change::*;
        matches!(self, File { .. } | Names { .. } | Favorite { .. } | Stars { .. } | Hide(_) | StillHidden(_))
    }

    /// What is tried again of a change that could not be written.
    fn again(self) -> Self {
        if let Change::Hide(id) = self { Change::StillHidden(id) } else { self }
    }
}

/// Changes that are not on the disk yet, and when they have to be.
#[derive(Default)]
struct Pending {
    changes: Vec<Change>,
    /// The number of the last one.
    last: u64,
    /// When the first of them came, and the first and the last that somebody did.
    since: Option<Instant>,
    done: Option<(Instant, Instant)>,
    /// Something could not be written then.
    failed: Option<Instant>,
}

impl Pending {
    fn add(&mut self, number: u64, change: Change, now: Instant) {
        self.last = number;
        self.since.get_or_insert(now);
        if !change.counted() {
            self.done = Some((self.done.map_or(now, |done| done.0), now));
        }
        queue(&mut self.changes, change);
    }

    /// How long the disk can still wait.
    fn wait(&self, now: Instant) -> Duration {
        let left = |from: Instant, time: Duration| (from + time).saturating_duration_since(now);
        let changes = match (self.done, self.since) {
            (Some((first, last)), _) => left(last, QUIET).min(left(first, LATEST)),
            (None, Some(since)) => left(since, COUNTED),
            (None, None) => Duration::from_secs(3600),
        };
        self.failed.map_or(changes, |failed| changes.min(left(failed, AGAIN)))
    }
}

/// Puts a change behind the others; a later place of a book goes on from the one before, reading of an hour is added up.
fn queue(pending: &mut Vec<Change>, change: Change) {
    match &change {
        Change::Place { id, to, sure, .. } => {
            let last = pending.iter_mut().rev().find_map(|old| match old {
                Change::Place { id: other, to, sure, .. } if other == id => Some((to, sure)),
                _ => None,
            });
            // A page that was surely read keeps its time when one follows that is not sure.
            if let Some((known, known_sure)) = last.filter(|(_, known_sure)| *sure || !**known_sure) {
                (*known, *known_sure) = (*to, *sure);
                return;
            }
        }
        Change::Count => {
            for old in pending.iter_mut() {
                if let Change::Place { sure, .. } = old {
                    *sure = true;
                }
            }
        }
        Change::File { path, .. } => pending.retain(|old| !matches!(old, Change::File { path: other, .. } if other == path)),
        Change::Read { id, hour, seconds, words } => {
            for old in pending.iter_mut() {
                if let Change::Read { id: other, hour: at, seconds: sum, words: all } = old
                    && (&*other, &*at) == (id, hour)
                {
                    *sum += seconds;
                    *all += words;
                    return;
                }
            }
        }
        _ => {}
    }
    pending.push(change);
}

/// False when the disk has another place of the book than the window knows of: then nothing was written.
fn write(shelf: &mut Shelf, change: &Change) -> Result<bool, Trouble> {
    let pair = |place: Place| (place.chapter, place.offset);
    if change.book().is_some_and(|id| shelf.book(id).is_err()) {
        // It was deleted meanwhile.
        return Ok(true);
    }
    match change {
        Change::Opened(id) => shelf.opened(id).map(drop)?,
        Change::Place { id, from, to, sure } => return Ok(shelf.move_position(id, pair(*from), pair(*to), *sure)?.is_some()),
        Change::Count => shelf.count_all_pages()?,
        Change::Mark { id, place, on } => {
            let set = shelf.progress(id).is_some_and(|known| known.bookmarks.contains(&pair(*place)));
            if set != *on {
                shelf.toggle_bookmark(id, place.chapter, place.offset)?;
            }
        }
        Change::Read { id, hour, seconds, words } => shelf.add_reading(id, *seconds, *words, *hour)?,
        Change::Favorite { id, on } => edit(shelf, id, |edits| edits.favorite = *on)?,
        Change::Stars { id, stars } => edit(shelf, id, |edits| edits.rating = *stars)?,
        Change::Names { id, names } => edit(shelf, id, |edits| names.put(edits))?,
        Change::StillHidden(id) if !shelf.book(id)?.hidden => {}
        Change::Hide(id) | Change::StillHidden(id) => shelf.hide(id)?,
        // Said at the start already, and no matter for another try.
        Change::File { path, .. } if disk::is_held(path) => eprintln!("{}: left as it is", path.display()),
        #[cfg(test)]
        Change::File { path, .. } if path.ends_with("breaks") => panic!("something that nobody has thought of"),
        Change::File { path, bytes } => disk::write(path, bytes)?,
    }
    Ok(true)
}

fn edit(shelf: &mut Shelf, id: &str, change: impl FnOnce(&mut Edits)) -> Result<(), Trouble> {
    let mut edits = shelf.book(id)?.edits.clone();
    change(&mut edits);
    shelf.set_edits(id, edits).map(drop)
}

enum Message {
    Change(u64, Change),
    /// Write now and answer.
    Flush(mpsc::Sender<()>),
}

/// What the thread and the window know together.
#[derive(Default)]
struct Told {
    /// The number of the last change that is in the shelf. Changed only while the shelf is locked.
    written: AtomicU64,
    /// A place was not written, because another one is on the disk.
    refused: AtomicBool,
    /// Why something is not on the disk, and whether that is news.
    trouble: Mutex<(Option<Trouble>, bool)>,
    bell: Bell,
}

impl Told {
    fn say(&self, trouble: Option<Trouble>) {
        let mut known = lock(&self.trouble);
        if known.0 != trouble {
            *known = (trouble, true);
            drop(known);
            self.bell.ring();
        }
    }
}

pub struct Keeper {
    sender: mpsc::Sender<Message>,
    shelf: Arc<Mutex<Shelf>>,
    sent: Cell<u64>,
    told: Arc<Told>,
}

fn run(messages: &mpsc::Receiver<Message>, shelf: &Mutex<Shelf>, told: &Told) {
    let mut pending = Pending::default();
    loop {
        let mut answer = None;
        let over = match messages.recv_timeout(pending.wait(Instant::now())) {
            Ok(Message::Change(number, change)) => {
                pending.add(number, change, Instant::now());
                if !pending.wait(Instant::now()).is_zero() {
                    continue;
                }
                false
            }
            Ok(Message::Flush(done)) => {
                answer = Some(done);
                false
            }
            Err(mpsc::RecvTimeoutError::Timeout) => false,
            Err(mpsc::RecvTimeoutError::Disconnected) => true,
        };
        let Pending { changes, last, failed, .. } = std::mem::take(&mut pending);
        pending.last = last;
        if !changes.is_empty() || failed.is_some() {
            let mut shelf = lock(shelf);
            let (mut trouble, mut refused) = (None, false);
            for change in changes {
                // Without this thread nothing would be written any more, and nobody would know: what breaks costs only itself.
                match catch_unwind(AssertUnwindSafe(|| write(&mut shelf, &change))) {
                    Err(_) => eprintln!("not saved, it breaks the keeper"),
                    Ok(Ok(written)) => refused |= !written,
                    Ok(Err(error)) => {
                        eprintln!("not saved: {error}");
                        trouble = Some(error);
                        // All of them may be done twice, and what comes later stands behind them.
                        if change.is_forgotten() {
                            pending.changes.push(change.again());
                        }
                    }
                }
            }
            if trouble.is_none() && failed.is_some() {
                trouble = shelf.keep().err();
            }
            pending.failed = trouble.is_some().then(Instant::now);
            told.written.store(last, SeqCst);
            drop(shelf);
            told.say(trouble);
            if refused {
                told.refused.store(true, SeqCst);
                told.bell.ring();
            }
        }
        if let Some(done) = answer {
            let _ = done.send(());
        }
        if over {
            return;
        }
    }
}

impl Keeper {
    pub fn start(shelf: Shelf) -> Self {
        let (sender, messages) = mpsc::channel();
        let (shelf, told) = (Arc::new(Mutex::new(shelf)), Arc::new(Told::default()));
        let (held, tells) = (shelf.clone(), told.clone());
        let thread = std::thread::Builder::new().name("keeper".into()).spawn(move || run(&messages, &held, &tells));
        if let Err(error) = thread {
            told.say(Some(Trouble::new(Code::Save).because(error)));
        }
        Self { sender, shelf, sent: Cell::new(0), told }
    }

    pub fn send(&self, change: Change) {
        self.sent.set(self.sent.get() + 1);
        let _ = self.sender.send(Message::Change(self.sent.get(), change));
    }

    /// The number of the last change that was sent, for `Reading::written`.
    pub fn sent(&self) -> u64 {
        self.sent.get()
    }

    /// Everything that was sent is on the disk when this returns, unless the disk needs longer than ten seconds.
    pub fn flush(&self) {
        self.flusher().flush();
    }

    /// The same for another thread, and the shelf with it.
    pub fn flusher(&self) -> Flusher {
        Flusher { sender: self.sender.clone(), shelf: self.shelf.clone(), told: self.told.clone() }
    }

    #[cfg(test)]
    pub fn shelf(&self) -> Arc<Mutex<Shelf>> {
        self.shelf.clone()
    }

    /// Rings when there is something new to ask: trouble, or a place that was refused.
    pub fn bell(&self) -> Bell {
        self.told.bell.clone()
    }

    /// Whether the last changes are on the disk, and why not; None as long as that is no news.
    pub fn trouble(&self) -> Option<Option<Trouble>> {
        let mut known = lock(&self.told.trouble);
        std::mem::take(&mut known.1).then(|| known.0.clone())
    }

    /// A place was not written, because somebody has read on elsewhere: the shelf has to be read again. Told once.
    pub fn refused(&self) -> bool {
        self.told.refused.swap(false, SeqCst)
    }
}

/// What a thread needs that reads the shelf as it is after the last change of the window.
#[derive(Clone)]
pub struct Flusher {
    sender: mpsc::Sender<Message>,
    shelf: Arc<Mutex<Shelf>>,
    told: Arc<Told>,
}

impl Flusher {
    pub fn flush(&self) {
        let (done, answer) = mpsc::channel();
        if self.sender.send(Message::Flush(done)).is_ok() {
            let _ = answer.recv_timeout(GOODBYE);
        }
    }

    pub fn shelf(&self) -> &Arc<Mutex<Shelf>> {
        &self.shelf
    }

    /// Reads the shelf, and with it the number of the last change of the window that is in it.
    pub fn read<T>(&self, read: impl FnOnce(&Shelf, u64) -> T) -> T {
        self.flush();
        let shelf = lock(&self.shelf);
        read(&shelf, self.told.written.load(SeqCst))
    }
}

/// The shelf for work in the background.
pub fn with<T>(shelf: &Mutex<Shelf>, work: impl FnOnce(&mut Shelf) -> T) -> T {
    work(&mut lock(shelf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::books::golden;

    fn place(id: &str, from: usize, to: usize, sure: bool) -> Change {
        Change::Place { id: id.into(), from: (1, from).into(), to: (1, to).into(), sure }
    }

    /// A change that breaks the thread of the keeper costs itself, and nothing that comes after it.
    #[test]
    fn what_breaks_the_keeper_costs_only_itself() {
        let folder = std::env::temp_dir().join(format!("orbit-keeper-breaks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut shelf = Shelf::open(&folder, "desktop").unwrap();
        let id = shelf.add("golden.epub", &golden::epub()).unwrap().id;
        let keeper = Keeper::start(shelf);
        keeper.send(Change::File { path: folder.join("breaks"), bytes: Vec::new() });
        keeper.flush();
        // He reads on.
        keeper.send(Change::Place { id: id.clone(), from: (0, 0).into(), to: (2, 7).into(), sure: true });
        keeper.flush();
        let place = Shelf::open(&folder, "desktop").unwrap().progress(&id).map(|place| (place.chapter, place.offset));
        drop(keeper);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(place, Some((2, 7)));
    }

    #[test]
    fn quick_changes_are_written_together() {
        let read = |hour, seconds| Change::Read { id: "a".into(), hour, seconds, words: 10 };
        let mark = |on| Change::Mark { id: "a".into(), place: (1, 5).into(), on };
        let mut pending = Vec::new();
        for change in [
            read(20, 1.5),
            place("a", 0, 1, true),
            mark(true),
            place("b", 2, 7, true),
            read(20, 2.),
            place("a", 1, 9, true),
            mark(false),
            read(21, 1.),
        ] {
            queue(&mut pending, change);
        }
        // A bookmark set and taken away again are two changes; of the places only the way from the first to the last counts.
        let sum = Change::Read { id: "a".into(), hour: 20, seconds: 3.5, words: 20 };
        assert_eq!(pending, [sum, place("a", 0, 9, true), mark(true), place("b", 2, 7, true), mark(false), read(21, 1.)]);
    }

    #[test]
    fn a_page_that_is_sure_keeps_its_time() {
        let queued = |changes: &[Change]| {
            let mut pending = Vec::new();
            changes.iter().for_each(|change| queue(&mut pending, change.clone()));
            pending
        };
        assert_eq!(queued(&[place("a", 0, 1, false), place("a", 1, 2, false)]), [place("a", 0, 2, false)]);
        assert_eq!(queued(&[place("a", 0, 1, false), place("a", 1, 2, true)]), [place("a", 0, 2, true)]);
        let both = [place("a", 0, 1, true), place("a", 1, 2, false)];
        assert_eq!(queued(&both), both);
        // Nobody is there to be asked any more: whatever waits counts, also what is on the disk already.
        let waits = [place("a", 0, 1, false), place("b", 0, 2, false), Change::Count];
        assert_eq!(queued(&waits), [place("a", 0, 1, true), place("b", 0, 2, true), Change::Count]);
    }

    #[test]
    fn what_is_done_is_written_soon_and_what_is_counted_with_it() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let read = || Change::Read { id: "a".into(), hour: 20, seconds: 1., words: 0 };
        let turned = || place("a", 0, 1, true);
        let mut pending = Pending::default();
        for second in 0..10 {
            pending.add(second, read(), at(second * 1000));
        }
        assert_eq!(pending.wait(at(9000)), Duration::from_secs(6));
        pending.add(10, turned(), at(9500));
        assert_eq!(pending.wait(at(9600)), Duration::from_millis(300));
        pending.add(11, read(), at(9800));
        assert_eq!(pending.wait(at(9900)), Duration::ZERO);
        assert_eq!((pending.changes.len(), pending.last), (2, 11));
        // Pages that are turned all the time do not put it off for ever.
        let mut pending = Pending::default();
        for tenth in 0..60 {
            pending.add(tenth, turned(), at(tenth * 100));
        }
        assert_eq!((pending.wait(at(4900)), pending.wait(at(5000))), (Duration::from_millis(100), Duration::ZERO));
        // What failed is tried again, also when nothing more comes.
        let pending = Pending { failed: Some(at(0)), ..Pending::default() };
        assert_eq!((pending.wait(at(0)), pending.wait(at(11_000))), (AGAIN, Duration::ZERO));
    }

    #[test]
    fn a_book_that_came_back_is_not_taken_off_once_more() {
        for comes_back in [true, false] {
            let folder = std::env::temp_dir().join(format!("orbit-keeper-back-{comes_back}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            let mut shelf = Shelf::open(&folder, "desktop").unwrap();
            let id = shelf.add("golden.epub", &golden::epub()).unwrap().id;
            let keeper = Keeper::start(shelf);
            // Its description cannot be written for a while.
            let (file, aside) = (folder.join("books").join(&id).join("book.json"), folder.join("aside"));
            std::fs::rename(&file, &aside).unwrap();
            std::fs::create_dir_all(file.join("x")).unwrap();
            keeper.send(Change::Hide(id.clone()));
            keeper.flush();
            assert!(keeper.trouble().is_some_and(|trouble| trouble.is_some()), "it was written");
            std::fs::remove_dir_all(&file).and_then(|()| std::fs::rename(&aside, &file)).unwrap();
            if comes_back {
                with(&keeper.shelf(), |shelf| shelf.unhide(&id)).unwrap();
            }
            keeper.flush();
            assert!(keeper.trouble() == Some(None), "it was not tried again");
            drop(keeper);
            assert_eq!(Shelf::open(&folder, "desktop").unwrap().book(&id).unwrap().hidden, !comes_back);
            let _ = std::fs::remove_dir_all(&folder);
        }
    }

    #[test]
    fn a_newer_place_is_not_written_over_and_a_full_disk_loses_nothing() {
        let folder = std::env::temp_dir().join(format!("orbit-keeper-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut shelf = Shelf::open(&folder, "desktop").unwrap();
        let id = shelf.add("golden.epub", &golden::epub()).unwrap().id;
        let keeper = Keeper::start(shelf);
        keeper.send(place(&id, 1, 2, true));
        keeper.flush();
        keeper.send(Change::Place { id: id.clone(), from: (0, 0).into(), to: (1, 4).into(), sure: true });
        keeper.flush();
        let at = || with(&keeper.shelf(), |shelf| shelf.progress(&id).map(|place| (place.chapter, place.offset)));
        assert_eq!(at(), Some((1, 4)));
        assert!(keeper.refused(), "the first one knew of a place that was not there");
        // Another device has read on.
        with(&keeper.shelf(), |shelf| shelf.set_position(&id, 2, 7).unwrap());
        keeper.send(place(&id, 4, 9, true));
        keeper.send(Change::Count);
        let (there, written) = keeper.flusher().read(|shelf, written| (shelf.progress(&id).unwrap().chapter, written));
        assert_eq!((there, written, keeper.sent()), (2, 4, 4));
        assert!(keeper.refused() && !keeper.refused() && keeper.trouble().is_none());
        // Nothing can be written for a while: a folder stands in the way of both files.
        for name in ["reading.json", "small.json"] {
            let _ = std::fs::remove_file(folder.join(name));
            std::fs::create_dir_all(folder.join(name).join("x")).unwrap();
        }
        keeper.send(Change::Place { id: id.clone(), from: (2, 7).into(), to: (3, 1).into(), sure: true });
        keeper.send(Change::File { path: folder.join("small.json"), bytes: b"[1]".to_vec() });
        keeper.flush();
        assert!(matches!(keeper.trouble(), Some(Some(_))) && keeper.trouble().is_none());
        for name in ["reading.json", "small.json"] {
            std::fs::remove_dir_all(folder.join(name)).unwrap();
        }
        keeper.flush();
        assert_eq!(keeper.trouble(), Some(None));
        assert_eq!(Shelf::open(&folder, "desktop").unwrap().progress(&id).unwrap().chapter, 3);
        assert_eq!(std::fs::read(folder.join("small.json")).unwrap(), b"[1]");
        // What is said about a book lies beside its text: that is tried again too, and only then everything is all right.
        let (book, aside) = (folder.join("books").join(&id).join("book.json"), folder.join("aside"));
        std::fs::rename(&book, &aside).unwrap();
        std::fs::create_dir_all(book.join("x")).unwrap();
        keeper.send(Change::Stars { id: id.clone(), stars: 5 });
        keeper.send(Change::Hide(id.clone()));
        keeper.flush();
        assert!(matches!(keeper.trouble(), Some(Some(_))));
        std::fs::remove_dir_all(&book).and_then(|()| std::fs::rename(&aside, &book)).unwrap();
        keeper.flush();
        assert_eq!(keeper.trouble(), Some(None));
        let shelf = Shelf::open(&folder, "desktop").unwrap();
        let entry = shelf.book(&id).unwrap();
        assert!(entry.hidden && entry.edits.rating == 5);
        drop(keeper);
        crate::samples::clear(&folder);
    }
}
