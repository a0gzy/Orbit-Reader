//! The text of a book for the reader: chapters straight from their files, on any thread. The shelf itself is not asked, for it
//! may just be writing a position to the disk.
use orbit_core::{
    books::TocEntry,
    shelf::{StoredChapter, read_patiently},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// Where the chapters of one book lie, as `orbit_core::shelf` describes it. Cheap to clone and to send to another thread.
#[derive(Clone, Debug, PartialEq)]
pub struct Texts {
    folder: PathBuf,
    /// The contents of the file: also headings inside of the chapters, by their offset.
    pub toc: Arc<[TocEntry]>,
}

impl Texts {
    pub fn new(data: &Path, id: &str) -> Self {
        Self { folder: data.join("books").join(id), toc: Arc::default() }
    }

    /// Text, pictures and anchors of a chapter. A chapter of 40 000 letters takes about a millisecond.
    pub fn chapter(&self, index: usize) -> Result<StoredChapter, String> {
        let file = self.folder.join(format!("c{index}.json"));
        // A scanner, a backup or OneDrive may have it for a moment: a chapter without words would stay so as long as the book is open.
        let read = read_patiently(&file).map_err(|e| e.to_string());
        read.and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string())).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// The file of a picture inside the text, by `StoredImage::file`.
    pub fn picture_file(&self, file: &str) -> PathBuf {
        self.folder.join("img").join(file)
    }

    /// Its bytes, as the book has them.
    pub fn picture(&self, file: &str) -> Result<Vec<u8>, String> {
        if orbit_core::books::pages::dimensions(file).is_some() {
            return orbit_core::books::pages::PdfPages::default().picture(&self.picture_file(file), 2048).map_err(|e| e.to_string());
        }
        let file = self.picture_file(file);
        read_patiently(&file).map_err(|e| format!("{}: {e}", file.display()))
    }
}
