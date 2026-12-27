//! Fixed layout books use the existing illustration viewer. A PDF page has a virtual
//! file name so pagination and the gallery never have to rasterize the entire book.
use super::{packed, source_bytes, unreadable, Book, Chapter, Code, Illustration, TocEntry, Trouble};
use base64::{engine::general_purpose::STANDARD, Engine};
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use std::{io::Cursor, path::{Path, PathBuf}, sync::Mutex};

const MAX_PAGES: usize = 10_000;
const LONG_EDGE: u32 = 2048;

fn push_page(book: &mut Book, data: String) {
    let chapter = book.chapters.len();
    let title = (chapter + 1).to_string();
    book.toc.push(TocEntry { title: title.clone(), chapter, ..Default::default() });
    book.chapters.push(Chapter {
        images: vec![Illustration { offset: 0, data, alt: title.clone() }],
        text: "\u{fffc}".into(),
        title,
        ..Default::default()
    });
}

fn load(bytes: Vec<u8>) -> Result<Pdf, Trouble> {
    Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(_) => Code::Locked.into(),
        _ => unreadable(error),
    })
}

fn label(bytes: &[u8]) -> Option<String> {
    let text = if let Some(raw) = bytes.strip_prefix(&[0xfe, 0xff]) {
        encoding_rs::UTF_16BE.decode(raw).0
    } else {
        std::str::from_utf8(bytes).ok()?.into()
    };
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

pub(super) fn pdf(book: &mut Book, bytes: &[u8]) -> Result<(), Trouble> {
    let pdf = load(bytes.to_vec())?;
    if pdf.pages().len() > MAX_PAGES {
        return Err(Code::TooMuch.into());
    }
    if let Some(title) = pdf.metadata().title.as_deref().and_then(label) {
        book.title = title;
    }
    if let Some(author) = pdf.metadata().author.as_deref().and_then(label) {
        book.author = author;
    }
    for (index, page) in pdf.pages().iter().enumerate() {
        let (w, h) = page.render_dimensions();
        let scale = LONG_EDGE as f32 / w.max(h);
        if !scale.is_finite() || !(w * scale >= 1. && h * scale >= 1.) {
            return Err(unreadable("invalid PDF page size"));
        }
        let name = format!("pdf-{}-{index}-{}-{}", &book.id[..16], (w * scale) as u32, (h * scale) as u32);
        push_page(book, name);
    }
    if !book.chapters.is_empty() {
        book.cover = Some(STANDARD.encode(render(&pdf, 0, 480)?));
    }
    Ok(())
}

fn render(pdf: &Pdf, index: usize, edge: u32) -> Result<Vec<u8>, Trouble> {
    let page = pdf.pages().get(index).ok_or_else(|| unreadable("missing PDF page"))?;
    let (w, h) = page.render_dimensions();
    let scale = edge as f32 / w.max(h);
    if !scale.is_finite() || !(w * scale >= 1. && h * scale >= 1.) {
        return Err(unreadable("invalid PDF page size"));
    }
    let settings = hayro::PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: hayro::vello_cpu::color::palette::css::WHITE,
    };
    hayro::render(page, &hayro::RenderCache::new(), &Default::default(), &Default::default(), &settings)
        .into_png()
        .map_err(unreadable)
}

fn reference(file: &str) -> Option<(&str, usize, u32, u32)> {
    let mut parts = file.strip_prefix("pdf-")?.split('-');
    let id = parts.next()?;
    if id.len() != 16 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let index = parts.next()?.parse().ok()?;
    let w = parts.next()?.parse().ok()?;
    let h = parts.next()?.parse().ok()?;
    (parts.next().is_none() && (1..=LONG_EDGE).contains(&w) && (1..=LONG_EDGE).contains(&h)).then_some((id, index, w, h))
}

pub fn dimensions(file: &str) -> Option<(u32, u32)> {
    reference(file).map(|(_, _, w, h)| (w, h))
}

struct Document {
    folder: PathBuf,
    edition: String,
    pdf: Pdf,
}

/// One parsed document per open reader. Serializing thumbnail requests also bounds
/// the peak memory needed for decoding scans. The page bitmaps live in the UI cache.
#[derive(Default)]
pub struct PdfPages(Mutex<Option<Document>>);

impl PdfPages {
    pub fn picture(&self, path: &Path, edge: u32) -> Result<Vec<u8>, Trouble> {
        std::panic::catch_unwind(|| {
            let (edition, index, _, _) = path.file_name().and_then(|s| s.to_str()).and_then(reference).ok_or(Code::NoName)?;
            let folder = path.parent().and_then(Path::parent).ok_or(Code::NoName)?;
            let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let document = match slot.as_ref() {
                Some(doc) if doc.folder == folder && doc.edition == edition => doc,
                _ => {
                    *slot = None;
                    let bytes = source_bytes(&folder.join("source"))?;
                    let bytes = if bytes.starts_with(b"PK\x03\x04") {
                        packed::open("book.zip", &bytes)?.bytes.into_owned()
                    } else {
                        bytes
                    };
                    slot.insert(Document { folder: folder.into(), edition: edition.into(), pdf: load(bytes)? })
                }
            };
            render(&document.pdf, index, edge.clamp(320, LONG_EDGE))
        }).unwrap_or_else(|_| Err(unreadable("could not render PDF page")))
    }
}

pub(super) fn comic(book: &mut Book, bytes: &[u8]) -> Result<(), Trouble> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(unreadable)?;
    let mut pages: Vec<_> = (0..zip.len()).filter_map(|index| {
        let name = zip.name_for_index(index)?;
        let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
        (matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif")
            && !name.split(['/', '\\']).any(|s| s.starts_with('.') || s == "__MACOSX"))
            .then(|| (index, name.to_owned()))
    }).collect();
    if pages.len() > MAX_PAGES {
        return Err(Code::TooMuch.into());
    }
    pages.sort_by(|a, b| crate::catalog::natural(&a.1, &b.1));
    let mut total = 0;
    for (index, _) in pages {
        let page = packed::take(&mut zip, index)?;
        total += page.len() as u64;
        if total > super::MAX_BYTES {
            return Err(Code::TooMuch.into());
        }
        if ![b"\xff\xd8\xff".as_slice(), b"\x89PNG\r\n\x1a\n", b"GIF8"].iter().any(|header| page.starts_with(header))
            && page.get(8..12) != Some(b"WEBP")
        {
            book.missing += 1;
            continue;
        }
        let data = STANDARD.encode(page);
        if book.cover.is_none() {
            book.cover = Some(data.clone());
        }
        push_page(book, data);
    }
    Ok(())
}
