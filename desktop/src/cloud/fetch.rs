//! Bringing a book here that lies in Dropbox or in the books folder, and sending one there. The window lets a book go at once when somebody
//! stops it; the thread behind may need a little longer to notice.
use super::*;
use crate::model::{Away, CloudBook, Import, Library, State, arrived, lock};
use gpui::WeakEntity;
use orbit_core::{
    cloud::{download_with, upload},
    dropbox::{File, STOPPED},
    shelf::Shelf,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};

/// How often the window looks how much has come.
const TICK: Duration = Duration::from_millis(40);
/// The share of the way that the download takes; the rest is reading the book and laying it on the shelf.
const LOADED: f32 = 0.94;
/// The place that somebody has read elsewhere shall be there when the book opens, but nobody waits long for it.
const PLACE: Duration = Duration::from_millis(2500);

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

/// Brings one book onto the shelf on the disk. `keep`: the books folder, when downloads are laid there too.
fn bring(book: &CloudBook, door: &Door, library: &Library, keep: Option<PathBuf>, way: &Way) -> Result<Import, String> {
    let shelf = library.shelf();
    // It may just have been taken off the shelf: that has to be on the disk before it comes back.
    library.flush();
    let id = if let Some(path) = &book.path {
        let bytes = orbit_core::books::source_bytes(path)?;
        way.at(LOADED / 2.);
        let id = Shelf::add_beside(shelf, &book.file, &bytes)?.id;
        lock(shelf).set_original(&id, Some(path))?;
        id
    } else {
        let client = door.open()?;
        let file = if book.rev.is_empty() {
            // Noted by an older version, which did not say what exactly lies there.
            let found = client.books()?.into_iter().find(|file| file.name.eq_ignore_ascii_case(&book.file));
            found.ok_or(orbit_core::dropbox::VANISHED)?
        } else {
            let (name, rev, content_hash) = (book.file.clone(), book.rev.clone(), book.hash.clone());
            File { name, path_display: String::new(), size: book.size, rev, server_modified: String::new(), content_hash }
        };
        let id = download_with(shelf, &client, &file, &mut |done, all| way.at(done as f32 / all.max(1) as f32 * LOADED))?.id;
        if let Some(folder) = keep {
            // The book is here also when its file cannot be laid there.
            lock(shelf).lay_out(&id, &folder).map_err(|error| eprintln!("not laid into the books folder: {error}")).ok();
        }
        id
    };
    way.at((1. + LOADED) / 2.);
    arrived(shelf, library.folder(), &id)
}

impl Cloud {
    /// How much of a book has come, 0 to 1; None for one that nobody fetches.
    pub fn fetching(&self, book: usize) -> Option<f32> {
        self.fetching.get(&book).map(|coming| coming.share)
    }

    pub fn sending(&self, book: usize) -> bool {
        self.sending.contains_key(&book)
    }

    /// Whether the file of a book that is here lies in Dropbox too, as far as the last look into it tells.
    pub fn is_there(&self, book: usize, cx: &App) -> bool {
        self.account == Account::In && self.model.read(cx).hash(book).is_some_and(|hash| self.lists.has(&hash))
    }

    /// Whether the file of a book that is here lies in the books folder, as far as the last look into it tells: taken off the shelf the book
    /// still stands there, as one that can come back. `but`: a file that does not count, because it goes with the book.
    pub fn is_in_folder(&self, book: usize, but: Option<&Path>, cx: &App) -> bool {
        let model = self.model.read(cx);
        let (hash, shelf) = (model.hash(book), model.shelf());
        let Some(id) = shelf.books.get(book).map(|book| book.id.as_str()) else { return false };
        let is_it = |file: &&CloudBook| file.id.as_deref() == Some(id) || hash.is_some() && file.hash == hash;
        // Windows does not ask how a name is written.
        let name = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
        let goes = but.map(name);
        self.lists.folder().iter().filter(is_it).any(|file| goes.is_none() || file.path.as_deref().map(name) != goes)
    }

    /// Whether Dropbox has to know who asks before it gives this book away.
    pub fn asks_who(&self, book: usize, cx: &App) -> bool {
        let lies = self.model.read(cx).away(book).map(|away| away.lies());
        self.account != Account::In && lies == Some(Away::Dropbox) && !self.is_invented(cx)
    }

