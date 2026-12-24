//! Books that are not on this shelf: files in the books folder and in Dropbox. They are read lightly, title and cover, behind the window;
//! what was read once is kept beside the shelf by the name of the file, its size and its time, or by its contents.
use super::*;
use crate::model::{Away, Bell, CloudBook, Library, lock};
use gpui::WeakEntity;
use orbit_core::{
    books::{is_open, stem},
    cloud::{Covers, Peek, follow_names, local_books, remote_books},
};
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// The first screen comes first.
const FIRST: Duration = Duration::from_millis(1500);
/// Who comes back to the window later than this sees what is new in Dropbox.
const OLD: Duration = Duration::from_secs(300);
/// Covers that come one after the other are shown so often.
const STEP: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Lists {
    folder: Vec<CloudBook>,
    dropbox: Vec<CloudBook>,
    looking: Option<Task<()>>,
    /// It was asked for once more meanwhile; whether Dropbox was meant too.
    again: Option<bool>,
    /// When Dropbox was asked last.
    asked: Option<Instant>,
    /// Dropbox did not answer: after the next round that goes well it is asked again.
    waits: bool,
}

impl Lists {
    pub fn waits_for_a_round(&self) -> bool {
        self.waits && self.looking.is_none()
    }

    /// Whether something with these contents lies in Dropbox.
    pub fn has(&self, hash: &str) -> bool {
        self.dropbox.iter().any(|book| book.hash.as_deref() == Some(hash))
    }

    pub fn folder(&self) -> &[CloudBook] {
        &self.folder
    }
}

/// What a look has found so far; a place that was not looked at is none.
#[derive(Clone, Default)]
struct Found {
    folder: Option<Vec<CloudBook>>,
    dropbox: Option<Vec<CloudBook>>,
    trouble: Option<String>,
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
fn in_folder(folder: &Path, covers: &Covers, tell: &mut dyn FnMut(&[CloudBook])) -> Option<Vec<CloudBook>> {
    if !folder.is_dir() {
        return folder.ancestors().skip(1).any(Path::is_dir).then(Vec::new);
    }
    let mut books = Vec::new();
    for path in local_books(folder).ok()? {
        let Ok(known) = covers.local(&path) else { continue };
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let book = noted(&name, known.peek);
        books.push(CloudBook { path: Some(path), id: Some(known.id), hash: Some(known.content_hash), size: known.size, ..book });
        tell(&books);
    }
    Some(books)
}

/// The books of the folder in Dropbox: first all their names, then titles and covers as they come.
fn in_dropbox(door: &Door, library: &Library, covers: &Covers, tell: &mut dyn FnMut(&[CloudBook])) -> Result<Vec<CloudBook>, String> {
    let client = door.open()?;
    let mut files = Vec::new();
    for file in remote_books(&client)? {
        // What lies in a zip file its name does not say. It is looked at once, then that is known.
        if is_open(&file.name) || !covers.fetch(&client, &file)?.other {
            files.push(file);
        }
    }
    let hidden: Vec<Option<String>> = {
        let mut shelf = lock(library.shelf());
        follow_names(&mut shelf, &files)?;
        files.iter().map(|file| shelf.hidden_by_dropbox_hash(file.content_hash.as_deref()?)).collect()
    };
    let mut unknown = Vec::new();
    let mut books = Vec::new();
    for (i, (file, id)) in files.iter().zip(hidden).enumerate() {
        let peek = covers.known(file).unwrap_or_else(|| {
            unknown.push(i);
            Peek { title: stem(&file.name), ..Peek::default() }
        });
        let (rev, hash) = (file.rev.clone(), file.content_hash.clone());
        books.push(CloudBook { id, hash, size: file.size, rev, ..noted(&file.name, peek) });
    }
    tell(&books);
    for i in unknown {
        let peek = covers.fetch(&client, &files[i])?;
        let old = &books[i];
        books[i] =
            CloudBook { id: old.id.clone(), hash: old.hash.clone(), size: old.size, rev: old.rev.clone(), ..noted(&files[i].name, peek) };
        tell(&books);
    }
    Ok(books)
}

impl Cloud {
    /// Looks for books in Dropbox and in the books folder anew.
    pub fn look(&mut self, cx: &mut Context<Self>) {
        self.look_into(true, cx);
    }

