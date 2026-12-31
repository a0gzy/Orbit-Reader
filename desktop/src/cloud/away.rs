//! Books that are not on this shelf: files in the books folder and in the clouds. They are read lightly, title and cover, behind the window;
//! what was read once is kept beside the shelf by the name of the file, its size and its time, or by its contents.
//!
//! Every place is looked through on a thread of its own: a cloud that does not answer takes half a minute to say so, and must not hold back what
//! lies in the other one. `Desk::lie` puts together what lies in several of them.
use super::*;
use crate::model::{Away, Bell, CloudBook, Library, There};
use gpui::WeakEntity;
use orbit_core::{
    books::{is_open, stem},
    cloud::{Covers, Peek, follow_names, local_books, remote_books},
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// The first screen comes first.
const FIRST: Duration = Duration::from_millis(1500);
/// Who comes back to the window later than this sees what is new in the clouds.
const OLD: Duration = Duration::from_secs(300);
/// Covers that come one after the other are shown so often.
const STEP: Duration = Duration::from_millis(400);

/// Where books lie that are not here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Folder,
    Cloud(Kind),
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditionOffer {
    pub id: String,
    pub local: String,
    pub file: orbit_core::partner::File,
    pub deferred: bool,
}

/// What lies in one place, and how it is looked for.
#[derive(Default)]
pub struct Look {
    books: Vec<CloudBook>,
    updates: Vec<EditionOffer>,
    looking: Option<Task<()>>,
    /// It was asked for once more meanwhile.
    again: bool,
    /// When this place was looked through last.
    asked: Option<Instant>,
    /// It did not answer: after the next round that goes well it is asked again.
    waits: bool,
}

impl Look {
    pub fn waits_for_a_round(&self) -> bool {
        self.waits && self.looking.is_none()
    }

    /// Nobody is there any more who could be asked. What was found stays: it is brought when somebody signs in again.
    pub fn end(&mut self) {
        self.updates.clear();
        (self.looking, self.again, self.waits) = (None, false, false);
    }

    pub fn books(&self) -> &[CloudBook] {
        &self.books
    }

    #[cfg(test)]
    pub fn is_looking(&self) -> bool {
        self.looking.is_some()
    }
}

/// What a look has found so far.
#[derive(Clone, Default)]
struct Found {
    books: Option<Vec<CloudBook>>,
    updates: Vec<EditionOffer>,
    trouble: Option<Trouble>,
}

fn noted(name: &str, peek: Peek) -> CloudBook {
    CloudBook {
        file: name.to_owned(),
        title: peek.title,
        author: peek.author,
        series: peek.series,
        number: peek.series_index,
        cover: peek.cover.and_then(|cover| Some(cover.file_name()?.to_string_lossy().into_owned())),
        ..CloudBook::default()
    }
}

/// The books of a folder. None when nobody can tell: its disk is not there.
fn in_folder(folder: &Path, covers: &Covers) -> Option<Vec<CloudBook>> {
    if !folder.is_dir() {
        return folder.ancestors().skip(1).any(Path::is_dir).then(Vec::new);
    }
    let mut books = Vec::new();
    for path in local_books(folder).ok()? {
        let Ok(known) = covers.local(&path) else { continue };
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let book = noted(&name, known.peek);
        books.push(CloudBook { path: Some(path), id: Some(known.id), hash: Some(known.content_hash), size: known.size, ..book });
    }
    Some(books)
}

/// The books of a cloud: first all their names, then titles and covers as they come.
fn in_cloud(door: &Door, library: &Library, covers: &Covers, target: &Mutex<Found>, tell: &mut dyn FnMut(&[CloudBook])) -> Result<Vec<CloudBook>, Trouble> {
    let device = lock(library.shelf()).device().to_owned();
    let client = door.open(&device)?;
    let mut files = Vec::new();
    for file in remote_books(client.partner())? {
        // What lies in a zip file its name does not say. It is looked at once, then that is known.
        if is_open(&file.name) || !covers.fetch(client.partner(), &file)?.other {
            files.push(file);
        }
    }
    let hidden: Vec<Option<String>> = {
        let mut shelf = lock(library.shelf());
        follow_names(&mut shelf, &files)?;
        for (id, file, deferred) in shelf.edition_offers(&files) {
            files.retain(|f| f.key != file.key);
            let local = shelf.book(&id)?.file_id().to_owned();
            lock(target).updates.push(EditionOffer { id, local, file, deferred });
        }
        files.iter().map(|file| shelf.hidden_by(&file.contents)).collect()
    };
    let mut unknown = Vec::new();
    let mut books = Vec::new();
    for (i, (file, hidden)) in files.iter().zip(hidden).enumerate() {
        let peek = covers.known(file).unwrap_or_else(|| {
            unknown.push(i);
            Peek { title: stem(&file.name), ..Peek::default() }
        });
        let (id, hash) = (file.contents.sha256.clone().or(hidden), file.contents.dropbox.clone());
        books.push(CloudBook { id, hash, size: file.size, clouds: vec![There::of(file)], ..noted(&file.name, peek) });
    }
    tell(&books);
    for i in unknown {
        let peek = covers.fetch(client.partner(), &files[i])?;
        let old = std::mem::take(&mut books[i]);
        books[i] = CloudBook { id: old.id, hash: old.hash, size: old.size, clouds: old.clouds, ..noted(&files[i].name, peek) };
        tell(&books);
    }
    Ok(books)
}

impl Cloud {
    pub fn has_update(&self, id: &str) -> bool {
        self.edition_offers().iter().any(|book| book.id == id)
    }

    pub fn edition_offers(&self) -> &[EditionOffer] {
        &self.side(Kind::Dropbox).look.updates
    }

    /// Looks for books in the clouds and in the books folder anew.
    pub fn look(&mut self, cx: &mut Context<Self>) {
        self.look_into(Place::Folder, cx);
        Kind::ALL.into_iter().for_each(|cloud| self.look_into(Place::Cloud(cloud), cx));
    }

    pub(super) fn look_soon(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            cx.background_executor().timer(FIRST).await;
            let _ = this.update(cx, |this, cx| this.look(cx));
        })
        .detach();
    }

    /// Somebody is back at the window: he may have laid a file into the folder.
    pub(super) fn look_again(&mut self, cx: &mut Context<Self>) {
        self.look_into(Place::Folder, cx);
        for cloud in Kind::ALL {
            if self.side(cloud).look.asked.is_none_or(|asked| asked.elapsed() >= OLD) {
                self.look_into(Place::Cloud(cloud), cx);
            }
        }
    }

    fn look_at(&mut self, place: Place) -> &mut Look {
        match place {
            Place::Folder => &mut self.files,
            Place::Cloud(cloud) => &mut self.side_mut(cloud).look,
        }
    }

    pub(super) fn look_into(&mut self, place: Place, cx: &mut Context<Self>) {
        // Invented books lie nowhere.
        if !self.has_partner(cx) || self.is_played(cx) && self.model.read(cx).example() {
            return;
        }
        let door = match place {
            Place::Folder => None,
            Place::Cloud(cloud) if self.side(cloud).is_in() && !self.is_played(cx) => Some(self.way_to(cloud, cx)),
            Place::Cloud(_) => return,
        };
        let library = self.model.read(cx).library();
        let folder = start::books_folder_of(prefs(cx), library.folder());
        let look = self.look_at(place);
        if look.looking.is_some() {
            look.again = true;
            return;
        }
        (look.asked, look.waits) = (Some(Instant::now()), false);
        let (bell, found) = (Bell::default(), Arc::new(Mutex::new(Found::default())));
        let (rings, target, of) = (bell.clone(), found.clone(), library.clone());
        let done = aside("books elsewhere", move || {
            let covers = Covers::new(&of.folder().join("cloud"));
            // A folder that is still being read says nothing about a book that is missing in it: it is told once, at the end.
            let Some(door) = door else {
                lock(&target).books = in_folder(&folder, &covers);
                return;
            };
            let mut told: Option<Instant> = None;
            let books = in_cloud(&door, &of, &covers, &target, &mut |books| {
                lock(&target).books = Some(books.to_vec());
                if told.is_none_or(|told| told.elapsed() >= STEP) {
                    told = Some(Instant::now());
                    rings.ring();
                }
            });
            match books {
                Ok(books) => lock(&target).books = Some(books),
                Err(error) => lock(&target).trouble = Some(error),
            }
        });
        let looking = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let mut done = Box::pin(done);
            loop {
                let over = super::rounds::first(&mut done, bell.rung()).await;
                let now = lock(&found).clone();
                let told = this.update(cx, |this, cx| library.is(&this.model.read(cx).library()) && this.found(place, now, cx));
                match (over, told) {
                    (true, Ok(true)) => break,
                    (false, Ok(true)) => {}
                    _ => return,
                }
            }
            let _ = this.update(cx, |this, cx| {
                let look = this.look_at(place);
                look.looking = None;
                if std::mem::take(&mut look.again) {
                    this.look_into(place, cx);
                }
            });
        });
        self.look_at(place).looking = Some(looking);
    }

    /// Shows what was found so far in this place.
    fn found(&mut self, place: Place, found: Found, cx: &mut Context<Self>) -> bool {
        if let Some(error) = found.trouble {
            // The next round says what is wrong; the list comes after one that goes well. But whoever has just written the name of a folder
            // shall hear of it, also when rounds do not come by themselves.
            eprintln!("no list of the books in a cloud: {error}");
            self.look_at(place).waits = true;
            let is_other = self.side(Kind::Dropbox).kept.root != prefs(cx).cloud.root;
            let is_missing = error.code == Code::NoFolder && !self.rounds.making && is_other;
            let why = Some(words::sentence(&error).0).filter(|why| is_missing && self.side(Kind::Dropbox).trouble.as_ref() != Some(why));
            if let Some(why) = why {
                self.write(why.clone(), cx);
                self.side_mut(Kind::Dropbox).trouble = Some(why);
                cx.notify();
            }
        }
        let Some(books) = found.books else { return true };
        if self.look_at(place).updates != found.updates {
            // A scan reports covers in several waves. Announce new revisions only once.
            let previous = &self.look_at(place).updates;
            let fresh = found.updates.iter().any(|offer| !offer.deferred && !previous.contains(offer));
            self.look_at(place).updates = found.updates;
            if fresh {
                cx.emit(CloudEvent::Editions);
            }
            cx.notify();
        }
        self.look_at(place).books = books;
        let asked = match place {
            Place::Folder => Away::FOLDER,
            Place::Cloud(cloud) => Away::of([cloud]),
        };
        // The folder comes first, and then Dropbox: what lies in several places has its name from the first of them.
        let all = self.files.books.iter().chain(self.sides.iter().flat_map(|side| side.look.books())).cloned().collect();
        self.model.update(cx, |model, cx| model.lie(all, asked, cx));
        true
    }
}
