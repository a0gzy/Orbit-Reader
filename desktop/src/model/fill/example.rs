//! The invented library of `orbit_core::sample` as real EPUB files, added like any other book.
use super::{
    Filled,
    epub::{self, Epub},
    paragraph_at,
    prose::{Prose, Writer},
};
use crate::model::{clock, store::CloudBook, texts::Texts};
use orbit_core::{catalog::Edits, progress::Progress, sample, shelf::Shelf, trouble::Trouble};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::Path,
};

/// The drawn covers, by the names that the core gives them.
const COVERS: [(&str, &[u8]); 10] = [
    ("chas", include_bytes!("../../../text/example/covers/chas.png")),
    ("gor", include_bytes!("../../../text/example/covers/gor.png")),
    ("kom", include_bytes!("../../../text/example/covers/kom.png")),
    ("mayak", include_bytes!("../../../text/example/covers/mayak.png")),
    ("pis", include_bytes!("../../../text/example/covers/pis.png")),
    ("sad", include_bytes!("../../../text/example/covers/sad.png")),
    ("sol", include_bytes!("../../../text/example/covers/sol.png")),
    ("toch", include_bytes!("../../../text/example/covers/toch.png")),
    ("tram", include_bytes!("../../../text/example/covers/tram.png")),
    ("zve", include_bytes!("../../../text/example/covers/zve.png")),
];

fn cover(name: &str) -> Option<Vec<u8>> {
    COVERS.iter().find(|(known, _)| *known == name).map(|(_, picture)| picture.to_vec())
}

#[derive(Deserialize)]
struct Example {
    /// "Chapter {n}. {title}"
    chapter: String,
    books: HashMap<String, About>,
    cloud: Vec<CloudBook>,
}

/// What the core does not say about its books.
#[derive(Deserialize)]
struct About {
    cast: HashMap<String, String>,
    tags: Vec<String>,
    favorite: bool,
    stars: u8,
    description: String,
    #[serde(default)]
    parts: Vec<(usize, String)>,
    /// Paragraphs a chapter begins with, by its number.
    #[serde(default)]
    fixed: HashMap<usize, Vec<String>>,
    own: Vec<String>,
}

fn write_book(book: &sample::Book, about: &About, example: &Example, prose: &Prose, cover: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut writer = Writer::new(prose, &about.own, &about.cast, book.id);
    let chapters = book.chapters.iter().enumerate().map(|(i, chapter)| {
        let title = example.chapter.replace("{n}", &(i + 1).to_string()).replace("{title}", &chapter.title);
        // The heading is part of the text and has its words too.
        let length = chapter.words.saturating_sub(title.split_whitespace().count());
        (title, writer.chapter(length, about.fixed.get(&(i + 1)).map_or(&[], Vec::as_slice)))
    });
    let file = Epub {
        title: book.title.into(),
        author: book.author.into(),
        series: (!book.series.is_empty()).then(|| (book.series.into(), book.number.into())),
        description: about.description.clone(),
        tags: about.tags.clone(),
        cover,
        parts: about.parts.iter().map(|(chapter, title)| (chapter - 1, title.clone())).collect(),
        chapters: chapters.collect(),
    };
    epub::write(&file).map_err(|e| format!("{}: {e}", book.id))
}

fn written() -> Result<(Example, Prose), String> {
    let example = serde_json::from_str(include_str!("../../../text/example/books.json")).map_err(|e| e.to_string())?;
    let prose = serde_json::from_str(include_str!("../../../text/example/prose.json")).map_err(|e| e.to_string())?;
    Ok((example, prose))
}

