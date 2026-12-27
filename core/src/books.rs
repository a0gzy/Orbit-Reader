use crate::catalog::FileMeta;
use crate::moon::Models;
use crate::trouble::{Code, Trouble};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, collections::BTreeMap, fmt::Display, fs, io::Read, path::Path};

mod beside;
mod contents;
#[cfg(test)]
mod damaged;
mod encoding;
mod forms;
mod headings;
mod mend;
pub(crate) mod packed;
pub mod pages;
mod soup;
pub use beside::{Link, Run, Style};
pub use forms::Form;
pub use packed::{is_book, is_open, stem};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Chapter {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub images: Vec<Illustration>,
    #[serde(default)]
    pub anchors: std::collections::BTreeMap<String, usize>,
    /// Words that are set in another way than the rest, in the order of the text. Versions before
    /// parser 4 did not know them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Run>,
    /// Words that lead to another place of the book.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// A plain file as somebody typed it: the end of a line may be only the end of his screen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typed: bool,
    /// Cells of tables, items of lists, lines of programs, headings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<Form>,
    /// The file has no name for it, and the title is ours: "Глава 5". An app may say that in the language of its reader. Books that were
    /// read before version 0.7.2 do not know it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unnamed: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TocEntry {
    pub title: String,
    pub chapter: usize,
    pub offset: usize,
    /// How deep it lies in the contents: 0 for a part, 1 for a chapter in it.
    #[serde(default, skip_serializing_if = "is_top")]
    pub level: u8,
    /// Nobody has written this line: it stands for a file that the contents of the book do not name, the rest of a long chapter, the page of
    /// the publisher. Its title is none of the book.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub made: bool,
    /// The title is ours, as that of a chapter: "Глава 5", "Примечания".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unnamed: bool,
}
fn is_top(level: &u8) -> bool {
    *level == 0
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Illustration {
    pub offset: usize,
    pub data: String,
    pub alt: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub author: String,
    pub format: String,
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moon_chapters: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dropbox_hash: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub toc: Vec<TocEntry>,
    /// Series and tags from the file; `None` in books imported before they were read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<FileMeta>,
    /// Version of the text extraction that produced `chapters`.
    #[serde(default)]
    pub parser: u32,
    /// How many chapters the file names that cannot be read: damaged, or not in it.
    #[serde(default)]
    pub missing: usize,
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
/// A file that is not as it should be; why is for the log.
pub(crate) fn unreadable(why: impl Display) -> Trouble {
    Trouble::new(Code::Unreadable).because(why)
}
/// The words of a page that is no clean XML. An error when its quotations lie in each other so deep that no letter has room.
fn plain(s: &str) -> Result<String, Trouble> {
    let work = || {
        let read = || html2text::config::plain().string_from_read(s.as_bytes(), 100);
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).map_err(|_| unreadable("a page on which html2text breaks"))?.map_err(unreadable)
    };
    let text = match depth(s, true) {
        deep if deep <= SHALLOW => work(),
        deep if deep <= DEEPEST_LOOSE => apart(work)?,
        _ => Err(unreadable(TOO_DEEP)),
    };
    text.map(|text| text.trim().to_string())
}
pub const MAX_BYTES: u64 = 80_000_000;
/// Bumped whenever chapter text extraction changes, or what is kept beside the text; older imports are
/// re-read. 4: emphasis and links, what lines are, the contents of plain texts and of FB2, how deep
/// they lie. The text is the same as in 3.
pub const PARSER: u32 = 4;
/// The author of a book whose file names nobody.
pub const NO_AUTHOR: &str = "Автор не указан";
const TOO_DEEP: &str = "too many elements in each other";
/// All texts of an EPUB together, and all pictures as often as they are shown: a small file may name
/// one large chapter a thousand times.
const MOST_TEXT: usize = if cfg!(test) { 4_000_000 } else { 64_000_000 };
const MOST_PICTURES: usize = if cfg!(test) { 40_000_000 } else { 512_000_000 };
/// All style sheets of a book together.
const MOST_STYLE: usize = 8_000_000;
/// Elements in each other: so many are parsed wherever somebody asks, more of them on a thread with
/// room for them, and more than the second number nobody has written by hand.
const SHALLOW: usize = 100;
const DEEPEST: usize = 10_000;
/// In a page that is no XML the most of them are only never closed.
const DEEPEST_LOOSE: usize = 100_000;
const ROOM: usize = 64 << 20;

pub fn source_bytes(path: &Path) -> Result<Vec<u8>, Trouble> {
    let held = |e: std::io::Error| Trouble::new(Code::FileHeld).because(e);
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(held)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(held)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Code::TooLarge.into());
    }
    Ok(bytes)
}

pub fn import(path: &Path) -> Result<Book, Trouble> {
    let name = path.file_name().and_then(|s| s.to_str()).ok_or(Code::NoName)?;
    import_bytes(path, name, &source_bytes(path)?)
}

pub fn import_bytes(path: &Path, filename: &str, bytes: &[u8]) -> Result<Book, Trouble> {
    if bytes.len() > 80_000_000 {
        return Err(Code::TooLarge.into());
    }
    // One file that nobody foresaw must not end the program.
    let read = std::panic::AssertUnwindSafe(|| read_book(path, filename, bytes));
    std::panic::catch_unwind(read).unwrap_or_else(|_| Err(unreadable("a file on which the parser breaks")))
}

