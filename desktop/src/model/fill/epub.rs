//! Writes small EPUB files, enough for the reader of the core: a package, contents with parts, one file for every chapter. The
//! same book always gives the same bytes, and so the same id.
use std::{fmt::Write as _, io::Write as _};
use zip::{CompressionMethod, DateTime, ZipWriter, write::SimpleFileOptions};

#[derive(Default)]
pub struct Epub {
    pub title: String,
    pub author: String,
    /// Name and number.
    pub series: Option<(String, String)>,
    pub description: String,
    pub tags: Vec<String>,
    /// PNG.
    pub cover: Option<Vec<u8>>,
    /// The first chapter of a part, counted from 0, and its name.
    pub parts: Vec<(usize, String)>,
    /// Title and paragraphs.
    pub chapters: Vec<(String, Vec<String>)>,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn package(book: &Epub) -> String {
    let mut about = format!(
        "<dc:title>{}</dc:title><dc:creator>{}</dc:creator><dc:language>ru</dc:language>",
        escape(&book.title),
        escape(&book.author)
    );
    if !book.description.is_empty() {
        let _ = write!(about, "<dc:description>{}</dc:description>", escape(&book.description));
    }
    for tag in &book.tags {
        let _ = write!(about, "<dc:subject>{}</dc:subject>", escape(tag));
    }
    if let Some((name, number)) = &book.series {
        let _ = write!(
            about,
            r#"<meta name="calibre:series" content="{}"/><meta name="calibre:series_index" content="{}"/>"#,
            escape(name),
            escape(number)
        );
    }
    let mut items = String::from(r#"<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>"#);
    if book.cover.is_some() {
        items += r#"<item id="cover" href="cover.png" media-type="image/png" properties="cover-image"/>"#;
    }
    let mut spine = String::new();
    for i in 0..book.chapters.len() {
        let _ = write!(items, r#"<item id="c{i}" href="c{i}.xhtml" media-type="application/xhtml+xml"/>"#);
        let _ = write!(spine, r#"<itemref idref="c{i}"/>"#);
    }
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/">{about}</metadata><manifest>{items}</manifest><spine toc="ncx">{spine}</spine></package>"#
    )
}

fn contents(book: &Epub) -> String {
    let point = |title: &str, chapter: usize, inside: &str| {
        format!(r#"<navPoint><navLabel><text>{}</text></navLabel><content src="c{chapter}.xhtml"/>{inside}</navPoint>"#, escape(title))
    };
    let chapters = |range: std::ops::Range<usize>| range.map(|i| point(&book.chapters[i].0, i, "")).collect::<String>();
    let first = book.parts.first().map_or(book.chapters.len(), |part| part.0);
    let mut list = chapters(0..first);
    for (i, (from, title)) in book.parts.iter().enumerate() {
        let to = book.parts.get(i + 1).map_or(book.chapters.len(), |part| part.0);
        list += &point(title, *from, &chapters(*from..to));
    }
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><navMap>{list}</navMap></ncx>"#
    )
}

pub fn write(book: &Epub) -> zip::result::ZipResult<Vec<u8>> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let packed = SimpleFileOptions::default().last_modified_time(DateTime::default());
    let plain = packed.compression_method(CompressionMethod::Stored);
    let mut put = |name: &str, options: SimpleFileOptions, bytes: &[u8]| -> zip::result::ZipResult<()> {
        zip.start_file(name, options)?;
        Ok(zip.write_all(bytes)?)
    };
    // By the rules of the format the kind comes first and unpacked.
    put("mimetype", plain, b"application/epub+zip")?;
    let container = r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
    put("META-INF/container.xml", packed, container.as_bytes())?;
    put("book/package.opf", packed, package(book).as_bytes())?;
    put("book/toc.ncx", packed, contents(book).as_bytes())?;
    if let Some(cover) = &book.cover {
        put("book/cover.png", plain, cover)?;
    }
    for (i, (title, paragraphs)) in book.chapters.iter().enumerate() {
        let title = escape(title);
        let text: String = paragraphs.iter().map(|p| format!("<p>{}</p>\n", escape(p))).collect();
        let page = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>{title}</title></head><body>\n<h2>{title}</h2>\n{text}</body></html>"
        );
        put(&format!("book/c{i}.xhtml"), packed, page.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_core_reads_what_is_written_here() {
        let chapter = |i: usize| (format!("Chapter {i}. Tea & \"salt\""), vec!["One <two> three.".to_owned(), format!("Page {i}.")]);
        let book = Epub {
            title: "The box".into(),
            author: "L. O.".into(),
            series: Some(("Coast".into(), "2.5".into())),
            description: "A box > a tin.".into(),
            tags: vec!["sea".into(), "north".into()],
            cover: Some(b"a picture".to_vec()),
            parts: vec![(1, "Autumn".into()), (3, "Winter".into())],
            chapters: (0..4).map(chapter).collect(),
        };
        let bytes = write(&book).unwrap();
        assert_eq!(bytes, write(&book).unwrap());
        let read = orbit_core::books::import_bytes(Path::new("a.epub"), "a.epub", &bytes).unwrap();
        assert_eq!((read.title.as_str(), read.author.as_str(), read.description.as_str()), ("The box", "L. O.", "A box > a tin."));
        let meta = read.meta.unwrap();
        assert_eq!((meta.series.as_deref(), meta.series_index, meta.tags.len()), (Some("Coast"), Some(2.5), 2));
        assert!(read.cover.is_some());
        assert_eq!(read.chapters[2].title, "Chapter 2. Tea & \"salt\"");
        assert_eq!(read.chapters[2].text, "Chapter 2. Tea & \"salt\"\n\nOne <two> three.\n\nPage 2.");
        let lines: Vec<_> = read.toc.iter().map(|line| (line.chapter, line.title.split('.').next().unwrap())).collect();
        assert_eq!(lines, [(0, "Chapter 0"), (1, "Autumn"), (1, "Chapter 1"), (2, "Chapter 2"), (3, "Winter"), (3, "Chapter 3")]);
    }
}
