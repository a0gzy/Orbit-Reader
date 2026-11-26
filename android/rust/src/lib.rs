//! What the Android app sees of the core. Kotlin never parses books or merges
//! progress itself; it calls these functions through UniFFI.
use orbit_core::books;

uniffi::setup_scaffolding!();

/// An error with a message that can be shown to the reader as is.
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum OrbitError {
    Failed(String),
}

impl std::fmt::Display for OrbitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Failed(message) = self;
        f.write_str(message)
    }
}

impl From<String> for OrbitError {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

#[derive(uniffi::Record)]
pub struct ChapterInfo {
    pub title: String,
    /// Length of the chapter text in characters, the unit of every position.
    pub length: u32,
}

#[derive(uniffi::Record)]
pub struct BookSummary {
    pub id: String,
    pub title: String,
    pub author: String,
    pub format: String,
    pub text_revision: String,
    pub chapters: Vec<ChapterInfo>,
}

/// Version of the text extraction; positions are comparable between devices
/// only when it matches.
#[uniffi::export]
pub fn parser_version() -> u32 {
    books::PARSER
}

/// A small built-in EPUB for the first start and for checks.
#[uniffi::export]
pub fn sample_book() -> Vec<u8> {
    books::golden::epub()
}

#[uniffi::export]
pub fn parse_book(filename: String, bytes: Vec<u8>) -> Result<BookSummary, OrbitError> {
    let book = books::import_bytes(std::path::Path::new(&filename), &filename, &bytes)?;
    Ok(BookSummary {
        text_revision: orbit_core::text_revision(&book),
        chapters: book
            .chapters
            .iter()
            .map(|c| ChapterInfo {
                title: c.title.clone(),
                length: c.text.chars().count() as u32,
            })
            .collect(),
        id: book.id,
        title: book.title,
        author: book.author,
        format: book.format,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_book_is_parsed_through_the_interface() {
        let book = parse_book("sample.epub".into(), sample_book()).unwrap();
        assert_eq!(book.title, "Golden EPUB");
        assert_eq!(book.chapters.len(), 4);
        assert_eq!(book.chapters[1].title, "Глава первая");
        assert!(parse_book("sample.pdf".into(), vec![1, 2, 3]).is_err());
    }
}