fn read_book(path: &Path, filename: &str, bytes: &[u8]) -> Result<Book, Trouble> {
    let opened = packed::open(filename, bytes)?;
    let mut book = Book {
        // The file is known as it is, packed or not; what is read is the book in it.
        id: digest(bytes),
        title: stem(filename),
        author: NO_AUTHOR.into(),
        format: opened.kind.to_uppercase(),
        chapters: vec![],
        cover: None,
        source: Some(
            path.canonicalize()
                .unwrap_or_else(|_| path.to_path_buf())
                .to_string_lossy()
                .into(),
        ),
        filename: Some(filename.into()),
        moon_chapters: Vec::new(),
        dropbox_hash: Some(crate::dropbox::content_hash(bytes)),
        description: String::new(),
        size: bytes.len() as u64,
        toc: vec![],
        meta: Some(FileMeta::default()),
        parser: PARSER,
        missing: 0,
    };
    let bytes = &*opened.bytes;
    let mut first_error = None;
    match opened.kind {
        "pdf" => pages::pdf(&mut book, bytes)?,
        "cbz" => pages::comic(&mut book, bytes)?,
        "txt" | "md" | "markdown" | "html" | "htm" | "xhtml" => {
            let text = match opened.kind {
                "html" | "htm" | "xhtml" => {
                    book.format = "HTML".into();
                    plain(&encoding::xml(bytes)?)?
                }
                _ => encoding::plain(bytes)?.into_owned(),
            };
            if text.len() > MOST_TEXT {
                return Err(Code::TooMuch.into());
            }
            let (toc, runs) = headings::find(&text);
            book.toc = toc;
            book.chapters.push(Chapter { title: "Текст книги".into(), text, runs, typed: true, unnamed: true, ..Chapter::default() });
        }
        "fb2" => {
            let source = sound(encoding::xml(bytes)?)?;
            let doc = xml(&source)?;
            if let Some(n) = doc.descendants().find(|n| n.has_tag_name("book-title")) {
                book.title = n.text().unwrap_or("Без названия").into();
            }
            if let Some(n) = doc.descendants().find(|n| n.has_tag_name("author")) {
                let part = |tag: &str| n.children().find(|n| n.has_tag_name(tag)).map(node_text).filter(|s| !s.is_empty());
                let names: Vec<String> = ["first-name", "middle-name", "last-name"].into_iter().filter_map(part).collect();
                book.author = if names.is_empty() { part("nickname").unwrap_or_else(|| node_text(n)) } else { names.join(" ") };
            }
            let binaries: std::collections::BTreeMap<String, String> = doc
                .descendants()
                .filter(|n| n.has_tag_name("binary"))
                .filter_map(|n| {
                    Some((
                        n.attribute("id")?.to_string(),
                        n.text()?.split_whitespace().collect(),
                    ))
                })
                .collect();
            book.cover = doc
                .descendants()
                .find(|n| n.has_tag_name("coverpage"))
                .and_then(|n| n.descendants().find(|n| n.has_tag_name("image")))
                .and_then(image_href)
                .and_then(|s| binaries.get(s.trim_start_matches('#')).cloned());
            book.description = doc
                .descendants()
                .find(|n| n.has_tag_name("annotation"))
                .map(node_text)
                .unwrap_or_default();
            book.meta = Some(fb2_meta(&doc));
            let mut sections = Sections { pictures: Some(&binaries), ..Sections::default() };
            for (n, body) in doc.descendants().filter(|n| n.has_tag_name("body")).enumerate() {
                sections.read(body, n == 0);
            }
            let Sections { chapters, leads, places, toc, shown, .. } = sections;
            if shown > MOST_PICTURES {
                return Err(Code::TooMuch.into());
            }
            (book.chapters, book.toc) = (chapters, toc);
            beside::lead(&mut book.chapters, leads, |_, name| places.get(name.trim_start_matches('#')).copied());
        }
        "epub" => {
            let mut archive =
                zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(unreadable)?;
            let (root, opf) = epub_package(&mut archive)?;
            let d = xml(&opf)?;
            for (tag, target) in [("title", &mut book.title), ("creator", &mut book.author)] {
                if let Some(t) = d
                    .descendants()
                    .find(|n| n.tag_name().name() == tag)
                    .and_then(|n| n.text())
                {
                    *target = t.into();
                }
            }
            book.meta = Some(epub_meta(&d));
            let base = root
                .rsplit_once('/')
                .map(|(a, _)| format!("{a}/"))
                .unwrap_or_default();
            book.description = d
                .descendants()
                .find(|n| n.tag_name().name() == "description")
                .and_then(|n| n.text())
                .and_then(|text| plain(text).ok())
                .unwrap_or_default();
            let cover_href = epub_cover_href(&d);
            if let Some(href) = cover_href {
                book.cover = zip_image(&mut archive, &resolve(&root, href), true);
            }
            let mut titles = std::collections::BTreeMap::new();
            let mut lists = vec![];
            for nav in d.descendants().filter(|n| {
                n.has_tag_name("item")
                    && (n
                        .attribute("properties")
                        .unwrap_or("")
                        .split_whitespace()
                        .any(|s| s == "nav")
                        || n.attribute("media-type") == Some("application/x-dtbncx+xml"))
            }) {
                let navpath = resolve(&root, nav.attribute("href").unwrap_or(""));
                if let Ok(raw) = entry(&mut archive, &navpath).and_then(|raw| Ok(sound(xml_text(&raw))?.into_owned())) {
                    if let Ok(navdoc) = xml(&raw) {
                        lists.push(contents::read(&navdoc, &navpath));
                        for a in navdoc
                            .descendants()
                            .filter(|n| n.has_tag_name("a") || n.has_tag_name("navPoint"))
                            // Numbers of printed pages and "Start of Content" are no names of chapters.
                            .filter(|n| !n.ancestors().find(|outer| outer.has_tag_name("nav")).is_some_and(contents::is_other))
                        {
                            let href = if a.has_tag_name("a") {
                                a.attribute("href")
                            } else {
                                a.children()
                                    .find(|n| n.has_tag_name("content"))
                                    .and_then(|n| n.attribute("src"))
                            };
                            let label = if a.has_tag_name("a") {
                                node_text(a)
                            } else {
                                a.children()
                                    .find(|n| n.has_tag_name("navLabel"))
                                    .map(node_text)
                                    .unwrap_or_default()
                            };
                            if let Some(href) = href {
                                if !label.is_empty() {
                                    titles.entry(resolve(&navpath, href)).or_insert(label);
                                }
                            }
                        }
                    }
                }
            }
            // Many books have their contents twice, for old readers and for new ones.
            let named = lists.into_iter().rev().max_by_key(|list| list.len()).unwrap_or_default();
            let locked = locked_files(&mut archive);
            let loose = other_letters(&archive, &d, &format!("{base}package.opf"));
            let (mut text, mut shown) = (0, 0);
            let sheets = epub_sheets(&mut archive, &d, &root);
            let mut leads = Vec::new();
            let mut spine = Vec::new();
            for item in d.descendants().filter(|n| n.has_tag_name("itemref")) {
                let id = item.attribute("idref").unwrap_or("");
                if let Some(href) = d
                    .descendants()
                    .find(|n| n.has_tag_name("item") && n.attribute("id") == Some(id))
                    .and_then(|n| n.attribute("href"))
                {
                    let chapter_path = resolve(&format!("{base}package.opf"), href);
                    let raw = entry(&mut archive, &chapter_path);
                    let is_page = |raw: &String| raw.trim_start_matches(|c: char| c == '\u{feff}' || c.is_whitespace()).starts_with('<');
                    if locked.contains(&chapter_path) && !raw.as_ref().is_ok_and(is_page) {
                        return Err(Code::Locked.into());
                    }
                    let read = raw.and_then(|raw| epub_chapter(&raw, &chapter_path, &sheets, &mut archive, loose, &mut shown));
                    let (mut chapter, links) = match read {
                        Ok(read) => read,
                        // The others are worth reading without it.
                        Err(error) => {
                            book.missing += 1;
                            first_error.get_or_insert(error);
                            spine.push((chapter_path, None));
                            continue;
                        }
                    };
                    text += chapter.text.len();
                    if text > MOST_TEXT || shown > MOST_PICTURES {
                        return Err(Code::TooMuch.into());
                    }
                    // A heading printed in the chapter itself is the better title; the
                    // table of contents may list a whole part under the same file.
                    let heading = chapter.text.lines().next().unwrap_or("").trim() == chapter.title.trim();
                    if let Some(t) = titles.get(&chapter_path).filter(|_| chapter.title.is_empty() || !heading) {
                        chapter.title = t.clone();
                    }
                    if chapter.title.is_empty() {
                        chapter.title = format!("Глава {}", book.chapters.len() + 1);
                        chapter.unnamed = true;
                    }
                    if book.cover.is_none() && book.chapters.is_empty() {
                        book.cover = chapter.images.first().map(|im| im.data.clone());
                    }
                    let has_text = !chapter.text.trim().is_empty();
                    spine.push((chapter_path.clone(), has_text.then_some(book.chapters.len())));
                    if has_text {
                        let index = book.chapters.len();
                        let own = contents::of_chapter(&named, &chapter_path, index, &chapter);
                        if own.is_empty() {
                            // One that begins with a heading of its own is a chapter all the same.
                            let begins = chapter.forms.first().is_some_and(|form| form.from == 0 && (1..=3).contains(&form.heading));
                            let made = named.len() > 1 && !begins;
                            let level = book.toc.last().map_or(0, |last| last.level);
                            book.toc.push(TocEntry { title: chapter.title.clone(), chapter: index, offset: 0, level, made, unnamed: chapter.unnamed });
                        }
                        book.toc.extend(own);
                        book.chapters.push(chapter);
                        leads.push(links);
                    }
                }
            }
            let mut files: BTreeMap<&str, usize> = BTreeMap::new();
            let mut paths = Vec::with_capacity(book.chapters.len());
            for (path, index) in spine.iter().filter_map(|(path, index)| Some((path, (*index)?))) {
                files.entry(path).or_insert(index);
                paths.push(path);
            }
            let anchors: Vec<BTreeMap<String, usize>> = book.chapters.iter().map(|chapter| chapter.anchors.clone()).collect();
            beside::lead(&mut book.chapters, leads, |own, name| {
                let (file, anchor) = name.split_once('#').map_or((name, None), |(file, anchor)| (file, Some(anchor)));
                let chapter = if file.is_empty() { own } else { *files.get(resolve(paths[own], file).as_str())? };
                Some((chapter, anchor.map_or(Some(0), |id| anchors[chapter].get(&percent_decode(id)).copied())?))
            });
            if named.len() < 2 {
                book.toc = contents::from_headings(&book.chapters).unwrap_or(book.toc);
            }
            book.moon_chapters = crate::moon::chapter_map(&mut archive, &d, &spine).unwrap_or_default();
        }
        _ => return Err(Code::Unsupported.into()),
    }
    book.chapters.retain(|c| !c.text.trim().is_empty());
    if book.chapters.is_empty() {
        return Err(first_error.unwrap_or_else(|| Code::NoText.into()));
    }
    Ok(book)
}
pub fn sample() -> Book {
    Book{id:"sample-orbit-v1".into(),title:"Там, где начинается утро".into(),author:"Демонстрационная книга".into(),format:"ОБРАЗЕЦ".into(),cover:None,source:None,filename:None,moon_chapters:vec![],dropbox_hash:None,description:String::new(),size:0,toc:vec![],meta:None,parser:PARSER,missing:0,chapters:vec![Chapter{title:"Глава 1. Открытое окно".into(),text:"Это короткий образец, написанный для этой читалки. Добавьте свою книгу, чтобы продолжить чтение здесь и сохранить прогресс на других устройствах.\n\nУтром город был особенно тихим. На столе лежала раскрытая книга, а за окном медленно светлело небо. Казалось, что у этого дня нет никаких планов — только время для нескольких страниц.\n\nОна придвинула кресло к окну. Вдалеке прошёл первый трамвай. На полях осталось маленькое замечание: иногда самый важный путь начинается с паузы.\n\nМожно читать без подключения к сети. Каждая новая позиция сначала сохраняется на этом компьютере. Облако и ваш сервер получают её только после подключения в настройках.\n\n".repeat(12),..Chapter::default()}]}
}

