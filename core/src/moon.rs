//! Moon+ Reader position bridge.
//!
//! A `.po` file holds `device*chapter@split#offset:percent%`. `chapter` indexes
//! Moon's table of contents, `offset` is the UTF-16 index of the first visible
//! line inside the text Moon builds from the chapter HTML. That text differs
//! from ours only in whitespace, so `Model` rebuilds it next to our own text
//! and keeps, for every Moon unit, the matching offset in our chapter.
use crate::books::{self, Book};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
    path::Path,
    sync::{Arc, Mutex},
};

/// Moon splits chapter HTML above this many UTF-16 units into several parts.
pub const SPLIT_LIMIT: usize = 100_000;

/// How Moon separates paragraphs. It depends on tablet settings and book CSS,
/// so the variant is detected from the positions the tablet writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spacing {
    /// Default: an empty line between paragraphs.
    #[default]
    Double,
    /// Paragraphs carry CSS margins or indents: a single line break.
    Single,
    /// "Trim blank space" option of Moon+ Reader.
    Trim,
}

impl Spacing {
    pub const ALL: [Self; 3] = [Self::Double, Self::Single, Self::Trim];

    fn index(self) -> usize {
        self as usize
    }
}

pub type Models = [Model; 3];

#[derive(Clone)]
pub struct Model {
    spacing: Spacing,
    text: Vec<u16>,
    orbit: Vec<u32>,
    orbit_len: u32,
}

const NEWLINE: u16 = '\n' as u16;
const SPACE: u16 = ' ' as u16;

