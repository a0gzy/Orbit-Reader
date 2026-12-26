//! A confirmed download whose Dropbox identity predates this device's copy.
use super::{move_patiently, remove_patiently, unpack, write_json, Book, Code, Entry, Moved, Reading, Shelf, Trouble};
use crate::{marks, progress, shelf::{checked_id, read_json}};
use std::{collections::BTreeMap, fs, path::Path};

const JOURNAL: &str = "edition-move.json";

impl Moved {
    /// Illustrations, captions and end credits can change. Require almost all
    /// prose in both books to match, in the same chapters, independently of names.
    fn same_story(&self) -> bool {
        if self.old.len() != self.new.len() {
            return false;
        }
        const MIN_MATCHING_CHARS: usize = 200;
        const MIN_PERCENT: usize = 95;
        const MAX_INSERTED_LINES: usize = 7;
        let (mut common, mut total) = (0, 0);
        for (old, new) in self.old.iter().zip(&self.new) {
            if old == new {
                let count = old.chars().filter(|c| !c.is_whitespace() && *c != '\u{fffc}').count();
                common += count;
                total += count;
                continue;
            }
            let lines = |text: &str| {
                text.lines().map(|line| line.chars().filter(|c| !c.is_whitespace() && *c != '\u{fffc}').collect::<String>())
                    .filter(|line| !line.is_empty()).collect::<Vec<_>>()
            };
            let (before, after) = (lines(old), lines(new));
            let length = |lines: &[String]| lines.iter().map(|s| s.chars().count()).sum::<usize>();
            total += length(&before).max(length(&after));
            let mut remaining = after.as_slice();
            for line in &before {
                if let Some(index) = remaining.iter().take(MAX_INSERTED_LINES + 1).position(|s| s == line) {
                    common += line.chars().count();
                    remaining = &remaining[index + 1..];
                }
            }
        }
        common >= MIN_MATCHING_CHARS && common * 100 >= total * MIN_PERCENT
    }
}