fn node_text(n: roxmltree::Node<'_, '_>) -> String {
    n.descendants()
        .filter(|n| n.is_text())
        .filter_map(|n| n.text())
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn image_href<'a>(n: roxmltree::Node<'a, 'a>) -> Option<&'a str> {
    n.attributes()
        .find(|a| matches!(a.name(), "href" | "src"))
        .map(|a| a.value())
}
/// The chapters of an FB2 book as they come out of its sections.
#[derive(Default)]
struct Sections<'a> {
    pictures: Option<&'a BTreeMap<String, String>>,
    chapters: Vec<Chapter>,
    /// The links of every chapter, and what they can lead to: the names of sections, paragraphs, notes.
    leads: Vec<Vec<beside::Lead>>,
    places: BTreeMap<String, (usize, usize)>,
    /// The names of the sections, each at its first chapter.
    toc: Vec<TocEntry>,
    /// Bytes of the pictures, as often as they are shown.
    shown: usize,
}

/// A section that is being read.
struct Section<'a, 'i> {
    n: roxmltree::Node<'a, 'i>,
    children: roxmltree::Children<'a, 'i>,
    /// How many chapters there were before it.
    first: usize,
    /// Its words since the last section in it.
    chapter: Chapter,
    beside: beside::Beside,
    /// Its own name, how deep it lies, and whether the contents have it.
    name: Option<String>,
    level: u8,
    told: bool,
    /// The file has no title for it: the one of its chapter is only a number for the list.
    nameless: bool,
}

impl Sections<'_> {
    /// Sections may lie in each other as deep as they like: they are followed by hand and not by a function that calls itself.
    fn read(&mut self, body: roxmltree::Node<'_, '_>, main: bool) {
        let mut open = vec![self.begin(body, 0)];
        // The first body is the book itself, and has its title; the others are its notes.
        open[0].told = main;
        // One line for all of them: "1", "2", "3" are no chapters.
        let notes = matches!(body.attribute("name"), Some("notes" | "footnotes" | "comments"));
        while let Some(top) = open.last_mut() {
            let Some(child) = top.children.next() else {
                self.push(&mut open);
                let Some(done) = open.pop() else { return };
                // A section is where its first words are.
                if let Some(id) = done.n.attribute("id").filter(|_| self.chapters.len() > done.first) {
                    self.places.entry(id.into()).or_insert((done.first, 0));
                }
                continue;
            };
            if !child.is_element() || child.has_tag_name("title") {
                continue;
            }
            if child.has_tag_name("section") {
                let named = top.name.is_some() && !(main && top.n == body);
                let level = (top.level + u8::from(named)).min(9);
                self.push(&mut open);
                let section = self.begin(child, level);
                open.push(Section { name: section.name.filter(|_| !notes), ..section });
            } else {
                let (pictures, shown) = (self.pictures, &mut self.shown);
                let mut load = |s: &str| {
                    let picture = pictures?.get(s.trim_start_matches('#'))?;
                    *shown += picture.len();
                    (*shown <= MOST_PICTURES).then(|| picture.clone())
                };
                xml_content(child, &mut top.chapter, &mut load, &mut None, &beside::Sheets::default(), &mut top.beside);
            }
        }
    }

    fn begin<'a, 'i>(&self, n: roxmltree::Node<'a, 'i>, level: u8) -> Section<'a, 'i> {
        let first = self.chapters.len();
        let name = n.children().find(|n| n.has_tag_name("title")).map(node_text).filter(|s| !s.is_empty());
        let unnamed = name.is_none();
        let title = name.clone().unwrap_or_else(|| format!("Часть {}", first + 1));
        // Notes often have no title over them.
        let name = name.or_else(|| match n.attribute("name").filter(|_| n.has_tag_name("body"))? {
            "notes" | "footnotes" => Some("Примечания".into()),
            "comments" => Some("Комментарии".into()),
            _ => None,
        });
        let chapter = Chapter { title, unnamed, ..Chapter::default() };
        let nameless = name.is_none();
        Section { n, children: n.children(), first, chapter, beside: beside::Beside::default(), name, level, told: false, nameless }
    }

    /// Makes a chapter of the words of the last section, if there are any.
    fn push(&mut self, open: &mut [Section<'_, '_>]) {
        let Some((own, around)) = open.split_last_mut() else { return };
        own.chapter.text.truncate(own.chapter.text.trim_end().len());
        if own.chapter.text.trim().is_empty() {
            // What was told of spaces does not belong to the words that follow.
            own.beside.forms.finish("");
            own.beside.finish("");
            return;
        }
        let index = self.chapters.len();
        // Names of sections without words of their own stand over the first chapter in them.
        for section in around.iter_mut().filter(|section| !section.told) {
            section.told = true;
            // The name of notes may be ours.
            let unnamed = section.chapter.unnamed;
            // "Chapter 1" may have its words only in scenes without a name: the first of them is where it begins.
            if let Some(title) = section.name.as_ref().filter(|_| own.nameless) {
                own.chapter.title.clone_from(title);
                own.chapter.unnamed = unnamed;
            }
            self.toc.extend(section.name.clone().map(|title| TocEntry { title, chapter: index, level: section.level, unnamed, ..TocEntry::default() }));
        }
        own.told = true;
        let (title, unnamed) = (own.chapter.title.clone(), own.chapter.unnamed);
        self.toc.extend(own.name.clone().map(|title| TocEntry { title, chapter: index, level: own.level, unnamed, ..TocEntry::default() }));
        let mut chapter = std::mem::replace(&mut own.chapter, Chapter { title, unnamed, ..Chapter::default() });
        chapter.forms = own.beside.forms.finish(&chapter.text);
        let (runs, leads) = own.beside.finish(&chapter.text);
        chapter.runs = runs;
        for (id, offset) in &chapter.anchors {
            self.places.entry(id.clone()).or_insert((index, *offset));
        }
        self.leads.push(leads);
        self.chapters.push(chapter);
    }
}
/// The cover image of an EPUB package: the item marked `cover-image`, or the
/// one named by `<meta name="cover">`.
pub(crate) fn epub_cover_href<'a>(d: &'a roxmltree::Document) -> Option<&'a str> {
    let cover_id = d
        .descendants()
        .find(|n| n.has_tag_name("meta") && n.attribute("name") == Some("cover"))
        .and_then(|n| n.attribute("content"));
    d.descendants()
        .find(|n| {
            n.has_tag_name("item")
                && (n
                    .attribute("properties")
                    .unwrap_or("")
                    .split_whitespace()
                    .any(|s| s == "cover-image")
                    || cover_id.is_some_and(|id| n.attribute("id") == Some(id)))
        })
        .and_then(|n| n.attribute("href"))
}

/// The first picture of the first chapter of an EPUB, by its name in the archive: what the
/// parser takes for the cover of a book that names none.
pub(crate) fn epub_first_picture<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>, d: &roxmltree::Document, root: &str,
) -> Option<String> {
    let id = d.descendants().find(|n| n.has_tag_name("itemref"))?.attribute("idref")?;
    let href = d.descendants().find(|n| n.has_tag_name("item") && n.attribute("id") == Some(id))?.attribute("href")?;
    let path = resolve(root, href);
    let raw = entry(archive, &path).ok()?;
    let text = xml_text(&raw);
    let chapter = xml(&text).ok()?;
    let picture = chapter.descendants().find(|n| matches!(n.tag_name().name(), "img" | "image"))?;
    Some(resolve(&path, image_href(picture)?))
}

