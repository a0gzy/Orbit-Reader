//! A reader-approved replacement, from a local file or from Dropbox.
//! Keep the exact parsed bytes until confirmation. Network calls never hold the shelf.
use crate::{
    books::{self, Book},
    dropbox::Dropbox,
    partner::{self, File, Kind, Partner},
    shelf::{Entry, Shelf},
    trouble::{Code, Trouble},
};
use std::{path::Path, sync::{Mutex, MutexGuard}};

pub struct Replacement {
    id: String,
    expected: String,
    remote: Option<File>,
    bytes: Vec<u8>,
    book: Book,
    changed: bool,
    publish: bool,
}

fn lock(shelf: &Mutex<Shelf>) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(|e| e.into_inner())
}

fn conflict() -> Trouble {
    Kind::Dropbox.trouble(Code::Changed)
}

impl Replacement {
    pub fn title(&self) -> &str { &self.book.title }
    pub fn size(&self) -> u64 { self.book.size }
    pub fn text_changed(&self) -> bool { self.changed }
    pub fn publishes(&self) -> bool { self.publish }
    pub fn id(&self) -> &str { &self.id }

    /// Without a selected file, preview the current Dropbox copy. A matching name is
    /// only a suggestion: installation always requires the reader's confirmation.
    pub fn prepare(
        shelf: &Mutex<Shelf>, id: &str, client: Option<&Dropbox>, selected: Option<(&str, Vec<u8>)>,
    ) -> Result<Self, Trouble> {
        Self::preview(shelf, id, client, selected, None, &mut |_, _| true)
    }

    /// An approval in the list applies only to the local copy and Dropbox revision shown there.
    pub fn prepare_offer(
        shelf: &Mutex<Shelf>, id: &str, client: &Dropbox, local: &str, offered: &File,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Result<Self, Trouble> {
        Self::preview(shelf, id, Some(client), None, Some((local, offered)), progress)
    }

    fn preview(
        shelf: &Mutex<Shelf>, id: &str, client: Option<&Dropbox>, selected: Option<(&str, Vec<u8>)>,
        offer: Option<(&str, &File)>, progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Result<Self, Trouble> {
        let old = lock(shelf).book(id)?.clone();
        let files = client.map(Partner::books).transpose()?.unwrap_or_default();
        let remote = lock(shelf).dropbox_file(id, &files).cloned();
        if let Some((local, offered)) = offer {
            if old.hidden || old.file_id() != local || remote.as_ref() != Some(offered) {
                return Err(conflict());
            }
        }
        let (filename, bytes) = match selected {
            Some((name, bytes)) => (name.to_owned(), bytes),
            None => {
                let file = remote.as_ref().ok_or_else(|| Kind::Dropbox.trouble(Code::Vanished))?;
                let bytes = partner::download(client.ok_or(Code::NoFile)?, file, progress)?;
                (file.name.clone(), bytes)
            }
        };
        if !crate::cloud::is_book(&filename) {
            return Err(Code::Unreadable.into());
        }
        let mut book = books::import_bytes(Path::new(&filename), &filename, &bytes)?;
        if let Some(remote) = &remote {
            if Path::new(&remote.name).extension().and_then(|s| s.to_str()).map(str::to_ascii_lowercase)
                != Path::new(&filename).extension().and_then(|s| s.to_str()).map(str::to_ascii_lowercase) {
                return Err(Code::Unreadable.into());
            }
            book.filename = Some(remote.name.clone());
        }
        lock(shelf).check_edition(id, old.file_id(), &book)?;
        let publish = remote.as_ref().is_some_and(|file| file.contents.dropbox != book.dropbox_hash);
        if publish && (offer.is_some() || !remote.as_ref().is_some_and(|file| file.contents.is(&old.contents()))) {
            // A stale device must first fetch the other device's update.
            return Err(conflict());
        }
        let changed = crate::text_revision(&book) != old.text_revision;
        Ok(Self {
            id: id.into(), expected: old.file_id().into(), remote, bytes, book, changed, publish,
        })
    }

    /// A lost reply can be retried by selecting the same file: when its bytes are
    /// already there the next preview skips the upload and finishes the link.
    pub fn confirm(self, shelf: &Mutex<Shelf>, client: Option<&Dropbox>) -> Result<Entry, Trouble> {
        let Self { id, expected, remote, bytes, book, publish, .. } = self;
        lock(shelf).check_edition(&id, &expected, &book)?;
        let mut adopt = None;
        if let Some(file) = &remote {
            let client = client.ok_or_else(conflict)?;
            // Both identities must come from the same catalogue revision.
            let (links, _) = client.editions()?;
            let local = links.get(&id);
            if let Some(owner) = links.get(&book.id).filter(|owner| *owner != &id) {
                // A download can follow an existing link. Never take that link
                // away from another book or publish over its file.
                if publish || local.is_some_and(|known| known != owner) || links.get(owner) != Some(owner) {
                    return Err(Code::EditionConflict.into());
                }
                adopt = Some(owner.clone());
            } else if local.is_some_and(|owner| owner != &id) {
                return Err(Code::EditionConflict.into());
            }
            if publish {
                client.replace_book(file, bytes.clone())?;
            }
            let current = client.books()?.into_iter().find(|f| f.key == file.key).ok_or_else(conflict)?;
            if current.contents.dropbox != book.dropbox_hash || (!publish && current.version != file.version) {
                return Err(conflict());
            }
            if adopt.is_none() && book.id != expected {
                client.link_edition(&id, &book.id)?;
            }
        }
        let mut shelf = lock(shelf);
        shelf.check_edition(&id, &expected, &book)?;
        let old = shelf.book(&id)?.clone();
        if let Some(owner) = adopt {
            return shelf.adopt_edition(&old, &owner, &book, &bytes);
        }
        if book.id != expected {
            shelf.install(&old, &book, &bytes)?;
        }
        if let Some(file) = remote {
            shelf.set_dropbox_name(&id, &file.name)?;
        }
        shelf.book(&id).cloned()
    }
}
