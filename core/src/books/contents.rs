//! The contents that a book brings along: which places it names, how it calls them, and how deep each of them lies. An EPUB has a file for
//! that, or two of them that say the same; one without any still has the headings printed in its text. In FB2 the sections are named.
use super::{node_text, percent_decode, resolve, Chapter, TocEntry};
use roxmltree::{Document, Node};

/// A place as the file with the contents names it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Named {
    /// The file of the chapter, and the place in it.
    pub file: String,
    pub anchor: Option<String>,
    pub label: String,
    /// 0 for a part of the book, 1 for what lies in such a part.
    pub level: u8,
}

/// Deeper than this nobody can see.
fn level(depth: usize) -> u8 {
    depth.min(9) as u8
}

/// Lists of an EPUB 3 that are no contents: pages of the printed book, its cover and beginning, its pictures.
pub(super) fn is_other(nav: Node<'_, '_>) -> bool {
    let kinds = nav.attributes().find(|a| a.name() == "type").map_or("", |a| a.value());
    kinds.split_whitespace().any(|kind| matches!(kind, "landmarks" | "page-list" | "loi" | "lot" | "loa" | "lov"))
}

fn place(at: &str, href: &str) -> (String, Option<String>) {
    (resolve(at, href), href.split_once('#').map(|(_, id)| percent_decode(id)).filter(|id| !id.is_empty()))
}

/// The lines of one file with contents, `toc.ncx` or `nav.xhtml`, which lies at `path`.
pub(super) fn read(doc: &Document<'_>, path: &str) -> Vec<Named> {
    let mut out = Vec::new();
    let mut add = |href: &str, label: String, depth: usize| {
        let (file, anchor) = place(path, href);
        if !label.is_empty() {
            out.push(Named { file, anchor, label, level: level(depth) });
        }
    };
    let inside = |n: Node<'_, '_>, tag: &str| n.ancestors().skip(1).filter(|outer| outer.has_tag_name(tag)).count();
    // The item whose names are being read: where its first link leads, if it has a list of others, and how many names it has.
    let mut over: Option<(roxmltree::NodeId, Option<&str>, usize)> = None;
    for n in doc.descendants() {
        match n.tag_name().name() {
            "navPoint" => {
                let child = |tag: &str| n.children().find(|child| child.has_tag_name(tag));
                // One that leads nowhere is the name of those below it.
                let href = child("content").and_then(|content| content.attribute("src"));
                let href = href.or_else(|| n.descendants().find(|n| n.has_tag_name("content"))?.attribute("src"));
                if let Some(href) = href {
                    add(href, child("navLabel").map(node_text).unwrap_or_default(), inside(n, "navPoint"));
                }
            }
            "a" | "span" => {
                // A name without a place of its own, over a list of others, leads where the first of them does.
                let href = if n.has_tag_name("a") {
                    n.attribute("href")
                } else {
                    let Some(item) = n.parent().filter(|item| item.has_tag_name("li")) else { continue };
                    // Each list is looked at once, however many words stand over it.
                    if !over.is_some_and(|(known, ..)| known == item.id()) {
                        let first = || item.descendants().find(|n| n.has_tag_name("a"))?.attribute("href");
                        over = Some((item.id(), item.children().any(|n| n.has_tag_name("ol")).then(first).flatten(), 0));
                    }
                    let Some((_, href, names)) = &mut over else { continue };
                    *names += 1;
                    href.filter(|_| *names <= 8)
                };
                if n.ancestors().find(|outer| outer.has_tag_name("nav")).is_some_and(is_other) {
                    continue;
                }
                if let Some(href) = href {
                    add(href, node_text(n), inside(n, "ol").saturating_sub(1));
                }
            }
            _ => {}
        }
    }
    out
}