/// Title and author of an EPUB package, if it names them.
pub(crate) fn epub_names(d: &roxmltree::Document) -> (Option<String>, Option<String>) {
    let find = |tag: &str| {
        d.descendants()
            .find(|n| n.tag_name().name() == tag)
            .and_then(|n| n.text())
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
    };
    (find("title"), find("creator"))
}

/// Series and subjects of an EPUB package: the calibre meta tags, or the
/// EPUB 3 collection with its position.
pub(crate) fn epub_meta(d: &roxmltree::Document) -> FileMeta {
    let metas = || d.descendants().filter(|n| n.tag_name().name() == "meta");
    let named = |name: &str| {
        metas()
            .find(|n| n.attribute("name") == Some(name))
            .and_then(|n| n.attribute("content"))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    let mut series = named("calibre:series");
    let mut series_index = named("calibre:series_index").and_then(|s| crate::catalog::parse_index(&s));
    if series.is_none() {
        if let Some(collection) = metas().find(|n| {
            n.attribute("property") == Some("belongs-to-collection")
                && n.text().is_some_and(|t| !t.trim().is_empty())
        }) {
            series = collection.text().map(|t| t.trim().to_owned());
            let refines = collection.attribute("id").map(|id| format!("#{id}"));
            series_index = metas()
                .find(|n| {
                    n.attribute("property") == Some("group-position")
                        && refines.is_some()
                        && n.attribute("refines") == refines.as_deref()
                })
                .and_then(|n| n.text())
                .and_then(crate::catalog::parse_index);
        }
    }
    let subjects = d
        .descendants()
        .filter(|n| n.tag_name().name() == "subject")
        .filter_map(|n| n.text())
        .collect::<Vec<_>>()
        .join(",");
    FileMeta {
        series_index: series.as_ref().and(series_index),
        series,
        tags: crate::catalog::parse_tags(&subjects),
    }
}

/// Series of an FB2 book: `<sequence name="…" number="…"/>` of the book
/// itself (title-info), else of the edition (publish-info).
fn fb2_meta(doc: &roxmltree::Document) -> FileMeta {
    let sequence = ["title-info", "publish-info"].iter().find_map(|section| {
        doc.descendants()
            .find(|n| n.tag_name().name() == *section)?
            .descendants()
            .find(|n| {
                n.tag_name().name() == "sequence"
                    && n.attribute("name").is_some_and(|s| !s.trim().is_empty())
            })
    });
    FileMeta {
        series: sequence.and_then(|n| n.attribute("name")).map(|s| s.trim().to_owned()),
        series_index: sequence
            .and_then(|n| n.attribute("number"))
            .and_then(crate::catalog::parse_index),
        tags: Vec::new(),
    }
}

/// Reads only the series and tags of a book file, for books imported before
/// they were read. TXT and Markdown have none.
pub fn read_meta(filename: &str, bytes: &[u8]) -> Result<FileMeta, Trouble> {
    let opened = packed::open(filename, bytes)?;
    let bytes = &*opened.bytes;
    match opened.kind {
        "epub" => {
            let mut archive =
                zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(unreadable)?;
            let (_, opf) = epub_package(&mut archive)?;
            Ok(epub_meta(&xml(&opf)?))
        }
        "fb2" => {
            let source = sound(encoding::xml(bytes)?)?;
            Ok(fb2_meta(&xml(&source)?))
        }
        _ => Ok(FileMeta::default()),
    }
}

/// Parses book XML. A DOCTYPE line is ordinary in EPUB files, not an error.
pub(crate) fn xml(text: &str) -> Result<roxmltree::Document<'_>, Trouble> {
    let parse = || {
        let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
        roxmltree::Document::parse_with_options(text, options).map_err(unreadable)
    };
    match depth(text, false) {
        deep if deep <= SHALLOW => parse(),
        deep if deep <= DEEPEST => apart(parse)?,
        _ => Err(unreadable(TOO_DEEP)),
    }
}

/// The same text when it can be parsed, otherwise mended as far as that goes.
fn sound(text: Cow<'_, str>) -> Result<Cow<'_, str>, Trouble> {
    let Err(error) = xml(&text).map(drop) else { return Ok(text) };
    let mended = mend::mended(&text);
    xml(&mended).map_err(|_| error)?;
    Ok(mended.into())
}

/// Does work that calls itself for every element in another one, on a thread with room for that.
fn apart<T: Send>(work: impl FnOnce() -> T + Send) -> Result<T, Trouble> {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(ROOM).spawn_scoped(scope, work).map_err(|e| Trouble::new(Code::Inner).because(e))?;
        thread.join().map_err(|_| unreadable("a file on which the parser breaks"))
    })
}

/// The ">" that ends a tag: in the value of an attribute it is a sign like any other, <img alt="->"/>.
fn end_of_tag(rest: &str) -> Option<usize> {
    let mut quote = None;
    rest.bytes().position(|byte| {
        match quote {
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            Some(open) if open == byte => quote = None,
            _ => {}
        }
        quote.is_none() && byte == b'>'
    })
}

/// How many elements of a document lie in each other, at least. In a page of HTML many are never closed.
fn depth(text: &str, html: bool) -> usize {
    const ALONE: [&str; 20] = [
        "br", "img", "hr", "input", "meta", "link", "col", "area", "base", "wbr", "p", "li", "dt", "dd", "tr", "td", "th", "option", "embed", "param",
    ];
    // Every one takes three letters or more: most chapters are too short.
    if text.len() < SHALLOW * 3 {
        return 0;
    }
    let (mut now, mut most) = (0_usize, 0);
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        // In a declaration or a remark of the document a quotation mark is a sign like any other.
        let end = if html || rest.starts_with(['!', '?']) { rest.find('>') } else { end_of_tag(rest) }.unwrap_or(rest.len());
        if rest.starts_with("!--") {
            rest = rest.split_once("-->").map_or("", |(_, after)| after);
        } else if rest.starts_with("![CDATA[") {
            rest = rest.split_once("]]>").map_or("", |(_, after)| after);
        } else if rest.starts_with(['!', '?']) || rest[..end].ends_with('/') {
            rest = &rest[end..];
        } else {
            let closes = rest.starts_with('/');
            let name = rest[..end].trim_start_matches('/').split(|c: char| c.is_whitespace()).next().unwrap_or("");
            if !html || !ALONE.iter().any(|alone| alone.eq_ignore_ascii_case(name)) {
                now = if closes { now.saturating_sub(1) } else { now + 1 };
                most = most.max(now);
            }
            rest = &rest[end..];
        }
    }
    most
}