fn header(tag: &str) -> bool {
    matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

impl Model {
    pub fn all() -> Models {
        Spacing::ALL.map(|spacing| Model {
            spacing,
            text: Vec::new(),
            orbit: Vec::new(),
            orbit_len: 0,
        })
    }

    fn trim(&self) -> bool {
        self.spacing == Spacing::Trim
    }

    fn last(&self) -> Option<u16> {
        self.text.last().copied()
    }

    fn push(&mut self, c: char, at: usize) {
        for unit in c.encode_utf16(&mut [0; 2]) {
            self.text.push(*unit);
            self.orbit.push(at as u32);
        }
    }

    fn br2(&mut self, at: usize) {
        self.push('\n', at);
    }

    fn br_single(&mut self, at: usize) {
        if self.last() != Some(NEWLINE) {
            self.br2(at);
        }
    }

    fn br(&mut self, at: usize) {
        if self.trim() {
            self.br_single(at);
        } else {
            self.br2(at);
        }
    }

    fn paragraph(&mut self, single: bool, block_only: bool, at: usize) {
        let n = self.text.len();
        if self.last() == Some(NEWLINE) {
            if (n >= 2 && self.text[n - 2] == NEWLINE) || single || block_only {
                return;
            }
            self.br(at);
        } else if n != 0 {
            self.br(at);
            if !single && !block_only {
                self.br(at);
            }
        }
    }

    /// Text node: every source character with its offset in our chapter text.
    pub fn characters(&mut self, chars: &[(char, usize)]) {
        let (mut from, mut to) = (0, chars.len());
        if self.trim() {
            // Moon removes line breaks that touch a tag before parsing.
            while from < to && chars[from].0 == '\n' {
                from += 1;
            }
            while to > from && chars[to - 1].0 == '\n' {
                to -= 1;
            }
        }
        let mut pending: Vec<(char, usize)> = Vec::new();
        for &(c, at) in &chars[from..to] {
            if c == '\u{ad}' {
                continue;
            }
            if matches!(c, ' ' | '\n' | '\t' | '\r') {
                let previous = match pending.last() {
                    Some((c, _)) => *c as u32,
                    None => self.last().map_or('\n' as u32, u32::from),
                };
                if previous != ' ' as u32 && previous != '\n' as u32 {
                    pending.push((' ', at));
                }
            } else {
                pending.push((c, at));
            }
        }
        if pending.is_empty() {
            return;
        }
        if self.trim()
            && pending.len() < 5
            && self.last() == Some(NEWLINE)
            && pending
                .iter()
                .all(|(c, _)| matches!(c, ' ' | '\u{a0}' | '\u{3000}'))
        {
            return;
        }
        for (c, o) in pending {
            self.push(c, o);
        }
    }

    pub fn image(&mut self, at: usize) {
        self.push('\u{fffc}', at);
    }

    pub fn start(&mut self, tag: &str, at: usize) {
        match tag {
            "p" => {
                if !self.text.is_empty() {
                    self.paragraph(self.spacing == Spacing::Single, false, at);
                }
            }
            "div" => self.paragraph(false, true, at),
            "hr" => {
                if self.last().is_some_and(|c| c != NEWLINE) {
                    self.push('\n', at);
                }
                for c in "\u{2500}\u{2500}\u{2500}\n".chars() {
                    self.push(c, at);
                }
            }
            "ul" | "ol" | "li" | "blockquote" | "figure" | "figcaption" | "dt" | "dd" => {
                self.br_single(at)
            }
            "dl" | "table" | "pre" => self.paragraph(false, false, at),
            "nav" => self.br(at),
            tag if header(tag) => {
                if !self.trim() || self.text.len() <= 1 {
                    self.paragraph(false, false, at);
                } else {
                    self.br2(at);
                }
            }
            _ => {}
        }
    }

    pub fn end(&mut self, tag: &str, at: usize) {
        match tag {
            "p" => self.paragraph(self.spacing == Spacing::Single, false, at),
            "div" => self.paragraph(false, true, at),
            "br" | "dd" | "table" | "tr" | "nav" => self.br(at),
            "figure" | "figcaption" | "dl" | "pre" => self.paragraph(false, false, at),
            "dt" | "ul" | "ol" | "blockquote" => self.br_single(at),
            "td" | "th" => {
                if self.last().is_some_and(|c| c != NEWLINE) {
                    self.push('\u{3000}', at);
                    self.push(' ', at);
                }
            }
            tag if header(tag) => {
                self.paragraph(false, false, at);
                if self.trim() {
                    self.br2(at);
                }
            }
            _ => {}
        }
    }

    pub fn finish(&mut self, orbit_len: usize) {
        self.orbit_len = orbit_len as u32;
    }

    pub fn to_orbit(&self, offset: usize) -> usize {
        if offset == 0 {
            0
        } else {
            self.orbit
                .get(offset)
                .copied()
                .unwrap_or(self.orbit_len) as usize
        }
    }

    pub fn from_orbit(&self, offset: usize) -> usize {
        if offset == 0 {
            0
        } else {
            self.orbit.partition_point(|at| (*at as usize) < offset)
        }
    }

    /// Moon saves the start of a laid out line, so a real offset follows a
    /// break opportunity. A wrong spacing variant lands inside a word.
    fn plausible(&self, offset: usize) -> bool {
        offset == 0
            || (offset < self.text.len()
                && matches!(
                    self.text[offset - 1],
                    NEWLINE | SPACE | 0x2d | 0x2010..=0x2014 | 0xfffc
                )
                && self.text[offset] != SPACE
                && self.text[offset] != NEWLINE)
    }
}

pub struct BookMaps {
    /// One entry per chapter of our book; `None` when Moon splits the chapter
    /// or its markup could not be parsed.
    chapters: Vec<Option<Box<Models>>>,
    starts: Vec<usize>,
}

impl BookMaps {
    fn fraction(&self, chapter: usize, offset: usize) -> f32 {
        let total = self.starts.last().copied().unwrap_or(0).max(1);
        let before = self.starts.get(chapter).copied().unwrap_or(total);
        ((before + offset) as f32 / total as f32).clamp(0., 1.)
    }
}

fn maps(book: &BookVersion) -> Result<Arc<BookMaps>, String> {
    static CACHE: Mutex<BTreeMap<String, Arc<BookMaps>>> = Mutex::new(BTreeMap::new());
    let key = format!("{}:{}", book.id, book.text_revision);
    if let Some(found) = CACHE.lock().unwrap().get(&key) {
        return Ok(found.clone());
    }
    let path = book
        .source
        .as_deref()
        .ok_or("Нужен исходный файл этой книги")?;
    let bytes = books::source_bytes(Path::new(path))?;
    if books::digest(&bytes) != book.id {
        return Err("Исходный файл книги изменился после импорта".into());
    }
    let parsed = books::moon_models(&bytes)?;
    if books::text_revision(parsed.iter().map(|(text, _)| text.as_str())) != book.text_revision {
        return Err(
            "Текст книги разобран иначе, чем при импорте. Откройте «О книге» и прочитайте исходный файл заново."
                .into(),
        );
    }
    let mut starts = vec![0];
    let mut chapters = Vec::with_capacity(parsed.len());
    for (text, models) in parsed {
        starts.push(starts.last().unwrap() + text.chars().count());
        chapters.push(models);
    }
    let built = Arc::new(BookMaps { chapters, starts });
    let mut cache = CACHE.lock().unwrap();
    if cache.len() > 8 {
        cache.clear();
    }
    cache.insert(key, built.clone());
    Ok(built)
}

/// A Moon position expressed in our coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Located {
    pub chapter: usize,
    pub offset: usize,
    pub spacing: Spacing,
    /// The offset alone identified the spacing variant.
    pub decisive: bool,
}

