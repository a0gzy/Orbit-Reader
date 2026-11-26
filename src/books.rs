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
#[derive(Clone, Serialize, Deserialize)]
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
            let cover_id = d
                .descendants()
                .find(|n| n.has_tag_name("meta") && n.attribute("name") == Some("cover"))
                .and_then(|n| n.attribute("content"));
            let cover_href = d
                .descendants()
                .find(|n| {
                    n.has_tag_name("item")
                        && (n
                            .attribute("properties")
                            .unwrap_or("")
                            .split_whitespace()
                            .any(|s| s == "cover-image")
                            || cover_id.is_some_and(|id| n.attribute("id") == Some(id)))
                })
                .and_then(|n| n.attribute("href"));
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
    Book{id:"sample-orbit-v1".into(),title:"Там, где начинается утро".into(),author:"Демонстрационная книга".into(),format:"ОБРАЗЕЦ".into(),cover:None,source:None,filename:None,moon_chapters:vec![],dropbox_hash:None,description:String::new(),size:0,toc:vec![],parser:PARSER,chapters:vec![Chapter{anchors:Default::default(),images:vec![],title:"Глава 1. Открытое окно".into(),text:"Это короткий образец, написанный для этой читалки. Добавьте свою книгу, чтобы продолжить чтение здесь и сохранить прогресс на других устройствах.\n\nУтром город был особенно тихим. На столе лежала раскрытая книга, а за окном медленно светлело небо. Казалось, что у этого дня нет никаких планов — только время для нескольких страниц.\n\nОна придвинула кресло к окну. Вдалеке прошёл первый трамвай. На полях осталось маленькое замечание: иногда самый важный путь начинается с паузы.\n\nМожно читать без подключения к сети. Каждая новая позиция сначала сохраняется на этом компьютере. Облако и ваш сервер получают её только после подключения в настройках.\n\n".repeat(12)}]}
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
pub(crate) fn entry(
    archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>,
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

fn epub_package(
    archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>,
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
    let new_len = new.chars().count();
    let guess = offset * new_len / old.chars().count().max(1);
    if needle.len() < 6 || hay.len() < needle.len() {
        return guess.min(new_len);
    }
    let found = (0..=hay.len() - needle.len())
        .filter(|&i| {
            hay[i..i + needle.len()]
                .iter()
                .map(|(_, c)| c)
                .eq(needle.iter())
        })
        .min_by_key(|&i| hay[i].0.abs_diff(guess));
    let Some(found) = found else {
        return guess.min(new_len);
    };
    // Keep an opening dash or quote together with its word.
    let chars: Vec<char> = new.chars().collect();
    let mut at = hay[found].0;
    while at > 0 && !chars[at - 1].is_whitespace() && !chars[at - 1].is_alphanumeric() {
        at -= 1;
    }
    at
}
