//! `--moon-check <report.txt> [--cloud] [chapter@split#offset:percent ...]`
//!
//! Read-only report on how Moon+ Reader positions map onto the saved library.
//! Nothing is written to the library or to Dropbox.
use crate::{dropbox::Dropbox, moon, text_revision, ReadingState, Store};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

fn snippet(book: &crate::books::Book, chapter: usize, offset: usize) -> String {
    book.chapters.get(chapter).map_or_else(String::new, |c| {
        c.text
            .chars()
            .skip(offset)
            .take(90)
            .map(|ch| if ch == '\n' { '/' } else { ch })
            .collect()
    })
}

fn describe(
    report: &mut String,
    book: &crate::books::Book,
    version: &moon::BookVersion,
    position: &moon::Position,
) {
    match moon::locate(version, position) {
        Ok(found) => {
            let mut sent = version.clone();
            sent.spacing = Some(found.spacing);
            let _ = writeln!(
                report,
                "  {} -> chapter {} offset {} ({:?}, decisive={}) | back: {:?}\n    title: {}\n    text:  {}",
                position.raw,
                found.chapter,
                found.offset,
                found.spacing,
                found.decisive,
                moon::encode(&sent, found.chapter, found.offset),
                book.chapters[found.chapter].title,
                snippet(book, found.chapter, found.offset),
            );
        }
        Err(error) => {
            let _ = writeln!(report, "  {} -> ERROR {error}", position.raw);
        }
    }
}

pub fn run(state: &Path, out: &Path, cloud: bool, samples: &[String]) -> Result<(), String> {
    let mut store: Store =
        serde_json::from_slice(&fs::read(state).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if let Ok(bytes) = fs::read(state.with_file_name("reading.json")) {
        if let Ok(reading) = serde_json::from_slice::<ReadingState>(&bytes) {
            reading.restore(&mut store);
        }
    }
    let mut report = String::new();
    // Same in-memory upgrade the app performs at start; nothing is saved here.
    for note in crate::upgrade_library(&mut store) {
        let _ = writeln!(report, "UPGRADE {note}");
    }
    let mut names = BTreeMap::new();
    for book in store.books.iter().filter(|b| b.format == "EPUB") {
        let link = store.moon_links.get(&book.id);
        let version =
            moon::BookVersion::new(book, text_revision(book), link.map(|link| link.spacing));
        let _ = writeln!(
            report,
            "BOOK {} | chapters {} | moon toc entries {} | file {:?} | link {:?}",
            book.title,
            book.chapters.len(),
            book.moon_chapters.len(),
            book.filename,
            link,
        );
        if let Some(p) = store.progress.get(&book.id) {
            let _ = writeln!(
                report,
                "  local: chapter {} offset {} -> moon {:?}\n    text:  {}",
                p.chapter,
                p.offset,
                moon::encode(&version, p.chapter, p.offset),
                snippet(book, p.chapter, p.offset),
            );
        }
        for raw in samples {
            match moon::Position::parse(&format!("check*{raw}")) {
                Some(position) => describe(&mut report, book, &version, &position),
                None => {
                    let _ = writeln!(report, "  {raw} -> not a position");
                }
            }
        }
        let name = store
            .dropbox_names
            .get(&book.id)
            .cloned()
            .or_else(|| book.filename.clone());
        if let Some(name) = name {
            names.insert(name.to_lowercase(), version);
        }
    }
    if cloud && store.settings.dropbox.enabled {
        let _ = writeln!(report, "CLOUD");
        let client = Dropbox::connect(&store.settings.dropbox)?;
        for found in client.moon_positions(&names, &BTreeMap::new())? {
            let Some(book) = store.books.iter().find(|b| b.id == found.book_id) else {
                continue;
            };
            let _ = writeln!(
                report,
                " {} | rev {} | modified {} | device {:?}",
                book.title,
                found.revision,
                found.modified,
                found.position.as_ref().map(|p| p.device.as_str()),
            );
            if let Err(error) = &found.target {
                let _ = writeln!(report, "  target: ERROR {error}");
            }
            let version = names.values().find(|v| v.id == book.id);
            if let (Some(position), Some(version)) = (&found.position, version) {
                describe(&mut report, book, version, position);
            }
        }
    }
    fs::write(out, report).map_err(|e| e.to_string())
}
