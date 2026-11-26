//! Read-only check of a Windows library against this build of the core.
//!
//! `cargo run -p orbit-core --example library_check -- <state.json>`
//!
//! Every book whose source file still exists is parsed again and compared with
//! what the library stores: the text revision, the chapters and the table of
//! contents must be identical, otherwise saved positions would move. Nothing
//! is written anywhere.
use orbit_core::books::{self, Book};
use std::{fs, path::Path};

fn main() {
    let path = std::env::args().nth(1).expect("path to state.json");
    let state: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).expect("state.json is readable"))
            .expect("state.json is JSON");
    let stored: Vec<Book> =
        serde_json::from_value(state["books"].clone()).expect("books in the known format");
    let mut failed = 0;
    for old in &stored {
        let revision = orbit_core::text_revision(old);
        let saved = state["progress"][&old.id]["text_revision"].as_str();
        let position = match saved {
            Some(saved) if saved == revision => "saved position fits",
            Some(_) => "SAVED POSITION HAS ANOTHER REVISION",
            None => "no saved position",
        };
        let Some(source) = old.source.as_deref().filter(|s| Path::new(s).is_file()) else {
            println!("SKIP  {} | no source file | {position}", old.title);
            continue;
        };
        let name = old
            .filename
            .clone()
            .or_else(|| Some(Path::new(source).file_name()?.to_str()?.to_owned()))
            .unwrap_or_default();
        let new = match books::source_bytes(Path::new(source))
            .and_then(|bytes| books::import_bytes(Path::new(source), &name, &bytes))
        {
            Ok(new) => new,
            Err(error) => {
                failed += 1;
                println!("FAIL  {} | cannot parse: {error}", old.title);
                continue;
            }
        };
        let same_text = orbit_core::text_revision(&new) == revision;
        let same_structure = serde_json::to_vec(&(&new.chapters, &new.toc, &new.moon_chapters))
            .unwrap()
            == serde_json::to_vec(&(&old.chapters, &old.toc, &old.moon_chapters)).unwrap();
        let verdict = if new.id != old.id {
            "SKIP  (source file changed since import)"
        } else if old.parser != books::PARSER {
            "SKIP  (imported by an older parser)"
        } else if same_text && same_structure {
            "OK   "
        } else {
            failed += 1;
            "FAIL "
        };
        println!(
            "{verdict} {} | {} chapters, {} chars | text {} | structure {} | {position}",
            old.title,
            new.chapters.len(),
            new.chapters.iter().map(|c| c.text.chars().count()).sum::<usize>(),
            if same_text { "same" } else { "DIFFERENT" },
            if same_structure { "same" } else { "DIFFERENT" },
        );
    }
    println!("{} books, {failed} failed", stored.len());
    if failed > 0 {
        std::process::exit(1);
    }
}