/// Replaces HTML named entities, which XML itself does not define.
fn xml_text(raw: &str) -> std::borrow::Cow<'_, str> {
    const NAMES: [(&str, char); 26] = [
        ("nbsp", '\u{a0}'),
        ("shy", '\u{ad}'),
        ("mdash", '\u{2014}'),
        ("ndash", '\u{2013}'),
        ("hellip", '\u{2026}'),
        ("laquo", '\u{ab}'),
        ("raquo", '\u{bb}'),
        ("ldquo", '\u{201c}'),
        ("rdquo", '\u{201d}'),
        ("bdquo", '\u{201e}'),
        ("lsquo", '\u{2018}'),
        ("rsquo", '\u{2019}'),
        ("sbquo", '\u{201a}'),
        ("copy", '\u{a9}'),
        ("reg", '\u{ae}'),
        ("trade", '\u{2122}'),
        ("deg", '\u{b0}'),
        ("times", '\u{d7}'),
        ("middot", '\u{b7}'),
        ("bull", '\u{2022}'),
        ("sect", '\u{a7}'),
        ("para", '\u{b6}'),
        ("euro", '\u{20ac}'),
        ("ensp", '\u{2002}'),
        ("emsp", '\u{2003}'),
        ("thinsp", '\u{2009}'),
    ];
    if !raw.contains('&') {
        return raw.into();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = rest.bytes().skip(1).take(9).position(|byte| byte == b';').and_then(|end| {
            let name = &rest[1..=end];
            NAMES
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, c)| (*c, end + 2))
        });
        match known {
            Some((c, used)) => {
                out.push(c);
                rest = &rest[used..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.into()
}

/// Line breaks a tag puts between its content and the text around it.
fn boundary(tag: &str) -> usize {
    match tag {
        "li" | "tr" | "dt" | "dd" | "v" => 1,
        "p" | "div" | "section" | "article" | "aside" | "header" | "footer" | "nav" | "h1"
        | "h2" | "h3" | "h4" | "h5" | "h6" | "title" | "subtitle" | "blockquote" | "table"
        | "ul" | "ol" | "dl" | "figure" | "figcaption" | "pre" | "hr" | "epigraph" | "poem"
        | "stanza" | "text-author" | "annotation" | "empty-line" => 2,
        _ => 0,
    }
}

fn separate(text: &mut String, lines: usize) {
    while text.ends_with(' ') {
        text.pop();
    }
    if text.is_empty() {
        return;
    }
    let have = text.chars().rev().take_while(|c| *c == '\n').count();
    for _ in have..lines {
        text.push('\n');
    }
}

/// What is to be done next in a document that is read from its beginning to its end.
enum Step<'a, 'i> {
    Enter(roxmltree::Node<'a, 'i>),
    /// The end of an element: how letters were set around it, and its number among the forms.
    Leave(roxmltree::Node<'a, 'i>, beside::Style, Option<usize>, Option<usize>),
}

/// Collects readable text the way a browser would: runs of whitespace become
/// one space and blocks are separated by an empty line. An image occupies one
/// Unicode scalar, so pagination can advance past image-only pages.
/// Elements may lie in each other as deep as they like.
fn xml_content(
    n: roxmltree::Node<'_, '_>,
    c: &mut Chapter,
    load: &mut impl FnMut(&str) -> Option<String>,
    moon: &mut Option<&mut Models>,
    sheets: &beside::Sheets,
    beside: &mut beside::Beside,
) {
    let mut steps = vec![Step::Enter(n)];
    while let Some(step) = steps.pop() {
        let n = match step {
            Step::Enter(n) => n,
            Step::Leave(n, style, link, form) => {
                let tag = n.tag_name().name();
                (beside.style, beside.link) = (style, link);
                beside.forms.leave(n, form, c.text.len());
                if let Some(models) = moon {
                    let at = c.text.chars().count();
                    let moon_tag = tag.to_ascii_lowercase();
                    models.iter_mut().for_each(|m| m.end(&moon_tag, at));
                }
                let lines = boundary(tag);
                if lines > 0 {
                    separate(&mut c.text, lines);
                }
                continue;
            }
        };
        if n.is_text() {
            let before = c.text.len();
            // Moon+ Reader sees the same source characters; each is paired with
            // the offset it has (or would have had) in our text.
            let mut pairs = moon.is_some().then(Vec::new);
            let mut at = pairs.as_ref().map_or(0, |_| c.text.chars().count());
            let program = beside.forms.in_program();
            for ch in n.text().unwrap_or("").chars() {
                let space = matches!(ch, ' ' | '\n' | '\t' | '\r');
                if let Some(pairs) = &mut pairs {
                    pairs.push((ch, at));
                }
                if program {
                    beside.forms.typed(ch, c.text.len());
                }
                if !space {
                    c.text.push(ch);
                    at += 1;
                } else if !c.text.is_empty() && !c.text.ends_with([' ', '\n']) {
                    c.text.push(' ');
                    at += 1;
                }
            }
            beside.grew(before..c.text.len());
            if let (Some(models), Some(pairs)) = (moon.as_mut(), pairs) {
                models.iter_mut().for_each(|m| m.characters(&pairs));
            }
            continue;
        }
        let tag = n.tag_name().name();
        if matches!(tag, "head" | "script" | "style") {
            continue;
        }
        let lines = boundary(tag);
        if let Some(models) = moon {
            let at = c.text.chars().count();
            let moon_tag = tag.to_ascii_lowercase();
            models.iter_mut().for_each(|m| m.start(&moon_tag, at));
        }
        if tag == "br" {
            separate(&mut c.text, 0);
            if !c.text.is_empty() {
                c.text.push('\n');
            }
        } else if lines > 0 {
            separate(&mut c.text, lines);
        }
        // The old way to name a place: <a name="chapter2">.
        for id in [n.attribute("name").filter(|_| tag == "a"), n.attribute("id")].into_iter().flatten() {
            c.anchors.insert(id.into(), c.text.chars().count());
        }
        if matches!(tag, "image" | "img") {
            if let Some(models) = moon {
                let at = c.text.chars().count();
                models.iter_mut().for_each(|m| m.image(at));
            }
            if let Some(data) = image_href(n).and_then(&mut *load) {
                c.images.push(Illustration {
                    offset: c.text.chars().count(),
                    data,
                    alt: n.attribute("alt").unwrap_or("Иллюстрация").into(),
                });
                c.text.push('\u{fffc}');
            } else {
                c.text
                    .push_str(n.attribute("alt").unwrap_or("[Изображение недоступно]"));
            }
            continue;
        }
        let form = beside.forms.enter(n, sheets, c.text.len());
        steps.push(Step::Leave(n, beside.style, beside.link, form));
        beside.style = sheets.style(n, beside.style);
        if let Some(href) = image_href(n).filter(|_| tag == "a") {
            beside.link = Some(beside.targets.len());
            beside.targets.push(href.to_owned());
        }
        let first = steps.len();
        steps.extend(n.children().map(Step::Enter));
        steps[first..].reverse();
    }
}
pub(crate) fn resolve(from: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or(href);
    let decoded = percent_decode(href);
    let base = from.rsplit_once('/').map(|(a, _)| a).unwrap_or("");
    let joined = if decoded.starts_with('/') {
        decoded.trim_start_matches('/').to_string()
    } else if base.is_empty() {
        decoded
    } else {
        format!("{base}/{decoded}")
    };
    let mut parts = vec![];
    for part in joined.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            _ => parts.push(part),
        }
    }
    parts.join("/")
}
pub(crate) fn entry<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<String, Trouble> {
    let name = called(archive, name).unwrap_or_else(|| name.to_owned());
    let file = archive.by_name(&name).map_err(unreadable)?;
    if file.size() > 15_000_000 {
        return Err(unreadable("a chapter of more than 15 MB"));
    }
    let mut raw = Vec::new();
    file.take(15_000_001).read_to_end(&mut raw).map_err(unreadable)?;
    if let Cow::Owned(text) = encoding::xml(&raw)? {
        return Ok(text);
    }
    String::from_utf8(raw).map_err(unreadable)
}
/// How a file is called in the archive: as the book says, or the same in other capitals. On the
/// computer where such a book was made nobody saw a difference.
fn called<R: Read + std::io::Seek>(archive: &zip::ZipArchive<R>, name: &str) -> Option<String> {
    if archive.index_for_name(name).is_some() {
        return Some(name.to_owned());
    }
    let small = |name: &str| name.chars().flat_map(char::to_lowercase).collect::<String>();
    let wanted = small(name);
    archive.file_names().find(|other| other.len().abs_diff(name.len()) < 8 && small(other) == wanted).map(str::to_owned)
}

/// Whether a book calls its chapters in other capitals than its archive does. Before parser 4 it could not be read at all, so its
/// pictures may be looked for in the same way: in a book whose chapters are found, a picture that was missing has to stay missing,
/// or the text would be another one.
fn other_letters<R: Read + std::io::Seek>(archive: &zip::ZipArchive<R>, d: &roxmltree::Document, package: &str) -> bool {
    let files: BTreeMap<&str, &str> = d
        .descendants()
        .filter(|n| n.has_tag_name("item"))
        .filter_map(|n| Some((n.attribute("id")?, n.attribute("href")?)))
        .collect();
    let chapters = d.descendants().filter(|n| n.has_tag_name("itemref")).filter_map(|n| files.get(n.attribute("idref")?));
    let mut unknown = chapters.map(|href| resolve(package, href)).filter(|path| archive.index_for_name(path).is_none());
    unknown.any(|path| called(archive, &path).is_some())
}

/// The files of an EPUB that only the program of a shop can open. Letters that are merely hidden from copying stand in the same list.
fn locked_files<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>) -> std::collections::BTreeSet<String> {
    let Ok(list) = entry(archive, "META-INF/encryption.xml") else { return Default::default() };
    let Ok(doc) = xml(&list) else { return Default::default() };
    let files = doc.descendants().filter(|n| n.has_tag_name("CipherReference")).filter_map(|n| n.attribute("URI"));
    files.map(|file| resolve("", file)).collect()
}