    pub(super) fn look_folder(&mut self, cx: &mut Context<Self>) {
        self.look_into(false, cx);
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
        let old = self.lists.asked.is_none_or(|asked| asked.elapsed() >= OLD);
        self.look_into(old, cx);
    }

    fn look_into(&mut self, dropbox: bool, cx: &mut Context<Self>) {
        // Invented books lie nowhere.
        if !self.has_partner(cx) || self.is_played(cx) && self.model.read(cx).example() {
            return;
        }
        if self.lists.looking.is_some() {
            self.lists.again = Some(dropbox || self.lists.again.unwrap_or(false));
            return;
        }
        let library = self.model.read(cx).library();
        let folder = start::books_folder_of(prefs(cx), library.folder());
        let door = (dropbox && self.account == Account::In && !self.is_played(cx)).then(|| self.way(cx));
        let asks_dropbox = door.is_some();
        if asks_dropbox {
            (self.lists.asked, self.lists.waits) = (Some(Instant::now()), false);
        }
        let (bell, found) = (Bell::default(), Arc::new(Mutex::new(Found::default())));
        let (rings, target, of) = (bell.clone(), found.clone(), library.clone());
        let done = aside("books elsewhere", move || {
            let covers = Covers::new(&of.folder().join("cloud"));
            let mut told = Instant::now();
            let mut tell = |put: &dyn Fn(&mut Found), at_once: bool| {
                put(&mut lock(&target));
                if at_once || told.elapsed() >= STEP {
                    told = Instant::now();
                    rings.ring();
                }
            };
            // A folder that is still being read says nothing about a book that is missing in it: only new ones are told.
            let folder = in_folder(&folder, &covers, &mut |_| ());
            tell(&|found| found.folder.clone_from(&folder), true);
            let Some(door) = door else { return };
            let mut first = true;
            let books = in_dropbox(&door, &of, &covers, &mut |books| {
                tell(&|found| found.dropbox = Some(books.to_vec()), std::mem::take(&mut first));
            });
            match books {
                Ok(books) => tell(&|found| found.dropbox = Some(books.clone()), true),
                Err(error) => tell(&|found| found.trouble = Some(error.clone()), true),
            }
        });
        self.lists.looking = Some(cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let mut done = Box::pin(done);
            loop {
                let over = super::rounds::first(&mut done, bell.rung()).await;
                let now = lock(&found).clone();
                let told = this.update(cx, |this, cx| library.is(&this.model.read(cx).library()) && this.found(now, cx));
                match (over, told) {
                    (true, Ok(true)) => break,
                    (false, Ok(true)) => {}
                    _ => return,
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.lists.looking = None;
                if let Some(dropbox) = this.lists.again.take() {
                    this.look_into(dropbox, cx);
                }
            });
        }));
    }

    /// Shows what was found so far.
    fn found(&mut self, found: Found, cx: &mut Context<Self>) -> bool {
        let mut asked = Vec::new();
        if let Some(folder) = found.folder {
            self.lists.folder = folder;
            asked.push(Away::Folder);
        }
        if let Some(dropbox) = found.dropbox {
            self.lists.dropbox = dropbox;
            asked.push(Away::Dropbox);
        }
        if let Some(error) = found.trouble {
            // The next round says what is wrong; the list comes after one that goes well. But whoever has just written the name of a folder
            // shall hear of it, also when rounds do not come by themselves.
            eprintln!("no list of the books in Dropbox: {error}");
            self.lists.waits = true;
            let is_missing = error.contains(dropbox::NO_FOLDER) && !self.rounds.making && self.kept.root != prefs(cx).cloud.root;
            let why = Some(words::sentence(&[error]).0).filter(|why| is_missing && self.trouble.as_ref() != Some(why));
            if let Some(why) = why {
                self.write(why.clone(), cx);
                self.trouble = Some(why);
                cx.notify();
            }
        }
        // The folder comes first: what lies in both is taken from there.
        let all: Vec<CloudBook> = self.lists.folder.iter().chain(&self.lists.dropbox).cloned().collect();
        self.model.update(cx, |model, cx| model.lie(all, &asked, cx));
        true
    }
}
