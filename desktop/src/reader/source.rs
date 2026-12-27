//! Where the text of a book comes from: read off the main thread, kept while the book is open.
use super::{
    text::{Drawing, Source},
    vector,
};
use orbit_core::{books::TocEntry, shelf::StoredChapter};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

/// The chapters and pictures of one book: files on the shelf of the program, something in memory for the tests.
pub trait Store: Send + Sync {
    fn chapter(&self, index: usize) -> Result<StoredChapter, String>;
    /// Bytes of a picture file, as `StoredImage::file` names it.
    fn picture(&self, file: &str) -> Result<Vec<u8>, String>;
    fn scaled_picture(&self, file: &str, _edge: u32) -> Result<Vec<u8>, String> {
        self.picture(file)
    }
}

/// A book in memory.
#[cfg(test)]
#[derive(Default)]
pub struct Memory {
    pub chapters: Vec<StoredChapter>,
    pub pictures: HashMap<String, Vec<u8>>,
}

#[cfg(test)]
impl Store for Memory {
    fn chapter(&self, index: usize) -> Result<StoredChapter, String> {
        self.chapters.get(index).cloned().ok_or_else(|| "no such chapter".into())
    }

    fn picture(&self, file: &str) -> Result<Vec<u8>, String> {
        self.pictures.get(file).cloned().ok_or_else(|| "no such picture".into())
    }
}

/// The texts of the open book. A chapter that was read once stays: a long book is four megabytes of text, and the search
/// goes through all of it with every letter that is typed.
pub struct Texts {
    store: Arc<dyn Store>,
    toc: Arc<[TocEntry]>,
    chapters: Vec<OnceLock<Arc<Source>>>,
    sizes: Mutex<HashMap<String, (u32, u32)>>,
}

impl Texts {
    pub fn new(store: Arc<dyn Store>, chapters: usize, toc: Arc<[TocEntry]>) -> Self {
        Self { store, toc, chapters: (0..chapters).map(|_| OnceLock::new()).collect(), sizes: Default::default() }
    }

    pub fn len(&self) -> usize {
        self.chapters.len()
    }

    /// The chapter, from the disk the first time. One that cannot be read says so in its own text.
    pub fn chapter(&self, index: usize) -> Arc<Source> {
        let Some(slot) = self.chapters.get(index) else { return Default::default() };
        if let Some(known) = slot.get() {
            return known.clone();
        }
        let stored = match self.store.chapter(index) {
            Ok(stored) => stored,
            // It is not kept: whoever asks the next time may find it.
            Err(error) => {
                eprintln!("chapter {index}: {error}");
                return Default::default();
            }
        };
        slot.get_or_init(|| {
            let pictures = stored
                .images
                .iter()
                .map(|image| Drawing {
                    offset: image.offset,
                    size: self.size(&image.file),
                    file: image.file.clone(),
                    alt: image.alt.clone(),
                })
                .collect();
            let headings = self.toc.iter().filter(|t| t.chapter == index && !t.made).map(|t| (t.offset, t.title.clone())).collect();
            let StoredChapter { title, text, runs, links, typed, forms, .. } = stored;
            let goes_on = !self.begins(index, &title);
            Arc::new(Source { title, text, runs, links, typed, forms, pictures, headings, goes_on })
        })
        .clone()
    }

    /// Whether a chapter begins at the beginning of this file. Otherwise it only goes on there: the maker of the book cut a long one, or a scene
    /// has a section for itself. Its title is then one that nobody wrote, or that of the next chapter in the same file.
    pub fn begins(&self, index: usize, title: &str) -> bool {
        let named = || self.toc.iter().any(|entry| entry.chapter == index && entry.offset == 0 && !entry.made);
        // Notes are called "1" and "2", and stand under one line of the contents.
        self.len() < 2 || self.toc.is_empty() || !title.contains(char::is_alphabetic) || named()
    }

    /// Bytes of the texts that were read.
    pub fn weight(&self) -> usize {
        self.chapters.iter().filter_map(|c| c.get()).map(|c| c.text.len()).sum()
    }

    pub fn picture(&self, file: &str, edge: u32) -> Result<Vec<u8>, String> {
        self.store.scaled_picture(file, edge)
    }

    /// Size of a picture in pixels: only the beginning of the file is looked at. Zero if it is no picture.
    pub fn size(&self, file: &str) -> (u32, u32) {
        if let Some(size) = orbit_core::books::pages::dimensions(file) {
            return size;
        }
        if let Some(size) = self.sizes.lock().ok().and_then(|sizes| sizes.get(file).copied()) {
            return size;
        }
        let size = self
            .store
            .picture(file)
            .ok()
            .and_then(|bytes| match vector::is_vector(&bytes) {
                true => vector::size(&bytes),
                false => image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok(),
            })
            .unwrap_or_default();
        if let Ok(mut sizes) = self.sizes.lock() {
            sizes.insert(file.to_owned(), size);
        }
        size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_read_does_not_end_the_program() {
        let stored = StoredChapter { title: "1".into(), text: "One\n\n\u{fffc}".into(), ..Default::default() };
        let images = vec![orbit_core::shelf::StoredImage { offset: 5, file: "drawing".into(), alt: String::new() }];
        let memory = Memory { chapters: vec![StoredChapter { images, ..stored }], pictures: [("drawing".into(), b"none".to_vec())].into() };
        let toc = vec![TocEntry { title: "One".into(), offset: 3, ..Default::default() }];
        let texts = Texts::new(Arc::new(memory), 3, toc.into());
        // What is no picture has no size.
        assert_eq!((texts.chapter(0).pictures[0].size, texts.chapter(0).headings.len(), texts.weight()), ((0, 0), 1, 8));
        assert!(texts.chapter(1).text.is_empty() && texts.chapter(99).text.is_empty());
    }
}