fn percent_decode(s: &str) -> String {
    let mut v = vec![];
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) =
                u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16)
            {
                v.push(x);
                i += 3;
                continue;
            }
        }
        v.push(b[i]);
        i += 1;
    }
    String::from_utf8(v).unwrap_or_else(|_| s.into())
}
/// `loose`: also under a name in other capitals.
fn zip_image(a: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str, loose: bool) -> Option<String> {
    use base64::Engine;
    let other = if loose { called(a, name) } else { None };
    let f = a.by_name(other.as_deref().unwrap_or(name)).ok()?;
    if f.size() > 12_000_000 {
        return None;
    }
    let mut b = vec![];
    f.take(12_000_001).read_to_end(&mut b).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(b))
}
fn epub_chapter(
    raw: &str,
    path: &str,
    sheets: &beside::Sheets,
    a: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>,
    loose: bool,
    shown: &mut usize,
) -> Result<(Chapter, Vec<beside::Lead>), Trouble> {
    let mut load = |href: &str| {
        let picture = zip_image(a, &resolve(path, href), loose).filter(|_| *shown <= MOST_PICTURES)?;
        *shown += picture.len();
        Some(picture)
    };
    let (chapter, _, leads) = parse_chapter(raw, &mut load, None, sheets)?;
    Ok((chapter, leads))
}

/// The style sheets of an EPUB. One that cannot be read says nothing.
fn epub_sheets(archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, d: &roxmltree::Document, root: &str) -> beside::Sheets {
    let mut sheets = beside::Sheets::default();
    let items = d.descendants().filter(|n| n.has_tag_name("item") && n.attribute("media-type") == Some("text/css"));
    let (mut read, mut size) = (std::collections::BTreeSet::new(), 0);
    for path in items.filter_map(|n| n.attribute("href")).map(|href| resolve(root, href)) {
        if size > MOST_STYLE || !read.insert(path.clone()) {
            continue;
        }
        if let Ok(css) = entry(archive, &path) {
            size += css.len();
            sheets.read(&css);
        }
    }
    sheets
}

/// Returns the chapter, whether its markup was parsed as XML, and where its links lead.
fn parse_chapter(
    raw: &str,
    load: &mut impl FnMut(&str) -> Option<String>,
    mut moon: Option<&mut Models>,
    sheets: &beside::Sheets,
) -> Result<(Chapter, bool, Vec<beside::Lead>), Trouble> {
    let mut c = Chapter::default();
    let fixed = xml_text(raw);
    let Ok(doc) = xml(&fixed) else {
        match plain(raw) {
            Ok(text) => {
                c.text = text;
                soup::tidy(&mut c);
            }
            // Before parser 4 this was the end of the program.
            Err(error) => {
                let mended = mend::mended(raw);
                if mended.is_empty() || xml(&mended).is_err() {
                    return Err(error);
                }
                let (chapter, _, leads) = parse_chapter(&mended, load, None, sheets)?;
                return Ok((chapter, false, leads));
            }
        }
        return Ok((c, false, Vec::new()));
    };
    c.title = doc
        .descendants()
        .find(|n| matches!(n.tag_name().name(), "h1" | "h2" | "h3"))
        .or_else(|| doc.descendants().find(|n| n.has_tag_name("title")))
        .map(node_text)
        .unwrap_or_default();
    let body = doc
        .descendants()
        .find(|n| n.has_tag_name("body"))
        .unwrap_or(doc.root_element());
    let mut beside = beside::Beside::default();
    xml_content(body, &mut c, load, &mut moon, sheets, &mut beside);
    c.text.truncate(c.text.trim_end().len());
    c.forms = beside.forms.finish(&c.text);
    let (runs, leads) = beside.finish(&c.text);
    c.runs = runs;
    if let Some(models) = moon {
        let len = c.text.chars().count();
        models.iter_mut().for_each(|m| m.finish(len));
    }
    Ok((c, true, leads))
}

/// Size of what Moon+ Reader treats as the chapter HTML: the body contents.
fn body_units(raw: &str) -> usize {
    let lower = raw.to_ascii_lowercase();
    let Some(open) = lower.find("<body") else {
        return raw.encode_utf16().count();
    };
    let start = lower[open..].find('>').map_or(open, |i| open + i + 1);
    let end = lower[start..].find("</body>").map_or(raw.len(), |i| start + i);
    raw[start..end].encode_utf16().count()
}

#[cfg(test)]
pub fn chapter_with_models(raw: &str) -> (Chapter, Option<Box<Models>>) {
    let mut models = Box::new(crate::moon::Model::all());
    let (chapter, parsed, _) = parse_chapter(raw, &mut |_| None, Some(&mut models), &beside::Sheets::default()).unwrap();
    (chapter, parsed.then_some(models))
}

pub(crate) fn epub_package<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Result<(String, String), Trouble> {
    let container = sound(entry(archive, "META-INF/container.xml")?.into())?;
    let c = xml(&container)?;
    let root = c
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or_else(|| unreadable("no package in the container"))?
        .to_string();
    let opf = sound(entry(archive, &root)?.into())?.into_owned();
    Ok((root, opf))
}

/// The text of every chapter with its Moon+ Reader text models.
pub type MoonModels = Vec<(String, Option<Box<Models>>)>;

/// Every text chapter of an EPUB, in import order, with its Moon+ Reader
/// text models. Image bytes are not read; only their presence matters.
pub fn moon_models(bytes: &[u8]) -> Result<MoonModels, Trouble> {
    // Also one that lies in another zip file.
    let bytes = &*packed::open("a.zip", bytes)?.bytes;
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(unreadable)?;
    let (root, opf) = epub_package(&mut archive)?;
    let d = xml(&opf)?;
    let loose = other_letters(&archive, &d, &root);
    let mut out = Vec::new();
    for item in d.descendants().filter(|n| n.has_tag_name("itemref")) {
        let id = item.attribute("idref").unwrap_or("");
        let Some(href) = d
            .descendants()
            .find(|n| n.has_tag_name("item") && n.attribute("id") == Some(id))
            .and_then(|n| n.attribute("href"))
        else {
            continue;
        };
        let path = resolve(&root, href);
        let mut models = Box::new(crate::moon::Model::all());
        let read = entry(&mut archive, &path).and_then(|raw| {
            let mut load = |href: &str| {
                let name = resolve(&path, href);
                let other = if loose { called(&archive, &name) } else { None };
                archive
                    .by_name(other.as_deref().unwrap_or(&name))
                    .ok()
                    .filter(|f| f.size() <= 12_000_000)
                    .map(|_| String::new())
            };
            let read = parse_chapter(&raw, &mut load, Some(&mut models), &beside::Sheets::default());
            Ok((read?, raw))
        });
        // As the import does: without the chapters that cannot be read.
        let Ok(((chapter, parsed, _), raw)) = read else { continue };
        if !chapter.text.trim().is_empty() {
            let usable = parsed && body_units(&raw) <= crate::moon::SPLIT_LIMIT;
            out.push((chapter.text, usable.then_some(models)));
        }
    }
    Ok(out)
}

pub fn text_revision<'a>(chapters: impl Iterator<Item = &'a str>) -> String {
    let mut hash = Sha256::new();
    for text in chapters {
        hash.update((text.len() as u64).to_le_bytes());
        hash.update(text.as_bytes());
    }
    format!("orbit-text-sha256:{:x}", hash.finalize())
}

/// Finds in `new` the place that reads like `old` does at `offset`. Used when a
/// book is re-read by a newer text extraction and saved positions must follow.
pub fn relocate(old: &str, offset: usize, new: &str) -> usize {
    if offset == 0 {
        return 0;
    }
    let find = |loosely| find_again(old, offset, new, loosely);
    find(false).or_else(|| find(true)).unwrap_or_else(|| share(old, offset, new))
}

/// The place that is as far into the new text as the old one was into the old text.
pub(crate) fn share(old: &str, offset: usize, new: &str) -> usize {
    let length = new.chars().count();
    (offset * length / old.chars().count().max(1)).min(length)
}