/// Letters and figures, small: "I. The Sea" and "I The sea" are the same.
fn core(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Where in a text a line stands that says the same, from a place on.
fn line_of(text: &str, label: &str, from: usize) -> Option<usize> {
    let wanted = core(label);
    let mut at = 0;
    text.split('\n')
        .map(|line| {
            let begin = at + line.chars().take_while(|c| c.is_whitespace()).count();
            at += line.chars().count() + 1;
            (begin, line)
        })
        .find(|(begin, line)| *begin >= from && line.len() < label.len() * 4 + 40 && !wanted.is_empty() && core(line) == wanted)
        .map(|(begin, _)| begin)
}

/// The lines of the contents that lead into one chapter, in the order of its text.
pub(super) fn of_chapter(named: &[Named], file: &str, index: usize, chapter: &Chapter) -> Vec<TocEntry> {
    let mut found: Vec<TocEntry> = Vec::new();
    for line in named.iter().filter(|line| line.file == file) {
        let known = line.anchor.as_ref().map(|id| chapter.anchors.get(id).copied());
        let offset = match known {
            None => 0,
            Some(Some(offset)) => offset,
            // The place has another name in the chapter, or none at all: the words of the line stand there too.
            Some(None) => line_of(&chapter.text, &line.label, found.last().map_or(0, |last| last.offset)).unwrap_or(0),
        };
        // Some books say everything twice.
        if !found.iter().any(|entry| entry.offset == offset && core(&entry.title) == core(&line.label)) {
            found.push(TocEntry { title: line.label.clone(), chapter: index, offset, level: line.level, ..TocEntry::default() });
        }
    }
    found.sort_by_key(|entry| entry.offset);
    found
}

/// More characters than this are no heading but a paragraph in large letters.
const LONGEST: usize = 160;

/// Headings of a chapter as its contents: for a book that names nothing, or only itself. Two that follow each other without a word between
/// them are one, "Chapter 1" and its name; one that lies in another is said with it.
fn headings(index: usize, chapter: &Chapter) -> Vec<TocEntry> {
    let chars: Vec<char> = chapter.text.chars().collect();
    let words = |from: usize, to: usize| chars[from..to].iter().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut found: Vec<(usize, TocEntry)> = Vec::new();
    for form in chapter.forms.iter().filter(|form| (1..=3).contains(&form.heading) && form.to - form.from <= LONGEST) {
        let title = words(form.from, form.to);
        // The sign before it is for the reader's eyes alone, see `soup`.
        let title = if chapter.typed { title.trim_start_matches('#').trim_start().to_owned() } else { title };
        if !title.chars().any(char::is_alphanumeric) {
            continue;
        }
        match found.last_mut() {
            Some((end, _)) if form.from < *end => {}
            Some((end, last)) if words(*end, form.from).is_empty() => {
                last.title = format!("{}. {title}", last.title.trim_end_matches(['.', ':']));
                *end = form.to;
            }
            _ => found.push((form.to, TocEntry { title, chapter: index, offset: form.from, level: form.heading, ..TocEntry::default() })),
        }
    }
    found.into_iter().map(|(_, entry)| entry).collect()
}

/// The contents of a book whose own file with contents names one place or none: every chapter with the headings in it.
pub(super) fn from_headings(chapters: &[Chapter]) -> Option<Vec<TocEntry>> {
    let found: Vec<Vec<TocEntry>> = chapters.iter().enumerate().map(|(index, chapter)| headings(index, chapter)).collect();
    if found.iter().all(|list| list.len() < 2) {
        return None;
    }
    let highest = found.iter().flatten().map(|entry| entry.level).min().unwrap_or(1);
    let own = |chapter: &Chapter, first: &TocEntry| {
        // Its title is only taken from that first heading then.
        let line = chapter.text.lines().next().unwrap_or("").trim();
        let named = !core(&first.title).starts_with(&core(&chapter.title)) || line.is_empty() || line.chars().count() > 60;
        if named { chapter.title.clone() } else { line.to_owned() }
    };
    let mut out = Vec::new();
    for (index, (list, chapter)) in found.into_iter().zip(chapters).enumerate() {
        // What stands before the first heading belongs to the chapter itself. When there is only this one, the headings lie in it.
        let bare = list.first().is_some_and(|first| chapter.text.chars().take(first.offset).all(char::is_whitespace));
        if !bare {
            let title = list.first().map_or_else(|| chapter.title.clone(), |first| own(chapter, first));
            let unnamed = chapter.unnamed && title == chapter.title;
            out.push(TocEntry { title, chapter: index, offset: 0, level: 0, made: index > 0, unnamed });
        }
        out.extend(list.into_iter().map(|entry| TocEntry { level: entry.level - highest + u8::from(!bare && chapters.len() == 1), ..entry }));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::{beside::tests::epub_with, import_bytes, xml, Book};

    fn lines(book: &Book) -> Vec<(&str, usize, String, u8)> {
        let there = |entry: &TocEntry| book.chapters[entry.chapter].text.chars().skip(entry.offset).take(9).collect::<String>();
        book.toc.iter().map(|entry| (entry.title.as_str(), entry.chapter, there(entry), entry.level)).collect()
    }

    fn told<'a>(lines: &'a [(&'a str, usize, String, u8)]) -> Vec<(&'a str, usize, &'a str, u8)> {
        lines.iter().map(|(title, chapter, there, level)| (*title, *chapter, there.as_str(), *level)).collect()
    }

    const TWO: &str = "<html><body><h1 id=\"p\">Часть 1</h1><h2 id=\"a\">Глава 1</h2><p>Лодка пришла.</p><h2><a name=\"b\"></a>Глава 2</h2><p>Ветер был.</p></body></html>";
    const ONE: &str = "<html><body><h2>Глава 3</h2><p>Маяк горит.</p></body></html>";

    #[test]
    fn several_chapters_in_one_file_keep_their_places_and_their_depth() {
        let ncx = "<ncx><navMap><navPoint><navLabel><text>Часть 1</text></navLabel><content src=\"one.xhtml#p\"/>\
            <navPoint><navLabel><text>Глава 1</text></navLabel><content src=\"one.xhtml#a\"/></navPoint>\
            <navPoint><navLabel><text>Глава 2</text></navLabel><content src=\"one.xhtml#b\"/></navPoint></navPoint>\
            <navPoint><navLabel><text>Глава 3</text></navLabel><content src=\"two.xhtml\"/></navPoint></navMap></ncx>";
        // The same once more, and lists that are no contents.
        let nav = "<html xmlns:epub=\"x\"><body><nav epub:type=\"toc\"><ol><li><a href=\"one.xhtml#p\">Часть 1</a><ol>\
            <li><a href=\"one.xhtml#a\">Глава 1</a></li><li><a href=\"one.xhtml#b\">Глава 2</a></li></ol></li><li><a href=\"two.xhtml\">Глава 3</a></li></ol></nav>\
            <nav epub:type=\"page-list\"><ol><li><a href=\"one.xhtml#a\">17</a></li><li><a href=\"two.xhtml\">18</a></li></ol></nav>\
            <nav epub:type=\"landmarks\"><ol><li><a href=\"one.xhtml\">Начало</a></li></ol></nav></body></html>";
        let wanted = [("Часть 1", 0, "Часть 1\n\n", 0), ("Глава 1", 0, "Глава 1\n\n", 1), ("Глава 2", 0, "Глава 2\n\n", 1), ("Глава 3", 1, "Глава 3\n\n", 0)];
        for files in [
            vec![("one.xhtml", TWO), ("two.xhtml", ONE), ("toc.ncx", ncx)],
            vec![("one.xhtml", TWO), ("two.xhtml", ONE), ("nav.html", nav)],
            vec![("one.xhtml", TWO), ("two.xhtml", ONE), ("toc.ncx", ncx), ("nav.html", nav)],
        ] {
            let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&files)).unwrap();
            assert_eq!(told(&lines(&book)), wanted, "{:?}", files.iter().map(|file| file.0).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_name_without_a_place_stands_over_the_first_place_under_it() {
        let nav = "<nav><ol><li><span>Осень</span><ol><li><a href=\"a.html\">1</a></li><li><a href=\"b.html\">2</a></li></ol></li></ol></nav>";
        let doc = xml(nav).unwrap();
        let line = |file: &str, label: &str, level| Named { file: file.into(), anchor: None, label: label.into(), level };
        assert_eq!(read(&doc, "nav.html"), [line("a.html", "Осень", 0), line("a.html", "1", 1), line("b.html", "2", 1)]);
        let ncx = "<ncx><navPoint><navLabel><text>Осень</text></navLabel><navPoint><navLabel><text>1</text></navLabel><content src=\"a.html#\"/></navPoint></navPoint></ncx>";
        assert_eq!(read(&xml(ncx).unwrap(), "toc.ncx"), [line("a.html", "Осень", 0), line("a.html", "1", 1)]);
    }

    #[test]
    fn a_place_whose_name_is_unknown_is_found_by_its_words() {
        // This chapter is no clean XML: nothing is known of its places but the words.
        let soup = "<html><body><h2 id=\"a\">Глава 1</h2><p>Лодка <b>пришла<p>Глава 2 лучше.<h2 id=\"b\">Глава&nbsp;2</h2><p>Ветер был.</body></html>";
        let ncx = "<ncx><navPoint><navLabel><text>Глава 1</text></navLabel><content src=\"one.xhtml#a\"/></navPoint>\
            <navPoint><navLabel><text>ГЛАВА 2.</text></navLabel><content src=\"one.xhtml#b\"/></navPoint></ncx>";
        let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&[("one.xhtml", soup), ("toc.ncx", ncx)])).unwrap();
        let offsets: Vec<usize> = book.toc.iter().map(|entry| entry.offset).collect();
        let second = book.chapters[0].text.find("## Глава 2").map(|at| book.chapters[0].text[..at].chars().count());
        assert_eq!((offsets[0], Some(offsets[1])), (0, second), "{}", book.chapters[0].text);
    }

    #[test]
    fn a_book_that_names_nothing_has_its_headings_as_contents() {
        let word = "<html><body><p>Документ</p><h1>Глава 1</h1><h1>Море</h1><p>Лодка.</p><h3>* * *</h3><p>Ветер.</p><h2>Письмо</h2><p>Друг!</p><h1>Глава 2</h1><p>Маяк.</p></body></html>";
        let itself = "<ncx><navPoint><navLabel><text>Документ</text></navLabel><content src=\"one.xhtml\"/></navPoint></ncx>";
        let next = &*ONE.replace("h2", "h1");
        for files in [vec![("one.xhtml", word), ("two.xhtml", next)], vec![("one.xhtml", word), ("two.xhtml", next), ("toc.ncx", itself)]] {
            let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&files)).unwrap();
            let lines = lines(&book);
            assert_eq!(
                told(&lines)[1..],
                [("Глава 1. Море", 0, "Глава 1\n\n", 0), ("Письмо", 0, "Письмо\n\nД", 1), ("Глава 2", 0, "Глава 2\n\n", 0), ("Глава 3", 1, "Глава 3\n\n", 0)]
            );
            assert_eq!((lines[0].1, lines[0].2.as_str(), lines[0].3), (0, "Документ\n", 0));
        }
        // One in another, as some programs write them.
        let nested = "<html><body><p>Документ</p><h1>Часть 1. <h2>Море</h2></h1><p>Лодка.</p><h1><h2>Письмо</h2></h1><p>Друг!</p></body></html>";
        let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&[("one.xhtml", nested), ("two.xhtml", next)])).unwrap();
        let titles: Vec<&str> = book.toc.iter().map(|entry| entry.title.as_str()).collect();
        assert_eq!(titles, ["Документ", "Часть 1. Море", "Письмо", "Глава 3"]);
        // All of it in one file: its name stands over the chapters.
        let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&[("one.xhtml", word)])).unwrap();
        assert_eq!(told(&lines(&book)).iter().map(|line| line.3).collect::<Vec<_>>(), [0, 1, 2, 1]);
        // One heading for a file: nothing more to say than before.
        let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&[("one.xhtml", ONE), ("two.xhtml", ONE)])).unwrap();
        assert_eq!(told(&lines(&book)), [("Глава 3", 0, "Глава 3\n\n", 0), ("Глава 3", 1, "Глава 3\n\n", 0)]);
    }
}