pub fn locate(book: &BookVersion, position: &Position) -> Result<Located, String> {
    let (chapter, split, offset, _) = crate::progress::legacy_coordinates(&position.raw)?;
    let chapter = usize::try_from(chapter)
        .ok()
        .and_then(|index| book.chapter_map.get(index).copied())
        .ok_or("Нет соответствия оглавлению Moon+ Reader (нужен EPUB с оглавлением NCX)")?;
    let hint = book.spacing.unwrap_or_default();
    if offset == 0 && split == 0 {
        return Ok(Located {
            chapter,
            offset: 0,
            spacing: hint,
            decisive: false,
        });
    }
    if split != 0 {
        return Err("Moon+ Reader разбил эту главу на части; перенос внутри неё недоступен".into());
    }
    let maps = maps(book)?;
    let models = maps
        .chapters
        .get(chapter)
        .and_then(Option::as_ref)
        .ok_or("Эта глава слишком велика или её разметка не разобрана")?;
    let offset = offset as usize;
    let fits: Vec<Spacing> = Spacing::ALL
        .into_iter()
        .filter(|spacing| models[spacing.index()].plausible(offset))
        .collect();
    let spacing = if fits.contains(&hint) {
        hint
    } else {
        fits.first().copied().unwrap_or(hint)
    };
    let found = models[spacing.index()].to_orbit(offset);
    if let Some(percent) = position.percent() {
        if (maps.fraction(chapter, found) * 100. - percent).abs() > 8. {
            return Err("Позиция в .po не совпадает с этой книгой".into());
        }
    }
    let mut places: Vec<usize> = fits
        .iter()
        .map(|spacing| models[spacing.index()].to_orbit(offset))
        .collect();
    places.dedup();
    Ok(Located {
        chapter,
        offset: found,
        spacing,
        decisive: places.len() == 1 && fits.len() < Spacing::ALL.len(),
    })
}