    /// Brings a book here that lies somewhere else. `CloudEvent::Here` or `Failed` tell how it went.
    pub fn fetch(&mut self, book: usize, cx: &mut Context<Self>) {
        let Some(away) = self.model.read(cx).away(book) else { return };
        if self.fetching.contains_key(&book) {
            return;
        }
        if self.asks_who(book, cx) {
            return cx.emit(CloudEvent::Failed(t("cloud.trouble.out")));
        }
        if away.lies() == Away::Dropbox && (self.is_played(cx) || self.is_invented(cx)) {
            return self.play_fetch(book, cx);
        }
        let (door, library, way) = (self.way(cx), self.model.read(cx).library(), Way::default());
        let set = prefs(cx);
        let keep = set.books.keep_files.then(|| start::books_folder_of(set, library.folder()));
        self.fetching.insert(book, Coming { share: 0., stop: way.stop.clone() });
        let (told, of, stopped) = (way.clone(), library.clone(), way.stop.clone());
        let brought = aside("fetch", move || bring(&away, &door, &of, keep, &told));
        // Not kept beside the book: when somebody stops it at the last moment it is here all the same, and has to be seen.
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let mut brought = Box::pin(brought);
            let brought = loop {
                if let Some(brought) = super::rounds::within(TICK, &mut brought, cx).await {
                    break brought.unwrap_or_else(|| Err(String::new()));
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
                    this.parked.0.retain(|_, coming| !Arc::ptr_eq(&coming.stop, &stopped));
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
        if unread && self.goes_by_itself(cx) && self.trouble.is_none() {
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

    fn did_not_come(&mut self, book: usize, error: &str, wanted: bool, cx: &mut Context<Self>) {
        // One that was stopped is no trouble, and was let go already.
        if wanted && error != STOPPED {
            self.fetching.remove(&book);
            let (why, signed_out) = words::about_book(error);
            if signed_out {
                self.refused();
            }
            self.write(why.clone(), cx);
            cx.emit(CloudEvent::Failed(why));
            self.look(cx);
        }
        cx.notify();
    }

    /// The book does not have to come any more.
    pub fn stop(&mut self, book: usize, cx: &mut Context<Self>) {
        if let Some(coming) = self.fetching.remove(&book) {
            coming.stop.store(true, Relaxed);
        }
        cx.notify();
    }

    /// Lays the file of a book into Dropbox.
    pub fn send(&mut self, book: usize, cx: &mut Context<Self>) {
        if self.sending(book) {
            return;
        }
        if self.account != Account::In {
            return cx.emit(CloudEvent::Failed(t("cloud.trouble.out")));
        }
        if self.is_played(cx) {
            return self.play_send(book, cx);
        }
        if !self.has_partner(cx) {
            return cx.emit(CloudEvent::Failed(t("cloud.trouble.example")));
        }
        let model = self.model.read(cx);
        let Some(id) = model.shelf().books.get(book).filter(|book| book.here()).map(|book| book.id.clone()) else { return };
        let (door, library) = (self.way(cx), model.library());
        let of = library.clone();
        // An upload makes the folder it goes to, also one whose name is written wrongly.
        let is_there = door.config().root == self.kept.root;
        let sent = aside("send", move || {
            let client = door.open()?;
            if !is_there {
                client.books()?;
            }
            upload(of.shelf(), &client, &id)
        });
        let going = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let sent = sent.await.unwrap_or_else(|| Err(String::new()));
            let _ = this.update(cx, |this, cx| {
                if !library.is(&this.model.read(cx).library()) {
                    this.parked.1.remove(&book);
                    return;
                }
                this.sending.remove(&book);
                match sent {
                    Ok(_) => {
                        this.sent(book, cx);
                        this.look(cx);
                        this.follow(cx);
                    }
                    Err(error) => {
                        let (why, signed_out) = words::about_book(&error);
                        if signed_out {
                            this.refused();
                        }
                        this.write(why.clone(), cx);
                        cx.emit(CloudEvent::Failed(why));
                    }
                }
                cx.notify();
            });
        });
        self.sending.insert(book, going);
        cx.notify();
    }

    pub(super) fn sent(&mut self, book: usize, cx: &mut Context<Self>) {
        let title = self.model.read(cx).shelf().books.get(book).map(|book| book.short.clone()).unwrap_or_default();
        self.write(fill("cloud.journal.sent", &[("title", &title)]), cx);
        cx.emit(CloudEvent::Sent(book));
    }
}
