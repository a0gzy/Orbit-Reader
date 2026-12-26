//! The invented library, for people without books and for trials: `--fill <folder>` makes one too. Its texts, its covers and how far
//! everything is read are inside of the program.
//!
//! The hours of reading are invented as well. They are not written down: `invented.json` holds the books and how far they are read, and
//! the program makes the same diary from it at every start, always up to this hour.
mod epub;
mod example;
mod prose;

use super::{
    clock,
    index::{self, Counted, Index},
    keeper,
    store::{CloudBook, Plan, Settings},
    texts::Texts,
};
use crate::{book::Place, disk};
use orbit_core::{
    catalog::Edits,
    history::History,
    marks::Marks,
    progress::{Progress, Snapshot},
    shelf::Shelf,
    statistics::ByBook,
    trouble::{Code, Trouble},
};
use std::{collections::BTreeMap, fs, path::Path, sync::Mutex, time::Duration};

/// Makes the invented library in a folder that is not there yet: whole or not at all. When the program ends in the middle, what was made
/// until then lies under another name and is begun anew the next time.
pub fn make(folder: &Path) -> Result<(), Trouble> {
    let beside = folder.with_extension("new");
    if beside.exists() {
        fs::remove_dir_all(&beside).map_err(not_made)?;
    }
    fill(&beside)?;
    // Whoever looks into new files, as a scanner for viruses does, holds the folder for a moment.
    let moved = (0..40).find_map(|_| fs::rename(&beside, folder).map_err(|_| std::thread::sleep(Duration::from_millis(50))).ok());
    moved.ok_or(Code::SaveLibrary.into())
}

/// The disk does not take it.
fn not_made(error: std::io::Error) -> Trouble {
    Trouble::new(Code::SaveLibrary).because(error)
}

/// Fills a folder with the invented library and says in numbers what is in it now. One that is filled already gets what is new, and keeps
/// what was read and marked in it.
pub fn fill(folder: &Path) -> Result<String, Trouble> {
    fs::create_dir_all(folder).map_err(not_made)?;
    finish(folder, example::collect(folder)?)
}

/// Writes an invented book that the example shows as lying in Dropbox and puts it on the shelf; its id. Nobody has to download it.
pub fn invent(book: &CloudBook, shelf: &Mutex<Shelf>, folder: &Path) -> Result<String, Trouble> {
    let cover = book.cover.as_ref().and_then(|cover| fs::read(folder.join("cloud").join(cover)).ok());
    let bytes = example::one(book, cover)?;
    keeper::with(shelf, |shelf| shelf.add(&book.file, &bytes)).map(|entry| entry.id)
}

/// What is known about the books after their files are on the shelf.
struct Filled {
    shelf: Shelf,
    /// Places and bookmarks.
    places: Vec<Progress>,
    edits: BTreeMap<String, Edits>,
    /// Name of the file in Dropbox by book id.
    names: Vec<(String, String)>,
    cloud: Vec<CloudBook>,
}

fn finish(folder: &Path, filled: Filled) -> Result<String, Trouble> {
    let Filled { mut shelf, places, edits, names, cloud } = filled;
    for (id, name) in names {
        shelf.set_dropbox_name(&id, &name)?;
    }
    let sent = Snapshot { version: 1, progress: places, statistics: ByBook::new(), edits, history: History::new(), marks: Marks::new(), stat_links: BTreeMap::new() };
    shelf.merge(sent)?;

    let mut index: Index = disk::read(&folder.join("index.json")).unwrap_or_default();
    let mut read: Vec<(u64, Plan)> = Vec::new();
    for entry in shelf.books() {
        let texts = Texts::new(folder, &entry.id);
        if !index.get(&entry.id).is_some_and(|counted| counted.fits(entry)) {
            index.insert(entry.id.clone(), Counted::of(&texts, entry));
        }
        let counted = index.get_mut(&entry.id).ok_or("not counted")?;
        let Some(place) = shelf.progress(&entry.id) else { continue };
        for &(chapter, offset) in &place.bookmarks {
            let place = Place { chapter, offset };
            if counted.beginning(place).is_none() {
                counted.marks.push((chapter, offset, index::beginning(&texts, place)));
            }
        }
        let words = counted.words.iter().sum();
        if place.percent > 0. {
            read.push((place.read_at(), Plan { id: entry.id.clone(), words, percent: place.percent }));
        }
    }
    read.sort_by_key(|(at, _)| *at);
    if let Some((_, plan)) = read.last() {
        shelf.opened(&plan.id)?;
    }
    let plans: Vec<Plan> = read.into_iter().map(|(_, plan)| plan).collect();
    let settings = Settings { synced_at: clock::unix(), ..disk::read(&folder.join("settings.json")).unwrap_or_default() };

    disk::write_json(&folder.join("index.json"), &index)?;
    disk::write_json(&folder.join("cloud.json"), &cloud)?;
    disk::write_json(&folder.join("invented.json"), &plans)?;
    disk::write_json(&folder.join("settings.json"), &settings)?;
    let words: usize = plans.iter().map(|plan| (plan.words as f32 * plan.percent) as usize).sum();
    Ok(format!(
        "{} books here, {} in the cloud, {} of them read or begun, {words} words read",
        shelf.books().len(),
        cloud.len(),
        plans.len()
    ))
}

/// The beginning of the paragraph next to a share of the text, in characters.
fn paragraph_at(text: &str, share: f32) -> usize {
    let mut starts = vec![0];
    let mut before = ' ';
    for (i, c) in text.chars().enumerate() {
        if before == '\n' && c != '\n' {
            starts.push(i);
        }
        before = c;
    }
    let wanted = text.chars().count() as f32 * share;
    starts.into_iter().min_by(|&a, &b| (a as f32 - wanted).abs().total_cmp(&(b as f32 - wanted).abs())).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_invented_library_is_whole_or_not_there() {
        let folder = std::env::temp_dir().join(format!("orbit-example-{}", std::process::id()));
        // What a program left that ended in the middle.
        let beside = folder.with_extension("new");
        fs::create_dir_all(beside.join("books/half")).unwrap();
        make(&folder).unwrap();
        let shelf = Shelf::open(&folder, "desktop").unwrap();
        assert!(!beside.exists() && shelf.books().len() == 9 && shelf.books().iter().all(|book| book.cover.is_some()));
        let cloud: Vec<CloudBook> = disk::read(&folder.join("cloud.json")).unwrap();
        assert!(cloud.len() == 1 && cloud[0].cover.as_ref().is_some_and(|cover| folder.join("cloud").join(cover).is_file()));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn places_stand_at_the_beginning_of_a_paragraph() {
        let text = "Title\n\nOne two three.\n\nFour five six seven.";
        assert_eq!((paragraph_at(text, 0.), paragraph_at(text, 0.3), paragraph_at(text, 0.4), paragraph_at(text, 1.)), (0, 7, 23, 23));
        assert_eq!(paragraph_at("", 0.5), 0);
    }
}