/// Our position expressed as Moon's chapter index and offset.
pub fn encode(book: &BookVersion, chapter: usize, offset: usize) -> Result<(usize, usize), String> {
    // Several entries can point at one file; Moon keeps the text in the last.
    let moon_chapter = book
        .chapter_map
        .iter()
        .rposition(|mapped| *mapped == chapter)
        .ok_or("У этой главы нет соответствия в оглавлении Moon+ Reader")?;
    if offset == 0 {
        return Ok((moon_chapter, 0));
    }
    let maps = maps(book)?;
    let models = maps
        .chapters
        .get(chapter)
        .and_then(Option::as_ref)
        .ok_or("Эта глава слишком велика или её разметка не разобрана")?;
    let model = &models[book.spacing.unwrap_or_default().index()];
    Ok((moon_chapter, model.from_orbit(offset)))
}

/// Same rounding as Moon's own progress text: whole per mille, one decimal.
pub fn percent(fraction: f32) -> String {
    let per_mille = (fraction.clamp(0., 1.) * 1000. + 0.001).floor() as u32;
    if per_mille >= 1000 {
        "100%".into()
    } else {
        format!("{}.{}%", per_mille / 10, per_mille % 10)
    }
}

/// What this computer and the tablet last agreed on for one book.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub revision: String,
    pub chapter: usize,
    pub offset: usize,
    #[serde(default)]
    pub spacing: Spacing,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Incoming {
    /// Same place as here: remember the file revision only.
    Record,
    /// Move this computer to the tablet position.
    Adopt,
    /// This computer has the newer position: send it.
    Keep,
}

/// Moon stores a line start, so its copy of our position may be slightly earlier.
const ECHO_DISTANCE: usize = 160;

pub fn incoming(
    found: &Located,
    modified: u64,
    local: Option<&crate::Progress>,
    link: Option<&Link>,
) -> Incoming {
    let Some(local) = local else {
        return Incoming::Adopt;
    };
    let here = (local.chapter, local.offset);
    if here == (found.chapter, found.offset) {
        return Incoming::Record;
    }
    let moved = match link {
        Some(link) => here != (link.chapter, link.offset),
        None => here != (0, 0),
    };
    if !moved {
        let echo = link.is_some()
            && found.chapter == local.chapter
            && found.offset <= local.offset
            && local.offset - found.offset <= ECHO_DISTANCE;
        return if echo {
            Incoming::Record
        } else {
            Incoming::Adopt
        };
    }
    if modified >= local.updated_at {
        Incoming::Adopt
    } else {
        Incoming::Keep
    }
}

pub struct WriteRequest {
    pub name: String,
    pub book: BookVersion,
    pub progress: crate::Progress,
    pub device: String,
    pub expected_revision: Option<String>,
}

pub struct Written {
    pub book_id: String,
    pub chapter: usize,
    pub offset: usize,
    pub spacing: Spacing,
    pub result: Result<String, String>,
}

impl WriteRequest {
    pub fn failed(self, error: String) -> Written {
        Written {
            book_id: self.progress.book_id,
            chapter: self.progress.chapter,
            offset: self.progress.offset,
            spacing: self.book.spacing.unwrap_or_default(),
            result: Err(error),
        }
    }

    pub fn run(self, client: &crate::dropbox::Dropbox) -> Written {
        let result = client.write_moon_position(
            &self.name,
            self.book.clone(),
            &self.progress,
            &self.device,
            self.expected_revision.as_deref(),
        );
        Written {
            result,
            ..self.failed(String::new())
        }
    }
}

