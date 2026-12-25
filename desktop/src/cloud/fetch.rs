//! Bringing a book here that lies in a cloud or in the books folder, and sending one there. The window lets a book go at once when somebody
//! stops it; the thread behind may need a little longer to notice.
//!
//! A book that lies in several places comes from the first one that gives it: the folder, then the clouds, first those that answer. Nobody hears
//! a sentence as long as there is another place.
use super::*;
use crate::model::{CloudBook, Import, Library, State, arrived};
use gpui::WeakEntity;
use orbit_core::{cloud, shelf::Shelf};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    time::Duration,
};

/// How often the window looks how much has come.
const TICK: Duration = Duration::from_millis(40);
/// The share of the way that the download takes; the rest is reading the book and laying it on the shelf.
const LOADED: f32 = 0.94;
/// The place that somebody has read elsewhere shall be there when the book opens, but nobody waits long for it.
const PLACE: Duration = Duration::from_millis(2500);

/// Books on their way to one cloud.
pub type Sends = HashMap<usize, Task<()>>;

/// A book on its way.
pub struct Coming {
    pub(super) share: f32,
    stop: Arc<AtomicBool>,
}

impl Coming {
    pub fn new() -> Self {
        Self { share: 0., stop: Arc::default() }
    }

    /// The thread behind it notices that a little later.
    pub(super) fn end(&self) {
        self.stop.store(true, Relaxed);
    }
}

/// What the thread tells the window.
#[derive(Clone, Default)]
struct Way {
    share: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
}

impl Way {
    fn at(&self, share: f32) -> bool {
        self.share.store(share.to_bits(), Relaxed);
        !self.stop.load(Relaxed)
    }

    fn share(&self) -> f32 {
        f32::from_bits(self.share.load(Relaxed))
    }
}

/// Lays the file of the books folder onto the shelf; the id of the book.
fn from_folder(path: &Path, library: &Library, way: &Way) -> Result<String, Trouble> {
    let shelf = library.shelf();
    let bytes = orbit_core::books::source_bytes(path)?;
    way.at(LOADED / 2.);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let entry = Shelf::add_beside(shelf, &name, &bytes)?;
    if entry.editions.is_empty() || entry.file_id() == orbit_core::books::digest(&bytes) {
        lock(shelf).set_original(&entry.id, Some(path))?;
    }
    Ok(entry.id)
}

/// The same from the first of these clouds that gives it.
fn from_clouds(book: &CloudBook, doors: &[Door], library: &Library, way: &Way) -> Result<String, Trouble> {
    let shelf = library.shelf();
    let device = lock(shelf).device().to_owned();
    let (mut clients, mut places, mut first) = (Vec::new(), Vec::new(), None);
    for door in doors {
        let Some(there) = book.there(door.cloud()) else { continue };
        let found = door.open(&device).and_then(|client| {
            let file = if there.version.is_empty() {
                // Noted by an older version, which did not say what exactly lies there.
                let found = client.partner().books()?.into_iter().find(|file| file.name.eq_ignore_ascii_case(&there.name));
                found.ok_or_else(|| door.cloud().trouble(Code::Vanished))?
            } else {
                there.file(book.size)
            };
            Ok((client, file))
        });
        match found {
            Ok((client, file)) => {
                clients.push(client);
                places.push(file);
            }
            Err(trouble) => _ = first.get_or_insert(trouble),
        }
    }
    let partners: Vec<_> = clients.iter().map(|client| client.partner()).collect();
    let mut told = |done: u64, all: u64| way.at(done as f32 / all.max(1) as f32 * LOADED);
    let brought = cloud::fetch(shelf, &partners, &places, &mut told);
    brought.map(|entry| entry.id).map_err(|trouble| if places.is_empty() { first.unwrap_or(trouble) } else { trouble })
}

/// Brings one book onto the shelf on the disk. `doors`: the clouds it lies in, in the order in which they are asked. `keep`: the books folder,
/// when downloads are laid there too.
fn bring(book: &CloudBook, doors: &[Door], library: &Library, keep: Option<PathBuf>, way: &Way) -> Result<Import, Trouble> {
    // It may just have been taken off the shelf: that has to be on the disk before it comes back.
    library.flush();
    let here = book.path.as_deref().map(|path| from_folder(path, library, way));
    let id = match here {
        Some(Ok(id)) => id,
        Some(Err(error)) if doors.is_empty() => return Err(error),
        other => {
            let id = from_clouds(book, doors, library, way).map_err(|trouble| other.and_then(Result::err).unwrap_or(trouble))?;
            if let Some(folder) = keep {
                // The book is here also when its file cannot be laid there.
                let laid = lock(library.shelf()).lay_out(&id, &folder);
                laid.map_err(|error| eprintln!("not laid into the books folder: {error}")).ok();
            }
            id
        }
    };
    way.at((1. + LOADED) / 2.);
    arrived(library.shelf(), library.folder(), &id)
}