/// The file of one that is told about as lying in Dropbox: chapters and people are those of another book, of the same series if there is one.
pub fn one(book: &CloudBook, cover: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    let (example, prose) = written()?;
    let library = sample::library();
    let same = library.iter().find(|like| !like.series.is_empty() && Some(like.series) == book.series.as_deref());
    let like = same.or(library.first()).ok_or("no invented books")?;
    let about = example.books.get(like.id).ok_or("nothing is written about it")?;
    let mut writer = Writer::new(&prose, &[], &about.cast, &book.file);
    let chapters = like.chapters.iter().enumerate().map(|(i, chapter)| {
        let title = example.chapter.replace("{n}", &(i + 1).to_string()).replace("{title}", &chapter.title);
        let length = chapter.words.saturating_sub(title.split_whitespace().count());
        (title, writer.chapter(length, &[]))
    });
    let file = Epub {
        title: book.title.clone(),
        author: book.author.clone(),
        series: book.series.clone().map(|series| (series, book.number.map(|number| number.to_string()).unwrap_or_default())),
        description: book.description.clone(),
        tags: about.tags.clone(),
        cover,
        parts: Vec::new(),
        chapters: chapters.collect(),
    };
    epub::write(&file).map_err(|e| format!("{}: {e}", book.file))
}

pub fn collect(folder: &Path) -> Result<Filled, Trouble> {
    let (example, prose) = written()?;
    let mut shelf = Shelf::open(folder, "desktop")?;
    let (mut places, mut edits, mut names) = (Vec::new(), BTreeMap::new(), Vec::new());
    let library = sample::library();

    for (i, book) in library.iter().enumerate() {
        let about = example.books.get(book.id).ok_or_else(|| format!("nothing is written about {}", book.id))?;
        let bytes = write_book(book, about, &example, &prose, cover(book.cover))?;
        let file = format!("{}.epub", book.id);
        let entry = shelf.add(&file, &bytes)?;
        // An older version of the same invented book: its text was changed since the folder was filled.
        let old: Vec<String> = shelf
            .books()
            .iter()
            .filter(|old| old.filename.as_ref() == Some(&file) && old.id != entry.id)
            .map(|old| old.id.clone())
            .collect();
        for old in old {
            shelf.remove(&old)?;
        }
        let texts = Texts::new(folder, &entry.id);
        let (chapter, within) = book.place();
        let offset = if book.percent >= 1. { entry.chapters[chapter].length } else { paragraph_at(&texts.chapter(chapter)?.text, within) };
        let mut marks = Vec::new();
        for (at, marked) in book.chapters.iter().enumerate() {
            for mark in 0..marked.marks {
                // In the chapter that is read now they lie behind the reader.
                let share = (mark + 1) as f32 / (marked.marks + 1) as f32 * if at == chapter && book.percent < 1. { within } else { 0.8 };
                marks.push((at, paragraph_at(&texts.chapter(at)?.text, share)));
            }
        }
        if book.percent > 0. {
            places.push(Progress {
                book_id: entry.id.clone(),
                title: entry.title.clone(),
                chapter,
                offset,
                percent: entry.fraction(chapter, offset),
                // Only the order counts: the days come with the invented hours of reading.
                updated_at: clock::unix() - (library.len() - i) as u64 * 60,
                device: "tablet-example".into(),
                bookmarks: marks,
                moon_raw: None,
                text_revision: Some(entry.text_revision.clone()),
                timed: true,
            });
        }
        if about.favorite || about.stars > 0 {
            edits.insert(entry.id.clone(), Edits { favorite: about.favorite, rating: about.stars, updated_at: 1, ..Edits::default() });
        }
        names.push((entry.id, file));
    }
    let clouds = folder.join("cloud");
    fs::create_dir_all(&clouds).map_err(|e| e.to_string())?;
    let mut cloud = example.cloud;
    for book in &mut cloud {
        match book.cover.as_ref().and_then(|name| Some((name, cover(name.trim_end_matches(".png"))?))) {
            Some((name, picture)) => fs::write(clouds.join(name), picture).map_err(|e| e.to_string())?,
            None => book.cover = None,
        }
    }
    Ok(Filled { shelf, places, edits, names, cloud })
}