impl Shelf {
    pub(crate) fn adopt_edition(&mut self, old: &Entry, owner: &str, book: &Book, bytes: &[u8]) -> Result<Entry, Trouble> {
        let from = &old.id;
        let name = book.filename.as_ref().ok_or(Code::EditionConflict)?;
        let folded = name.to_lowercase();
        let matches = |entry: &&Entry| !entry.hidden && self.dropbox_name(&entry.id).is_some_and(|known| known.to_lowercase() == folded);
        // Only a standalone copy may join an existing lineage. A hidden or
        // previously linked card is still somebody's book.
        if old.hidden || !old.editions.is_empty() || old.missing != 0
            || self.identity(owner).is_some() || self.book_dir(owner).exists()
            || self.reading.aliases.contains_key(from) || self.reading.aliases.values().any(|id| id == from)
            || self.reading.stat_links.contains_key(owner)
            || self.reading.stat_links.get(from).is_some_and(|to| to != owner)
            || self.books.values().filter(matches).map(|e| &e.id).ne([from])
        {
            return Err(Code::EditionConflict.into());
        }
        let moved = Moved {
            old: (0..old.chapters.len()).map(|i| self.chapter(from, i).map(|c| c.text)).collect::<Result<_, _>>()?,
            new: book.chapters.iter().map(|c| c.text.clone()).collect(),
        };
        if old.text_revision != crate::text_revision(book) && !moved.same_story() {
            return Err(Code::EditionConflict.into());
        }

        let staging = self.staging(owner);
        let result = (|| {
            let mut entry = unpack(&staging, book, Some(bytes))?;
            entry.id = owner.to_owned();
            entry.editions.push(from.clone());
            if book.id != *from {
                entry.editions.push(book.id.clone());
            }
            entry.added_at = old.added_at;
            entry.meta = old.meta.clone().or(entry.meta);
            entry.edits = old.edits.clone();
            if let Some(known) = self.reading.foreign_edits.get(owner).filter(|other| other.beats(&entry.edits)) {
                entry.edits = known.clone();
            }
            write_json(&staging.join("book.json"), &entry)?;

            let mut next = self.reading.clone();
            let known = next.marks.get(from).and_then(|texts| texts.get(&old.text_revision)).cloned().unwrap_or_default();
            Self::transfer_places(&mut next, &entry, &moved, &known, self.progress(from).cloned());
            next.adopt(from, &entry, name);

            // Both folders exist across the atomic reading.json write. Its
            // alias alone decides which one survives an interrupted install.
            let journal = self.dir.join(JOURNAL);
            if journal.try_exists().map_err(|e| Trouble::new(Code::SaveBook).because(e))? {
                return Err(Code::SaveBook.into());
            }
            write_json(&journal, &(from, owner))?;
            let dest = self.book_dir(owner);
            if let Err(e) = move_patiently(&staging, &dest) {
                let _ = remove_patiently(&journal);
                return Err(Trouble::new(Code::SaveBook).because(e));
            }
            if let Err(e) = write_json(&self.dir.join("reading.json"), &next) {
                if retire(&dest).is_ok() {
                    let _ = remove_patiently(&journal);
                }
                return Err(e);
            }
            self.reading = next;
            self.books.remove(from);
            self.books.insert(owner.to_owned(), entry.clone());
            self.moon_refused.remove(from);
            if retire(&self.book_dir(from)).is_ok() {
                let _ = remove_patiently(&journal);
            }
            Ok(entry)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(staging);
        }
        result
    }
}

impl Reading {
    fn adopt(&mut self, from: &str, entry: &Entry, name: &str) {
        let id = &entry.id;
        if let Some(mut place) = self.moving.remove(id) {
            if let Some(at) = self.unsure.get(from) {
                place.updated_at = place.updated_at.max(*at);
            }
            if let Some(other) = self.progress.remove(id) {
                if other.text() == entry.text_revision && other.beats(&place) {
                    progress::archive(&mut self.archive, place);
                    place = other;
                } else {
                    progress::archive(&mut self.archive, other);
                }
            }
            place.bookmarks = marks::list(&self.marks, id, &entry.text_revision);
            self.progress.insert(id.clone(), place);
        } else if let Some(other) = self.progress.get_mut(id) {
            other.bookmarks = marks::list(&self.marks, id, other.text());
        }
        if let Some(old) = self.progress.remove(from) {
            progress::archive(&mut self.archive, old);
        }
        self.waits_no_more(from);
        if self.last_book.as_deref() == Some(from) {
            self.last_book = Some(id.clone());
        }
        self.foreign_edits.remove(from);
        self.foreign_edits.remove(id);
        self.aliases.insert(from.to_owned(), id.clone());
        self.stat_links.insert(from.to_owned(), id.clone());
        self.grouped_history.take();
        for key in [from, id] {
            self.moon_links.remove(key);
            self.moon_unreadable.remove(key);
            self.dropbox_files.remove(key);
            self.deferred.remove(key);
        }
        self.dropbox_names.remove(from);
        self.dropbox_names.insert(id.clone(), name.to_owned());
        self.hear_anew();
        self.dirty = true;
    }
}

fn retire(folder: &Path) -> Result<(), Trouble> {
    remove_patiently(&folder.join("book.json")).map_err(|e| Trouble::new(Code::SaveBook).because(e))?;
    let _ = fs::remove_dir_all(folder);
    Ok(())
}

pub(in crate::shelf) fn finish_adoption(dir: &Path, reading: &Reading, books: &mut BTreeMap<String, Entry>) -> Result<(), Trouble> {
    let journal = dir.join(JOURNAL);
    if !journal.try_exists().map_err(|e| Trouble::new(Code::Library).because(e))? {
        return Ok(());
    }
    let (from, to): (String, String) = read_json(&journal).map_err(|e| Trouble::new(Code::Library).because(e))?;
    checked_id(&from)?;
    checked_id(&to)?;
    let (keep, retired) = if reading.aliases.get(&from) == Some(&to) { (&to, &from) } else { (&from, &to) };
    // entries() skips unreadable files. A temporary lock must never decide
    // which copy survives, or lose the journal before the next start.
    let folder = dir.join("books").join(retired);
    if !books.contains_key(keep) {
        return Err(Code::Library.into());
    }
    if folder.join("book.json").try_exists().map_err(|e| Trouble::new(Code::Library).because(e))? {
        let old = books.get(&from).ok_or(Code::Library)?;
        let new = books.get(&to).ok_or(Code::Library)?;
        if from == to || !old.editions.is_empty() || new.editions.first() != Some(&from) {
            return Err(Code::EditionConflict.into());
        }
        retire(&folder)?;
        books.remove(retired);
    }
    remove_patiently(&journal).map_err(|e| Trouble::new(Code::SaveBook).because(e))
}