/// Where the words that stand in `old` at `offset` are in `new`; None when they are not there.
/// `loosely` the first of them are enough, near the place where they are expected.
pub(crate) fn find_again(old: &str, offset: usize, new: &str, loosely: bool) -> Option<usize> {
    let needle: Vec<char> = old
        .chars()
        .skip(offset)
        .filter(|c| c.is_alphanumeric())
        .take(24)
        .collect();
    let hay: Vec<(usize, char)> = new
        .chars()
        .enumerate()
        .filter(|(_, c)| c.is_alphanumeric())
        .collect();
    let guess = share(old, offset, new);
    if needle.len() < 6 || hay.len() < needle.len() {
        return None;
    }
    let nearest = |needle: &[char]| {
        (0..=hay.len() - needle.len())
            .filter(|&i| hay[i..i + needle.len()].iter().map(|(_, c)| c).eq(needle.iter()))
            .min_by_key(|&i| hay[i].0.abs_diff(guess))
    };
    // Something may be different right behind the place. Not from anywhere: a few words are
    // found more than once.
    let around = 3000.max(hay.len() / 50);
    let first_words = |length: usize| {
        let short = needle.get(..length)?;
        nearest(short).filter(|&i| hay[i].0.abs_diff(guess) <= around)
    };
    let found = if loosely { first_words(14).or_else(|| first_words(8))? } else { nearest(&needle)? };
    let chars: Vec<char> = new.chars().collect();
    let mut at = hay[found].0;
    // The signs the place began with come along, whatever spaces are between: a dash, a picture.
    let signs: Vec<char> = old.chars().skip(offset).take_while(|c| !c.is_alphanumeric()).filter(|c| !c.is_whitespace()).collect();
    for sign in signs.iter().rev() {
        match chars[..at].iter().rposition(|c| !c.is_whitespace()) {
            Some(before) if chars[before] == *sign => at = before,
            _ => break,
        }
    }
    // Keep an opening dash or quote together with its word.
    while at > 0 && !chars[at - 1].is_whitespace() && !chars[at - 1].is_alphanumeric() {
        at -= 1;
    }
    Some(at)
}

#[doc(hidden)]
pub mod golden {
    //! Fixed books whose extracted text must never change: reading positions
    //! and bookmarks on every device are offsets into exactly this text.
    //! The EPUB doubles as the sample book of the Android app.
    use super::*;
    use std::io::Write;