impl Cloud {
    /// How much of a book has come, 0 to 1; None for one that nobody fetches.
    pub fn fetching(&self, book: usize) -> Option<f32> {
        self.fetching.get(&book).map(|coming| coming.share)
    }

    /// Whether this book is on its way to this cloud.
    pub fn sending(&self, book: usize, cloud: Kind) -> bool {
        self.side(cloud).sending.contains_key(&book)
    }

    /// Those of these files that are the one of a book that is here.
    fn files_of<'a>(&self, book: usize, files: &'a [CloudBook], cx: &App) -> Vec<&'a CloudBook> {
        let model = self.model.read(cx);
        let (hash, shelf) = (model.hash(book), model.shelf());
        let Some(id) = model.digest(book).or_else(|| shelf.books.get(book).map(|book| book.id.as_str())) else { return Vec::new() };
        files.iter().filter(|file| file.id.as_deref() == Some(id) || hash.is_some() && file.hash == hash).collect()
    }

    /// Whether the file of a book that is here lies in this cloud too, as far as the last look into it tells.
    pub fn is_there(&self, book: usize, cloud: Kind, cx: &App) -> bool {
        let side = self.side(cloud);
        side.is_in() && !self.files_of(book, side.look.books(), cx).is_empty()
    }

    /// Whether the file of a book that is here lies in the books folder, as far as the last look into it tells: taken off the shelf the book
    /// still stands there, as one that can come back. `but`: a file that does not count, because it goes with the book.
    pub fn is_in_folder(&self, book: usize, but: Option<&Path>, cx: &App) -> bool {
        // Windows does not ask how a name is written.
        let name = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
        let goes = but.map(name);
        self.files_of(book, self.files.books(), cx).iter().any(|file| goes.is_none() || file.path.as_deref().map(name) != goes)
    }

    /// The clouds that can be asked for this book, in the order in which that is done: first those that answer.
    pub(super) fn givers(&self, book: &CloudBook) -> Vec<Kind> {
        let mut clouds: Vec<Kind> = book.lies().clouds().filter(|cloud| self.side(*cloud).is_in()).collect();
        clouds.sort_by_key(|cloud| (self.side(*cloud).trouble.is_some() || self.side(*cloud).health.fails(), *cloud));
        clouds
    }

    /// The cloud that has to know who asks before it gives this book away; None when the book can come from somewhere without that.
    pub fn asks_who(&self, book: usize, cx: &App) -> Option<Kind> {
        let away = self.model.read(cx).away(book)?;
        let comes = away.lies().folder || !self.givers(&away).is_empty() || self.is_invented(cx);
        away.lies().clouds().next().filter(|_| !comes)
    }

    /// Brings a book here that lies somewhere else. `CloudEvent::Here` or `Failed` tell how it went.
    pub fn fetch(&mut self, book: usize, cx: &mut Context<Self>) {
        let Some(away) = self.model.read(cx).away(book) else { return };
        if self.fetching.contains_key(&book) {
            return;
        }
        if self.asks_who(book, cx).is_some() {
            return cx.emit(CloudEvent::Failed(t("cloud.trouble.out")));
        }
        if !away.lies().folder && (self.is_played(cx) || self.is_invented(cx)) {
            return self.play_fetch(book, cx);
        }
        let doors: Vec<Door> = self.givers(&away).into_iter().map(|cloud| self.way_to(cloud, cx)).collect();
        let (library, way) = (self.model.read(cx).library(), Way::default());
        let set = prefs(cx);
        let keep = set.books.keep_files.then(|| start::books_folder_of(set, library.folder()));
        self.fetching.insert(book, Coming { share: 0., stop: way.stop.clone() });
        let (told, of, stopped) = (way.clone(), library.clone(), way.stop.clone());
        let brought = aside("fetch", move || bring(&away, &doors, &of, keep, &told));
        // Not kept beside the book: when somebody stops it at the last moment it is here all the same, and has to be seen.
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let mut brought = Box::pin(brought);
            let brought = loop {
                if let Some(brought) = super::rounds::within(TICK, &mut brought, cx).await {
                    break brought.unwrap_or_else(|| Err(Code::Inner.into()));
                }
                let share = way.share();
                let told = this.update(cx, |this, cx| {
                    if let Some(coming) = this.fetching.get_mut(&book).filter(|coming| Arc::ptr_eq(&coming.stop, &way.stop))
                        && coming.share != share
                    {
                        coming.share = share;
                        cx.notify();
                    }
                });
                if told.is_err() {
                    return;
                }
            };
            let wanted = !stopped.load(Relaxed);
            let place = this.update(cx, |this, cx| {
                if !library.is(&this.model.read(cx).library()) {
                    // Another shelf is seen by now. The book is on its own one, and is found there when that comes back.
                    this.parked.retain(|_, coming| !Arc::ptr_eq(&coming.stop, &stopped));
                    return false;
                }
                match brought {
                    Ok(import) => this.came(import, book, wanted, cx),
                    Err(error) => {
                        this.did_not_come(book, &error, wanted, cx);
                        false
                    }
                }
            });
            if !place.unwrap_or(false) {
                return;
            }
            // The place from the other devices and from Moon+ Reader comes right away.
            let begun = std::time::Instant::now();
            while begun.elapsed() < PLACE && this.update(cx, |this, _| this.busy()).unwrap_or(false) {
                cx.background_executor().timer(TICK).await;
            }
            let _ = this.update(cx, |this, cx| this.here(book, cx));
        })
        .detach();
        cx.notify();
    }

    /// The book is on the shelf. True when its place is still asked for.
    fn came(&mut self, import: Import, book: usize, wanted: bool, cx: &mut Context<Self>) -> bool {
        let book = self.model.update(cx, |model, cx| model.arrive(import, book, cx));
        let shelf = self.model.read(cx).shelf();
        let title = shelf.books.get(book).map(|book| book.short.clone()).unwrap_or_default();
        self.write(fill("cloud.journal.here", &[("title", &title)]), cx);
        if !wanted {
            cx.notify();
            return false;
        }
        let unread = shelf.books.get(book).is_some_and(|book| book.state == State::Unread);
        let some_answer = self.sides.iter().any(|side| side.is_in() && side.trouble.is_none());
        if unread && some_answer && self.goes_by_itself(cx) {
            self.follow(cx);
            return true;
        }
        self.here(book, cx);
        false
    }

    fn here(&mut self, book: usize, cx: &mut Context<Self>) {
        self.fetching.remove(&book);
        cx.emit(CloudEvent::Here(book));
        cx.notify();
    }

    fn did_not_come(&mut self, book: usize, error: &Trouble, wanted: bool, cx: &mut Context<Self>) {
        // One that was stopped is no trouble, and was let go already.
        if wanted && error.code != Code::Stopped {
            self.fetching.remove(&book);
            self.book_trouble(error, cx);
            self.look(cx);
        }
        cx.notify();
    }

    /// Why a book did not come or go, as a sentence for whoever wanted it.
    fn book_trouble(&mut self, error: &Trouble, cx: &mut Context<Self>) {
        let (why, signed_out) = words::about_book(error);
        if let Some(cloud) = names::cloud_of(error).filter(|cloud| signed_out && self.side(*cloud).is_in()) {
            self.refused(cloud);
        }
        self.write(why.clone(), cx);
        cx.emit(CloudEvent::Failed(why));
    }

    /// The book does not have to come any more.
    pub fn stop(&mut self, book: usize, cx: &mut Context<Self>) {
        if let Some(coming) = self.fetching.remove(&book) {
            coming.stop.store(true, Relaxed);
        }
        cx.notify();
    }

    /// Lays the file of a book into this cloud, and into no other.
    pub fn send(&mut self, book: usize, cloud: Kind, cx: &mut Context<Self>) {
        if self.sending(book, cloud) {
            return;
        }
        if !self.side(cloud).is_in() {
            return cx.emit(CloudEvent::Failed(t("cloud.trouble.out")));
        }
        if self.is_played(cx) {
            return self.play_send(book, cloud, cx);
        }
        if !self.has_partner(cx) {
            return cx.emit(CloudEvent::Failed(t("cloud.trouble.example")));
        }
        let model = self.model.read(cx);
        let Some(id) = model.shelf().books.get(book).filter(|book| book.here()).map(|book| book.id.clone()) else { return };
        let (door, library) = (self.way_to(cloud, cx), model.library());
        let of = library.clone();
        // An upload makes the folder it goes to, also one whose name is written wrongly.
        let unseen = cloud == Kind::Dropbox && self.side(cloud).kept.root != prefs(cx).cloud.root;
        let sent = aside("send", move || {
            let device = lock(of.shelf()).device().to_owned();
            let client = door.open(&device)?;
            if unseen {
                client.partner().books()?;
            }
            cloud::send(of.shelf(), client.partner(), &id, &mut |_, _| true)
        });
        let going = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let sent = sent.await.unwrap_or_else(|| Err(cloud.trouble(Code::Inner)));
            let _ = this.update(cx, |this, cx| {
                if !library.is(&this.model.read(cx).library()) {
                    this.side_mut(cloud).parked.remove(&book);
                    return;
                }
                this.side_mut(cloud).sending.remove(&book);
                match sent {
                    Ok(_) => {
                        this.sent(book, cloud, cx);
                        this.look_into(Place::Cloud(cloud), cx);
                        this.follow(cx);
                    }
                    Err(error) => this.book_trouble(&error, cx),
                }
                cx.notify();
            });
        });
        self.side_mut(cloud).sending.insert(book, going);
        cx.notify();
    }

    pub(super) fn sent(&mut self, book: usize, cloud: Kind, cx: &mut Context<Self>) {
        let title = self.model.read(cx).shelf().books.get(book).map(|book| book.short.clone()).unwrap_or_default();
        self.write(fill_of(cloud, "cloud.journal.sent", &[("title", &title)]), cx);
        cx.emit(CloudEvent::Sent(book, cloud));
    }
}
