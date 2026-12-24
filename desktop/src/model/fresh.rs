//! What lies on the disk after somebody else has written there: a round of the exchange, another copy of a book. It is read off the main
//! thread and taken over by `Desk::refresh`.
use super::{ledger::Device, store::Settings, texts::Texts};
use crate::book::Place;
use orbit_core::{
    catalog::{Card, Edits},
    history::History,
    progress::Progress,
    shelf::Shelf,
    statistics::ByBook,
};
use std::path::{Path, PathBuf};

/// A book on the shelf.
pub struct Known {
    pub card: Card,
    pub edits: Edits,
    pub place: Option<Progress>,
}

/// A book that left hours of reading behind and is not here.
pub struct Stranger {
    pub id: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub cover: Option<PathBuf>,
    pub percent: f32,
}

impl Stranger {
    pub fn of(folder: &Path, shelf: &Shelf, id: &str) -> Self {
        let (entry, record) = (shelf.book(id).ok(), shelf.last_record(id));
        let edits = entry.map(|entry| &entry.edits).or_else(|| shelf.foreign_edits(id));
        let title =
            edits.and_then(|edits| edits.title.clone()).or_else(|| Some(entry?.title.clone())).or_else(|| Some(record?.title.clone()));
        Self {
            id: id.to_owned(),
            title: title.filter(|title| !title.trim().is_empty()),
            author: edits.and_then(|edits| edits.author.clone()).or_else(|| Some(entry?.author.clone())),
            cover: entry.and_then(|entry| Some(Texts::new(folder, id).picture_file(entry.cover.as_ref()?))),
            percent: record.map_or(0., |record| record.percent * 100.),
        }
    }
}

pub struct Fresh {
    /// The number of the last change of the window that is in it, see `Keeper::sent`.
    pub written: u64,
    /// This computer in the exchange.
    pub device: String,
    pub books: Vec<Known>,
    pub history: History,
    pub totals: ByBook,
    pub strangers: Vec<Stranger>,
}

impl Fresh {
    pub fn of(folder: &Path, shelf: &Shelf, written: u64) -> Self {
        let books: Vec<Known> = shelf
            .cards()
            .into_iter()
            .map(|card| Known {
                edits: shelf.book(&card.id).map(|entry| entry.edits.clone()).unwrap_or_default(),
                place: shelf.progress(&card.id).cloned(),
                card,
            })
            .collect();
        let totals = shelf.all_statistics();
        let here = |id: &str| books.iter().any(|book| book.card.id == id);
        let strangers = totals.keys().filter(|id| !here(id)).map(|id| Stranger::of(folder, shelf, id)).collect();
        Self { written, device: shelf.device().to_owned(), history: shelf.history().clone(), books, totals, strangers }
    }
}

pub fn place_of(record: &Progress) -> Place {
    Place { chapter: record.chapter, offset: record.offset }
}

/// What kind of thing a device is that a place came from. Moon+ Reader is told by its file in Dropbox, and the core notes such a place as
/// its own: whoever uses it reads on a tablet.
pub fn kind_of(device: &str, own: &str, settings: &Settings) -> Device {
    if device == own {
        return Device::Tablet;
    }
    super::ledger::kind(device, own, &settings.devices)
}