    pub fn epub() -> Vec<u8> {
        let files: [(&str, String); 9] = [
            ("META-INF/container.xml", "<container><rootfiles><rootfile full-path=\"OPS/book.opf\"/></rootfiles></container>".into()),
            ("OPS/book.opf", "<package><metadata><title>Golden EPUB</title><creator>Orbit Tests</creator><description>&lt;p&gt;A fixed &lt;b&gt;book&lt;/b&gt;.&lt;/p&gt;</description></metadata><manifest><item id=\"intro\" href=\"text/intro.xhtml\"/><item id=\"empty\" href=\"text/empty.xhtml\"/><item id=\"one\" href=\"text/one.xhtml\"/><item id=\"two\" href=\"text/two%20b.xhtml\"/><item id=\"bad\" href=\"text/bad.xhtml\"/><item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/><item id=\"pic\" href=\"img/pic.png\"/></manifest><spine><itemref idref=\"intro\"/><itemref idref=\"empty\"/><itemref idref=\"one\"/><itemref idref=\"two\"/><itemref idref=\"bad\"/></spine></package>".into()),
            ("OPS/toc.ncx", "<ncx><navMap><navPoint><navLabel><text>Вступление</text></navLabel><content src=\"text/intro.xhtml\"/></navPoint><navPoint><navLabel><text>Глава первая</text></navLabel><content src=\"text/one.xhtml\"/><navPoint><navLabel><text>Письмо</text></navLabel><content src=\"text/one.xhtml#letter\"/></navPoint></navPoint><navPoint><navLabel><text>Глава  вторая</text></navLabel><content src=\"text/two%20b.xhtml\"/></navPoint></navMap></ncx>".into()),
            ("OPS/text/intro.xhtml", "<?xml version=\"1.0\"?>\n<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.1//EN\" \"http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd\">\n<html><head><title>Skipped</title><style>p { margin: 0 }</style></head><body>\n  <div class=\"t\"><p>Вступление&nbsp;&mdash; короткое.</p>\n  <p>Мягкий пере\u{ad}нос, &laquo;кавычки&raquo; и&hellip; &amp; амперсанд.</p></div>\n</body></html>".into()),
            ("OPS/text/empty.xhtml", "<html><body>  \n <p> </p></body></html>".into()),
            ("OPS/text/one.xhtml", format!("<html><body>\n<h1 id=\"top\">Глава первая</h1>\n<p>Первый   абзац\n\tс  разрывами.<br/>После переноса строки.</p>\n<img src=\"../img/pic.png\" alt=\"Картинка\"/>\n<p>{}</p>\n<blockquote id=\"letter\"><p>Дорогой друг!</p><p>Пишу тебе \u{1f600} издалека.</p></blockquote>\n<ul><li>раз</li><li>два</li></ul>\n<table><tr><td>a</td><td>b</td></tr><tr><td>c</td><td>d</td></tr></table>\n<hr/>\n<pre>  код\n  ещё</pre>\n<p>Нет картинки: <img src=\"missing.png\" alt=\"[нет]\"/> и <img src=\"gone.png\"/>.</p>\n<h2>Раздел</h2><p>Конец главы.</p>\n</body></html>", "Слово за словом идёт строка. ".repeat(30)),
            ),
            ("OPS/text/two b.xhtml", "<html><body><section><h3>Глава вторая</h3><div>Текст в блоке<div>вложенный</div>хвост</div><dl><dt>Термин</dt><dd>Описание</dd></dl><figure><figcaption>Подпись</figcaption></figure><p><span>Встроенный</span> <em>курсив</em><script>var x = 1;</script>.</p></section></body></html>".into()),
            ("OPS/text/bad.xhtml", "<html><body><p>Незакрытый <b>тег<p>Вторая строка &amp; всё &unknown; &nbsp;конец</body></html>".into()),
            ("OPS/img/pic.png", "not really a png".into()),
        ];
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    pub fn fb2() -> Vec<u8> {
        r##"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns:l="http://www.w3.org/1999/xlink"><description><title-info><book-title>Golden FB2</book-title><author><first-name>Орбит</first-name><last-name>Тестов</last-name></author><annotation><p>Короткая   аннотация.</p></annotation><coverpage><image l:href="#cover.png"/></coverpage></title-info></description>
<body>
<title><p>Золотая книга</p></title>
<epigraph><p>Эпиграф книги.</p><text-author>Автор эпиграфа</text-author></epigraph>
<section><title><p>Часть первая</p></title>
<p>Вводный абзац   части.</p>
<section><title><p>Глава 1</p><p>Начало</p></title>
<p>Первый абзац главы.</p><empty-line/><p>После пустой строки &#8212; тире.</p>
<subtitle>* * *</subtitle>
<poem><title><p>Стих</p></title><stanza><v>Строка один,</v><v>строка два.</v></stanza><stanza><v>Вторая строфа.</v></stanza><text-author>Поэт</text-author></poem>
<image l:href="#pic.png"/>
<p>Картинка выше, а этой нет: <image l:href="#none.png"/></p>
<cite><p>Цитата.</p></cite>
</section>
<section><p>Глава без названия.</p></section>
</section>
<section><title><p>Часть вторая</p></title><p>Последний <emphasis>абзац</emphasis> <strong>книги</strong>.</p></section>
</body>
<body name="notes"><title><p>Примечания</p></title><section id="n1"><title><p>1</p></title><p>Сноска.</p></section></body>
<binary id="cover.png" content-type="image/png">Y292
ZXI=</binary><binary id="pic.png" content-type="image/png">cGlj</binary></FictionBook>"##
            .as_bytes()
            .to_vec()
    }

    pub fn txt() -> Vec<u8> {
        "Первая строка.\r\nВторая строка.\n\n\tАбзац с табуляцией и   пробелами.  \n\nКонец.\n".as_bytes().to_vec()
    }

    /// Everything a reader shows or addresses, hashed: titles, chapter text,
    /// anchors, illustrations, table of contents and the Moon+ chapter map.
    /// Not what stands beside the text since parser 4: the rest has to stay the same without it.
    pub fn structure(book: &Book) -> String {
        let bare = |chapter: &Chapter| Chapter { runs: vec![], links: vec![], typed: false, forms: vec![], unnamed: false, ..chapter.clone() };
        let chapters: Vec<Chapter> = book.chapters.iter().map(bare).collect();
        // FB2 had no contents before.
        let toc = book.toc.iter().filter(|_| book.format != "FB2").map(|entry| TocEntry { level: 0, made: false, unnamed: false, ..entry.clone() });
        let toc: Vec<TocEntry> = toc.collect();
        digest(
            &serde_json::to_vec(&(
                &book.title,
                &book.author,
                &book.description,
                &book.cover,
                &chapters,
                &toc,
                &book.moon_chapters,
            ))
            .unwrap(),
        )
    }

    pub fn revision(book: &Book) -> String {
        text_revision(book.chapters.iter().map(|c| c.text.as_str()))
    }

    #[test]
    fn extracted_text_is_frozen() {
        let cases = [
            ("golden.epub", epub(), "orbit-text-sha256:0f0e313ab1c87d37907eb2899e1d250a51f34d82b89669e5e59e4e669ed23335", "e32076b7c8805dd732d7ebf58c0876d3d23e99eaf4cde216417175e4ff107a93", 4usize),
            ("golden.fb2", fb2(), "orbit-text-sha256:6d5e4d8d6a5f5cee88cdb7f36d485cf8e5bc0ec2635367d103244e2fc6b048a6", "81042859f14164b6fc4177dfaa5df9f357fedf058b3466bab90d3d5fd40ccd6d", 6),
            ("golden.txt", txt(), "orbit-text-sha256:2a6545f1938bca70d8ac2e69e1da466bbe393255d95ebfb7e7de5226bca151f7", "f3f9c043a0d236edef68bcc2e3129a36e450c13dd684c3d02e904e12e8023606", 1),
        ];
        let mut wrong = Vec::new();
        for (name, bytes, revision_expected, structure_expected, chapters) in cases {
            let book = import_bytes(Path::new(name), name, &bytes).unwrap();
            assert_eq!(book.parser, 4, "bump the expected values only together with PARSER");
            let found = (revision(&book), structure(&book), book.chapters.len());
            if (found.0.as_str(), found.1.as_str(), found.2)
                != (revision_expected, structure_expected, chapters)
            {
                wrong.push(format!("{name}: {found:?}"));
            }
        }
        assert!(wrong.is_empty(), "extracted text changed:\n{}", wrong.join("\n"));
    }

    #[test]
    fn a_name_that_the_file_does_not_have_is_marked() {
        let read = |name: &str, bytes: &[u8]| import_bytes(Path::new(name), name, bytes).unwrap();
        let chapters = |book: &Book| book.chapters.iter().map(|chapter| (chapter.title.clone(), chapter.unnamed)).collect::<Vec<_>>();
        let contents = |book: &Book| book.toc.iter().map(|line| (line.title.clone(), line.unnamed)).collect::<Vec<_>>();
        let told = |list: &[(&str, bool)]| list.iter().map(|(title, unnamed)| ((*title).to_owned(), *unnamed)).collect::<Vec<_>>();
        let named = [("Вступление", false), ("Глава первая", false), ("Глава вторая", false), ("Глава 4", true)];
        assert_eq!(chapters(&read("golden.epub", &epub())), told(&named));
        assert_eq!(contents(&read("golden.epub", &epub())).last(), told(&named).last());
        assert_eq!(chapters(&read("golden.txt", &txt())), told(&[("Текст книги", true)]));
        // The second scene has no name; neither have the notes, but their first one has.
        let source = "<FictionBook><body><section><title><p>Глава 1</p></title><section><p>Раз.</p></section><section><p>Два.</p></section></section></body>\
            <body name=\"notes\"><section><title><p>1</p></title><p>Сноска.</p></section><section><p>Ещё одна.</p></section></body>\
            <body name=\"comments\"><section><p>Слово.</p></section></body></FictionBook>";
        let book = read("a.fb2", source.as_bytes());
        assert_eq!(chapters(&book), told(&[("Глава 1", false), ("Часть 2", true), ("1", false), ("Часть 4", true), ("Комментарии", true)]));
        assert_eq!(contents(&book), told(&[("Глава 1", false), ("Примечания", true), ("Комментарии", true)]));
        // Nothing is written where the file has a name, and what an older version wrote is read.
        let json = serde_json::to_string(&book.chapters[..2]).unwrap();
        assert_eq!(json.matches("unnamed").count(), 1);
        assert!(!serde_json::from_str::<Chapter>(r#"{"title":"Глава 5","text":"..."}"#).unwrap().unnamed);
    }
}

#[cfg(test)]
mod relocate_tests {
    use super::relocate;

    /// What stands at the place that is found, without spaces and signs.
    fn found(old: &str, words: &str, new: &str) -> String {
        let offset = old[..old.find(words).unwrap()].chars().count();
        new.chars().skip(relocate(old, offset, new)).take(12).collect()
    }

    #[test]
    fn a_place_follows_its_words_into_another_text() {
        let old = "Глава первая\n\nОна открыла окно. Утро было тихим.\n\n— Кто там? — спросил он и подождал ответа.";
        // Other spaces and signs, and a new beginning.
        let new = format!("Предисловие, которого не было.\n\n{}", old.replace("\n\n", "\n").replace(' ', "  "));
        assert_eq!(found(old, "— Кто там", &new), "—  Кто  там?");
        assert_eq!(relocate(old, 0, &new), 0);
        // A note was put right behind the first words: they alone have to do.
        let noted = old.replace("Кто там?", "Кто там[12]?");
        assert_eq!(found(&noted, "Утро было", old), "Утро было ти");
        let noted = old.replace("Утро было тихим", "Утро было[7] тихим");
        assert_eq!(found(&noted, "Утро было", old), "Утро было ти");
        // Nothing of it is left: the same share of the text.
        let share = relocate(old, old.chars().count() / 2, &"совсем другое ".repeat(20));
        assert!((130..=150).contains(&share), "{share}");
    }
}

#[cfg(test)]
mod meta_tests {
    use super::*;
    use std::io::Write;

    fn epub(metadata: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in [
            ("META-INF/container.xml", "<container><rootfiles><rootfile full-path=\"book.opf\"/></rootfiles></container>".to_owned()),
            ("book.opf", format!("<package><metadata><title>Книга</title>{metadata}</metadata><manifest><item id=\"a\" href=\"a.xhtml\"/></manifest><spine><itemref idref=\"a\"/></spine></package>")),
            ("a.xhtml", "<html><body><p>Текст</p></body></html>".to_owned()),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn epub_series_from_calibre_and_epub3_and_subjects_as_tags() {
        let calibre = epub("<meta name=\"calibre:series\" content=\"Хроники побережья\"/><meta name=\"calibre:series_index\" content=\"2.0\"/><dc:subject xmlns:dc=\"http://purl.org/dc/elements/1.1/\">Фэнтези</dc:subject>");
        let meta = read_meta("a.epub", &calibre).unwrap();
        assert_eq!((meta.series.as_deref(), meta.series_index), (Some("Хроники побережья"), Some(2.)));
        assert_eq!(meta.tags, ["Фэнтези"]);
        let book = import_bytes(Path::new("a.epub"), "a.epub", &calibre).unwrap();
        assert_eq!(book.meta, Some(meta));
        let epub3 = epub("<meta property=\"belongs-to-collection\" id=\"c\">Цикл</meta><meta refines=\"#c\" property=\"group-position\">3</meta>");
        let meta = read_meta("a.epub", &epub3).unwrap();
        assert_eq!((meta.series.as_deref(), meta.series_index), (Some("Цикл"), Some(3.)));
        assert_eq!(read_meta("a.epub", &epub("")).unwrap(), FileMeta::default());
    }

    #[test]
    fn fb2_sequence_of_the_book_wins_over_the_edition() {
        let fb2 = "<FictionBook><description><title-info><book-title>К</book-title><sequence name=\"Цикл\" number=\"4\"/></title-info><publish-info><sequence name=\"Серия издательства\"/></publish-info></description><body><section><p>Т</p></section></body></FictionBook>";
        let meta = read_meta("a.fb2", fb2.as_bytes()).unwrap();
        assert_eq!((meta.series.as_deref(), meta.series_index), (Some("Цикл"), Some(4.)));
    }
}
