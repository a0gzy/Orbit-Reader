use crate::catalog::FileMeta;
use crate::moon::Models;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

#[derive(Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub images: Vec<Illustration>,
    #[serde(default)]
    pub anchors: std::collections::BTreeMap<String, usize>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TocEntry {
    pub title: String,
    pub chapter: usize,
    pub offset: usize,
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
}
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn plain(s: &str) -> String {
    html2text::from_read(s.as_bytes(), 100).trim().to_string()
}
pub const MAX_BYTES: u64 = 80_000_000;
/// Bumped whenever chapter text extraction changes; older imports are re-read.
pub const PARSER: u32 = 3;

pub fn source_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Книга больше 80 МБ".into());
    }
    Ok(bytes)
}

pub fn import(path: &Path) -> Result<Book, String> {
    let name = path.file_name().and_then(|s| s.to_str()).ok_or("Нет имени файла книги")?;
    import_bytes(path, name, &source_bytes(path)?)
}

pub fn import_bytes(path: &Path, filename: &str, bytes: &[u8]) -> Result<Book, String> {
    if bytes.len() > 80_000_000 {
        return Err("Книга больше 80 МБ".into());
    }
    let name = Path::new(filename);
    let ext = name
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let mut book = Book {
        id: digest(bytes),
        title: name
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        author: "Автор не указан".into(),
        format: ext.to_uppercase(),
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
    };
    match ext.as_str() {
        "txt" | "md" => {
            let text = std::str::from_utf8(bytes).map_err(|_| "Для TXT нужна кодировка UTF-8")?;
            book.chapters.push(Chapter {
                title: "Текст книги".into(),
                text: text.into(),
                images: vec![],
                anchors: Default::default(),
            });
        }
        "fb2" => {
            let source = std::str::from_utf8(bytes).map_err(|_| "Для FB2 нужна кодировка UTF-8")?;
            let doc = xml(source).map_err(|e| e.to_string())?;
            if let Some(n) = doc.descendants().find(|n| n.has_tag_name("book-title")) {
                book.title = n.text().unwrap_or("Без названия").into();
            }
            if let Some(n) = doc.descendants().find(|n| n.has_tag_name("author")) {
                book.author = n
                    .descendants()
                    .filter(|n| n.is_text())
                    .filter_map(|n| n.text())
                    .collect::<Vec<_>>()
                    .join(" ");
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
            for body in doc.descendants().filter(|n| n.has_tag_name("body")) {
                fb_sections(body, &binaries, &mut book.chapters);
            }
        }
        "epub" => {
            let mut archive =
                zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
            let (root, opf) = epub_package(&mut archive)?;
            let d = xml(&opf).map_err(|e| e.to_string())?;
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
                .map(plain)
                .unwrap_or_default();
            let cover_href = epub_cover_href(&d);
            if let Some(href) = cover_href {
                book.cover = zip_image(&mut archive, &resolve(&root, href));
            }
            let mut titles = std::collections::BTreeMap::new();
            let mut navigation = vec![];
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
                if let Ok(raw) = entry(&mut archive, &navpath) {
                    if let Ok(navdoc) = xml(&xml_text(&raw)) {
                        for a in navdoc
                            .descendants()
                            .filter(|n| n.has_tag_name("a") || n.has_tag_name("navPoint"))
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
                                    navigation.push((
                                        resolve(&navpath, href),
                                        href.split_once('#').map(|(_, s)| percent_decode(s)),
                                        label.clone(),
                                    ));
                                    titles.entry(resolve(&navpath, href)).or_insert(label);
                                }
                            }
                        }
                    }
                }
            }
            let mut spine = Vec::new();
            for item in d.descendants().filter(|n| n.has_tag_name("itemref")) {
                let id = item.attribute("idref").unwrap_or("");
                if let Some(href) = d
                    .descendants()
                    .find(|n| n.has_tag_name("item") && n.attribute("id") == Some(id))
                    .and_then(|n| n.attribute("href"))
                {
                    let chapter_path = resolve(&format!("{base}package.opf"), href);
                    let raw = entry(&mut archive, &chapter_path)?;
                    let mut chapter = epub_chapter(&raw, &chapter_path, &mut archive);
                    // A heading printed in the chapter itself is the better title; the
                    // table of contents may list a whole part under the same file.
                    let heading = chapter.text.lines().next().unwrap_or("").trim() == chapter.title.trim();
                    if let Some(t) = titles.get(&chapter_path).filter(|_| chapter.title.is_empty() || !heading) {
                        chapter.title = t.clone();
                    }
                    if chapter.title.is_empty() {
                        chapter.title = format!("Глава {}", book.chapters.len() + 1);
                    }
                    if book.cover.is_none() && book.chapters.is_empty() {
                        book.cover = chapter.images.first().map(|im| im.data.clone());
                    }
                    let has_text = !chapter.text.trim().is_empty();
                    spine.push((chapter_path.clone(), has_text.then_some(book.chapters.len())));
                    if has_text {
                        let index = book.chapters.len();
                        let before = book.toc.len();
                        for (file, anchor, label) in &navigation {
                            if file == &chapter_path {
                                let offset = anchor
                                    .as_ref()
                                    .and_then(|id| chapter.anchors.get(id))
                                    .copied()
                                    .unwrap_or(0);
                                book.toc.push(TocEntry {
                                    title: label.clone(),
                                    chapter: index,
                                    offset,
                                });
                            }
                        }
                        if before == book.toc.len() {
                            book.toc.push(TocEntry {
                                title: chapter.title.clone(),
                                chapter: index,
                                offset: 0,
                            });
                        }
                        book.chapters.push(chapter);
                    }
                }
            }
            book.moon_chapters = crate::moon::chapter_map(&mut archive, &d, &spine).unwrap_or_default();
        }
        _ => return Err("Поддерживаются EPUB, FB2, TXT и Markdown без DRM".into()),
    }
    book.chapters.retain(|c| !c.text.trim().is_empty());
    if book.chapters.is_empty() {
        return Err("В книге нет доступного текста".into());
    }
    Ok(book)
}
pub fn sample() -> Book {
    Book{id:"sample-orbit-v1".into(),title:"Там, где начинается утро".into(),author:"Демонстрационная книга".into(),format:"ОБРАЗЕЦ".into(),cover:None,source:None,filename:None,moon_chapters:vec![],dropbox_hash:None,description:String::new(),size:0,toc:vec![],meta:None,parser:PARSER,chapters:vec![Chapter{anchors:Default::default(),images:vec![],title:"Глава 1. Открытое окно".into(),text:"Это короткий образец, написанный для этой читалки. Добавьте свою книгу, чтобы продолжить чтение здесь и сохранить прогресс на других устройствах.\n\nУтром город был особенно тихим. На столе лежала раскрытая книга, а за окном медленно светлело небо. Казалось, что у этого дня нет никаких планов — только время для нескольких страниц.\n\nОна придвинула кресло к окну. Вдалеке прошёл первый трамвай. На полях осталось маленькое замечание: иногда самый важный путь начинается с паузы.\n\nМожно читать без подключения к сети. Каждая новая позиция сначала сохраняется на этом компьютере. Облако и ваш сервер получают её только после подключения в настройках.\n\n".repeat(12)}]}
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
fn fb_sections(
    n: roxmltree::Node<'_, '_>,
    bins: &std::collections::BTreeMap<String, String>,
    out: &mut Vec<Chapter>,
) {
    let title = n
        .children()
        .find(|n| n.has_tag_name("title"))
        .map(node_text)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Часть {}", out.len() + 1));
    let mut c = Chapter {
        title,
        text: String::new(),
        images: vec![],
        anchors: Default::default(),
    };
    for child in n
        .children()
        .filter(|n| n.is_element() && !n.has_tag_name("title"))
    {
        if child.has_tag_name("section") {
            c.text.truncate(c.text.trim_end().len());
            if !c.text.trim().is_empty() {
                out.push(c.clone());
                c.text.clear();
                c.images.clear();
                c.anchors.clear();
            }
            fb_sections(child, bins, out);
        } else {
            xml_content(
                child,
                &mut c,
                &mut |s| bins.get(s.trim_start_matches('#')).cloned(),
                &mut None,
            );
        }
    }
    c.text.truncate(c.text.trim_end().len());
    if !c.text.trim().is_empty() {
        out.push(c);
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
pub fn read_meta(filename: &str, bytes: &[u8]) -> Result<FileMeta, String> {
    let ext = Path::new(filename)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    match ext.as_str() {
        "epub" => {
            let mut archive =
                zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
            let (_, opf) = epub_package(&mut archive)?;
            Ok(epub_meta(&xml(&opf).map_err(|e| e.to_string())?))
        }
        "fb2" => {
            let source = std::str::from_utf8(bytes).map_err(|_| "Для FB2 нужна кодировка UTF-8")?;
            Ok(fb2_meta(&xml(source).map_err(|e| e.to_string())?))
        }
        _ => Ok(FileMeta::default()),
    }
}

/// Parses book XML. A DOCTYPE line is ordinary in EPUB files, not an error.
pub(crate) fn xml(text: &str) -> Result<roxmltree::Document<'_>, roxmltree::Error> {
    roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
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
        let known = rest[1..].find(';').filter(|end| *end <= 8).and_then(|end| {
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

/// Collects readable text the way a browser would: runs of whitespace become
/// one space and blocks are separated by an empty line. An image occupies one
/// Unicode scalar, so pagination can advance past image-only pages.
fn xml_content(
    n: roxmltree::Node<'_, '_>,
    c: &mut Chapter,
    load: &mut impl FnMut(&str) -> Option<String>,
    moon: &mut Option<&mut Models>,
) {
    if n.is_text() {
        // Moon+ Reader sees the same source characters; each is paired with
        // the offset it has (or would have had) in our text.
        let mut pairs = moon.is_some().then(Vec::new);
        let mut at = pairs.as_ref().map_or(0, |_| c.text.chars().count());
        for ch in n.text().unwrap_or("").chars() {
            let space = matches!(ch, ' ' | '\n' | '\t' | '\r');
            if let Some(pairs) = &mut pairs {
                pairs.push((ch, at));
            }
            if !space {
                c.text.push(ch);
                at += 1;
            } else if !c.text.is_empty() && !c.text.ends_with([' ', '\n']) {
                c.text.push(' ');
                at += 1;
            }
        }
        if let (Some(models), Some(pairs)) = (moon, pairs) {
            models.iter_mut().for_each(|m| m.characters(&pairs));
        }
        return;
    }
    let tag = n.tag_name().name();
    if matches!(tag, "head" | "script" | "style") {
        return;
    }
    let moon_tag = tag.to_ascii_lowercase();
    let lines = boundary(tag);
    if let Some(models) = moon {
        let at = c.text.chars().count();
        models.iter_mut().for_each(|m| m.start(&moon_tag, at));
    }
    if tag == "br" {
        separate(&mut c.text, 0);
        if !c.text.is_empty() {
            c.text.push('\n');
        }
    } else {
        if lines > 0 {
            separate(&mut c.text, lines);
        }
    }
    if let Some(id) = n.attribute("id") {
        c.anchors.insert(id.into(), c.text.chars().count());
    }
    if matches!(tag, "image" | "img") {
        if let Some(models) = moon {
            let at = c.text.chars().count();
            models.iter_mut().for_each(|m| m.image(at));
        }
        if let Some(data) = image_href(n).and_then(load) {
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
        return;
    }
    for child in n.children() {
        xml_content(child, c, load, moon);
    }
    if let Some(models) = moon {
        let at = c.text.chars().count();
        models.iter_mut().for_each(|m| m.end(&moon_tag, at));
    }
    if lines > 0 {
        separate(&mut c.text, lines);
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
) -> Result<String, String> {
    let file = archive.by_name(name).map_err(|e| e.to_string())?;
    if file.size() > 15_000_000 {
        return Err("Слишком большая глава".into());
    }
    let mut text = String::new();
    file.take(15_000_001).read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok(text)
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
fn zip_image(a: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str) -> Option<String> {
    use base64::Engine;
    let f = a.by_name(name).ok()?;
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
    a: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>,
) -> Chapter {
    parse_chapter(raw, &mut |href| zip_image(a, &resolve(path, href)), None).0
}

/// Returns the chapter and whether its markup was parsed as XML.
fn parse_chapter(
    raw: &str,
    load: &mut impl FnMut(&str) -> Option<String>,
    mut moon: Option<&mut Models>,
) -> (Chapter, bool) {
    let mut c = Chapter {
        title: String::new(),
        text: String::new(),
        images: vec![],
        anchors: Default::default(),
    };
    let fixed = xml_text(raw);
    let Ok(doc) = xml(&fixed) else {
        c.text = plain(raw);
        return (c, false);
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
    xml_content(body, &mut c, load, &mut moon);
    c.text.truncate(c.text.trim_end().len());
    if let Some(models) = moon {
        let len = c.text.chars().count();
        models.iter_mut().for_each(|m| m.finish(len));
    }
    (c, true)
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
    let (chapter, parsed) = parse_chapter(raw, &mut |_| None, Some(&mut models));
    (chapter, parsed.then_some(models))
}

pub(crate) fn epub_package<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Result<(String, String), String> {
    let container = entry(archive, "META-INF/container.xml")?;
    let c = xml(&container).map_err(|e| e.to_string())?;
    let root = c
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or("Нет EPUB package")?
        .to_string();
    let opf = entry(archive, &root)?;
    Ok((root, opf))
}

/// Every text chapter of an EPUB, in import order, with its Moon+ Reader
/// text models. Image bytes are not read; only their presence matters.
pub fn moon_models(bytes: &[u8]) -> Result<Vec<(String, Option<Box<Models>>)>, String> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let (root, opf) = epub_package(&mut archive)?;
    let d = xml(&opf).map_err(|e| e.to_string())?;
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
        let raw = entry(&mut archive, &path)?;
        let mut models = Box::new(crate::moon::Model::all());
        let (chapter, parsed) = parse_chapter(
            &raw,
            &mut |href| {
                archive
                    .by_name(&resolve(&path, href))
                    .ok()
                    .filter(|f| f.size() <= 12_000_000)
                    .map(|_| String::new())
            },
            Some(&mut models),
        );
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
    pub fn structure(book: &Book) -> String {
        digest(
            &serde_json::to_vec(&(
                &book.title,
                &book.author,
                &book.description,
                &book.cover,
                &book.chapters,
                &book.toc,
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
            assert_eq!(book.parser, 3, "bump the expected values only together with PARSER");
            let found = (revision(&book), structure(&book), book.chapters.len());
            if (found.0.as_str(), found.1.as_str(), found.2)
                != (revision_expected, structure_expected, chapters)
            {
                wrong.push(format!("{name}: {found:?}"));
            }
        }
        assert!(wrong.is_empty(), "extracted text changed:\n{}", wrong.join("\n"));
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