pub fn chapter_map(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    package: &roxmltree::Document<'_>,
    spine: &[(String, Option<usize>)],
) -> Option<Vec<usize>> {
    if spine.len()
        != package
            .descendants()
            .filter(|n| n.has_tag_name("itemref"))
            .count()
        || package.descendants().any(|n| {
            n.has_tag_name("tours")
                || (n.has_tag_name("item")
                    && n.attribute("properties")
                        .is_some_and(|s| s.split_whitespace().any(|p| p == "nav")))
        })
    {
        return None;
    }
    let mut ncx = archive
        .file_names()
        .filter(|path| path.to_ascii_lowercase().ends_with(".ncx"));
    let toc_file = ncx.next()?.to_owned();
    if ncx.next().is_some() {
        return None;
    }
    drop(ncx);
    let mut unique = BTreeSet::new();
    let mut duplicates = BTreeSet::new();
    for path in archive.file_names() {
        let name = basename(path);
        if !unique.insert(name) {
            duplicates.insert(name);
        }
    }
    if spine
        .iter()
        .any(|(path, _)| duplicates.contains(basename(path)))
    {
        return None;
    }
    let text = books::entry(archive, &toc_file).ok()?;
    let toc = books::xml(&text).ok()?;
    let mut nav_maps = toc.descendants().filter(|n| n.has_tag_name("navMap"));
    let nav = nav_maps.next()?;
    if nav_maps.next().is_some() {
        return None;
    }
    let spine_index: BTreeMap<_, _> = spine
        .iter()
        .enumerate()
        .map(|(index, (path, _))| (path.as_str(), index))
        .collect();
    if spine_index.len() != spine.len() {
        return None;
    }
    let refs: Vec<usize> = nav
        .descendants()
        .filter(|n| n.has_tag_name("navPoint"))
        .map(|point| {
            let src = point
                .children()
                .find(|n| n.has_tag_name("content"))?
                .attribute("src")?;
            if src.contains(['#', '?', ':', '\\', '%']) {
                return None;
            }
            spine_index
                .get(books::resolve(&toc_file, src).as_str())
                .copied()
        })
        .collect::<Option<_>>()?;
    if refs.len() < 2 || refs.windows(2).any(|pair| pair[0] > pair[1]) {
        return None;
    }
    // Moon's NCX order keeps repeated entries. Unlisted spine files before the
    // first entry are grouped into a single opening section.
    let mut mapping = Vec::with_capacity(refs.len() + 1);
    if refs[0] > 0 {
        mapping.push(spine[0].1?);
    }
    for i in refs {
        mapping.push(spine[i].1?);
    }
    Some(mapping)
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[derive(Clone)]
pub struct BookVersion {
    pub id: String,
    pub source: Option<String>,
    pub chapter_map: Vec<usize>,
    pub dropbox_hash: Option<String>,
    pub text_revision: String,
    pub spacing: Option<Spacing>,
}

impl BookVersion {
    pub fn new(book: &Book, text_revision: String, spacing: Option<Spacing>) -> Self {
        Self {
            id: book.id.clone(),
            source: book.source.clone(),
            chapter_map: book.moon_chapters.clone(),
            dropbox_hash: book.dropbox_hash.clone(),
            text_revision,
            spacing,
        }
    }

    pub fn verify(&mut self, cloud_hash: Option<&str>) -> Result<(), String> {
        let cloud_hash = cloud_hash.ok_or("Dropbox не подтвердил контрольную сумму книги")?;
        if self.dropbox_hash.is_none() {
            let path = self
                .source
                .as_deref()
                .ok_or("Нужен исходный файл этой книги")?;
            let book = books::import(Path::new(path))?;
            if self.id != book.id || self.text_revision != crate::text_revision(&book) {
                return Err("Локальное издание или разбивка текста изменились".into());
            }
            self.dropbox_hash = book.dropbox_hash;
            self.chapter_map = book.moon_chapters;
        }
        if self.dropbox_hash.as_deref() != Some(cloud_hash) {
            return Err("Файл книги в Dropbox отличается от локального".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    pub device: String,
    pub raw: String,
}

impl Position {
    pub fn parse(text: &str) -> Option<Self> {
        let (device, raw) =
            crate::progress::parse_po(text.trim().trim_start_matches('\u{feff}')).ok()?;
        Some(Self { device, raw })
    }

    fn percent(&self) -> Option<f32> {
        let (_, tail) = self.raw.split('|').next()?.split_once(':')?;
        tail.trim_end_matches('%').parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn model(html: &str) -> (String, Models) {
        let (chapter, models) = books::chapter_with_models(html);
        (chapter.text, *models.unwrap())
    }

    fn text(model: &Model) -> String {
        String::from_utf16(&model.text).unwrap()
    }

    #[test]
    fn moon_text_follows_paragraph_rules_and_maps_back() {
        let html = "<html><head><title>Skip</title></head><body>\n  <h1>Title</h1>\n  <p>First  line\n here.</p>\n  <p>Second one.</p>\n</body></html>";
        let (ours, models) = model(html);
        assert_eq!(
            text(&models[0]),
            "Title\n\nFirst line here.\n\nSecond one.\n\n"
        );
        assert_eq!(text(&models[1]), "Title\n\nFirst line here.\nSecond one.\n");
        assert_eq!(text(&models[2]), "Title\n\nFirst line here.\nSecond one.\n");
        let ours: Vec<char> = ours.chars().collect();
        let second = text(&models[0]).find("Second").unwrap();
        let at = models[0].to_orbit(second);
        assert_eq!(ours[at..at + 6].iter().collect::<String>(), "Second");
        assert_eq!(models[0].from_orbit(at), second);
        assert_eq!(models[1].from_orbit(at), second - 1);
        assert!(models[0].plausible(second));
        assert!(!models[1].plausible(second));
        assert!(models[1].plausible(second - 1));
        assert_eq!(models[0].to_orbit(0), 0);
        assert_eq!(models[0].to_orbit(9999), ours.len());
        // A position inside a word of ours maps to the same word of Moon.
        let here = text(&models[0]).find("here").unwrap();
        let at = models[0].to_orbit(here + 2);
        assert_eq!(ours[at], 'r');
    }

    #[test]
    fn offsets_count_utf16_units_and_skip_soft_hyphens() {
        let (ours, models) = model("<html><body><p>a\u{1f600}b\u{ad}c d</p></body></html>");
        assert_eq!(text(&models[0]), "a\u{1f600}bc d\n\n");
        let ours: Vec<char> = ours.chars().collect();
        assert_eq!(ours[models[0].to_orbit(6)], 'd');
        let d = ours.iter().position(|c| *c == 'd').unwrap();
        assert_eq!(models[0].from_orbit(d), 6);
    }

    #[test]
    fn newer_side_wins_and_tablet_echo_is_not_a_move() {
        let mut pc = crate::Progress {
            book_id: "book".into(),
            title: "Book".into(),
            chapter: 27,
            offset: 900,
            percent: 0.3,
            updated_at: 100,
            device: "desktop".into(),
            bookmarks: vec![],
            moon_raw: None,
            text_revision: Some("epub".into()),
        };
        let link = Link {
            revision: "r".into(),
            chapter: 27,
            offset: 900,
            spacing: Spacing::Double,
        };
        let at = |chapter, offset| Located {
            chapter,
            offset,
            spacing: Spacing::Double,
            decisive: false,
        };
        assert_eq!(incoming(&at(30, 0), 50, None, None), Incoming::Adopt);
        // Unmoved computer follows the tablet, even when its file is older.
        assert_eq!(
            incoming(&at(30, 12), 50, Some(&pc), Some(&link)),
            Incoming::Adopt
        );
        // The tablet re-saved the line that holds our own position.
        assert_eq!(
            incoming(&at(27, 860), 500, Some(&pc), Some(&link)),
            Incoming::Record
        );
        assert_eq!(
            incoming(&at(27, 900), 500, Some(&pc), Some(&link)),
            Incoming::Record
        );
        pc.offset = 2400;
        assert_eq!(
            incoming(&at(30, 12), 50, Some(&pc), Some(&link)),
            Incoming::Keep
        );
        assert_eq!(
            incoming(&at(30, 12), 500, Some(&pc), Some(&link)),
            Incoming::Adopt
        );
        assert_eq!(percent(0.3229), "32.2%");
        assert_eq!(percent(0.32), "32.0%");
        assert_eq!(percent(1.), "100%");
    }

    #[test]
    fn ncx_starts_keep_repeated_entries_and_the_opening_section() {
        let package = r#"<package><spine><itemref/><itemref/><itemref/></spine></package>"#;
        let document = roxmltree::Document::parse(package).unwrap();
        let toc = r#"<ncx><navMap><navPoint><content src="ch1.xhtml"/>
            <navPoint><content src="ch1.xhtml"/></navPoint></navPoint>
            <navPoint><content src="ch2.xhtml"/></navPoint></navMap></ncx>"#;
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("OPS/toc.ncx", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(toc.as_bytes()).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
        let spine = [
            ("OPS/cover.xhtml".into(), Some(0)),
            ("OPS/ch1.xhtml".into(), Some(1)),
            ("OPS/ch2.xhtml".into(), Some(2)),
        ];
        assert_eq!(
            chapter_map(&mut archive, &document, &spine),
            Some(vec![0, 1, 1, 2])
        );
    }

    #[test]
    fn real_epub_round_trips_exact_positions() {
        let folder = std::path::PathBuf::from(format!(
            "target/test-fixtures/{}",
            rand::random::<u64>()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("moon.epub");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let body = "Слово за словом идёт строка. ".repeat(40);
        let chapter = |n: usize| {
            format!("<html><body>\n<h1>Глава {n}</h1>\n<p>{body}</p>\n<p>Второй абзац {n}.</p>\n</body></html>")
        };
        let files = [
            ("META-INF/container.xml", "<container><rootfiles><rootfile full-path=\"OPS/book.opf\"/></rootfiles></container>".to_string()),
            ("OPS/book.opf", "<package><metadata><title>Moon</title></metadata><manifest><item id=\"a\" href=\"a.xhtml\"/><item id=\"b\" href=\"b.xhtml\"/><item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/></manifest><spine><itemref idref=\"a\"/><itemref idref=\"b\"/></spine></package>".into()),
            ("OPS/toc.ncx", "<ncx><navMap><navPoint><navLabel><text>One</text></navLabel><content src=\"a.xhtml\"/></navPoint><navPoint><navLabel><text>Two</text></navLabel><content src=\"b.xhtml\"/></navPoint></navMap></ncx>".into()),
            ("OPS/a.xhtml", chapter(1)),
            ("OPS/b.xhtml", chapter(2)),
        ];
        for (name, text) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let book = books::import(&path).unwrap();
        assert_eq!(book.moon_chapters, vec![0, 1]);
        let mut version = BookVersion::new(&book, crate::text_revision(&book), None);
        let ours = |found: &Located| -> String {
            book.chapters[1]
                .text
                .chars()
                .skip(found.offset)
                .take(6)
                .collect()
        };
        // Heading, blank line, first paragraph, blank line, second paragraph.
        let offset = "Глава 2\n\n".encode_utf16().count() + body.encode_utf16().count() + 2;
        let position = Position::parse(&format!("tablet*1@0#{offset}:99.0%")).unwrap();
        let found = locate(&version, &position).unwrap();
        assert_eq!((found.chapter, found.spacing), (1, Spacing::Double));
        assert!(found.decisive);
        assert_eq!(ours(&found), "Второй");
        assert_eq!(encode(&version, 1, found.offset).unwrap(), (1, offset));
        // A tablet without blank lines is one unit earlier; the offset tells.
        let single = Position::parse(&format!("tablet*1@0#{}:99.0%", offset - 1)).unwrap();
        let found = locate(&version, &single).unwrap();
        assert_ne!(found.spacing, Spacing::Double);
        assert!(found.decisive);
        assert_eq!(ours(&found), "Второй");
        version.spacing = Some(found.spacing);
        assert_eq!(encode(&version, 1, found.offset).unwrap(), (1, offset - 1));
        let wrong = Position::parse("tablet*1@0#40:5.0%").unwrap();
        assert!(locate(&version, &wrong).is_err());
    }
}
