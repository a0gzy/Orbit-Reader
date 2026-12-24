//! What stands beside the text of a chapter: how some of its words are set, and where they lead. The text itself knows nothing
//! of it. Every place on every device is an offset into the plain text, which never changes; so everything here is counted in the
//! characters of exactly that text, and a reader that does not know it misses nothing but the look.
use super::boundary;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, ops::Range};

/// How letters differ from those around them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    /// Small and high: the sign of a footnote, a power.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub raised: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lowered: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub struck: bool,
    /// Small letters in the shape of capitals.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub capitals: bool,
    /// Not to be shown: signs that only say how a text is meant, as the # before a heading in Markdown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// Characters `from..to` of a chapter in a style of their own. The runs of a chapter follow each other and never overlap; words that
/// are italic and bold are one run with both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub from: usize,
    pub to: usize,
    pub style: Style,
}

/// Characters `from..to` that lead to another place of the book: the sign of a footnote to its note, a line of a printed table of
/// contents to its chapter. Links out of the book are left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    pub chapter: usize,
    pub offset: usize,
}

/// A link whose place is not known yet: its characters, and the name of the place as the file gives it.
pub(super) type Lead = (usize, usize, String);

/// Gathers runs and links while the text of a chapter grows. Until it is complete everything is counted in its bytes.
#[derive(Default)]
pub(super) struct Beside {
    /// Of the element that is being read.
    pub style: Style,
    pub link: Option<usize>,
    /// Places that links lead to, by their number.
    pub targets: Vec<String>,
    /// What the lines are.
    pub forms: super::forms::Forms,
    runs: Vec<(Range<usize>, Style)>,
    links: Vec<(Range<usize>, usize)>,
}

impl Beside {
    /// The text grew by these bytes.
    pub fn grew(&mut self, bytes: Range<usize>) {
        if bytes.is_empty() {
            return;
        }
        if let Some(link) = self.link {
            grow(&mut self.links, bytes.clone(), link);
        }
        if self.style != Style::default() {
            grow(&mut self.runs, bytes, self.style);
        }
    }

    /// What belongs to the text now that it is complete. After it another chapter can begin.
    pub fn finish(&mut self, text: &str) -> (Vec<Run>, Vec<Lead>) {
        let runs = in_characters(text, std::mem::take(&mut self.runs));
        let links = in_characters(text, std::mem::take(&mut self.links));
        let runs = runs.into_iter().map(|(chars, style)| Run { from: chars.start, to: chars.end, style }).collect();
        (runs, links.into_iter().map(|(chars, link)| (chars.start, chars.end, self.targets[link].clone())).collect())
    }
}

/// Adds a piece, to the last one if it goes on.
fn grow<T: PartialEq>(list: &mut Vec<(Range<usize>, T)>, bytes: Range<usize>, what: T) {
    match list.last_mut() {
        Some((last, same)) if last.end == bytes.start && *same == what => last.end = bytes.end,
        _ => list.push((bytes, what)),
    }
}

/// Pieces of a text counted in its characters: without the white space at their ends, and those that only white space divides
/// joined. A space at the end of a piece may have left the text again after it was counted.
fn in_characters<T: Copy + PartialEq>(text: &str, pieces: Vec<(Range<usize>, T)>) -> Vec<(Range<usize>, T)> {
    let mut found: Vec<(Range<usize>, T)> = Vec::with_capacity(pieces.len());
    for (bytes, what) in pieces {
        let Some(part) = text.get(bytes.start..bytes.end.min(text.len())) else { continue };
        let inner = part.trim();
        if inner.is_empty() {
            continue;
        }
        let from = bytes.start + (part.len() - part.trim_start().len());
        let to = from + inner.len();
        match found.last_mut() {
            Some((last, same)) if *same == what && text[last.end..from].trim().is_empty() => last.end = to,
            _ => found.push((from..to, what)),
        }
    }
    let (mut byte, mut char) = (0, 0);
    let mut count = |to: usize| {
        char += text[byte..to].chars().count();
        byte = to;
        char
    };
    for (range, _) in &mut found {
        *range = count(range.start)..count(range.end);
    }
    found
}

/// Gives the links of the chapters their places; those that lead nowhere in the book go.
pub(super) fn lead(chapters: &mut [super::Chapter], leads: Vec<Vec<Lead>>, find: impl Fn(usize, &str) -> Option<(usize, usize)>) {
    let lengths: Vec<usize> = chapters.iter().map(|chapter| chapter.text.chars().count()).collect();
    for (own, leads) in leads.into_iter().enumerate().take(chapters.len()) {
        let link = |(from, to, name): Lead| {
            let (chapter, offset) = find(own, &name).filter(|(chapter, _)| *chapter < lengths.len())?;
            Some(Link { from, to, chapter, offset: offset.min(lengths[chapter]) })
        };
        chapters[own].links = leads.into_iter().filter_map(link).collect();
    }
}

// ---- What the marks of a file mean ---------------------------------------------------------------------------------

/// What stands before the items of a list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Marker {
    Nothing,
    Dot,
    Number,
    Letters,
    Capitals,
    SmallRoman,
    Roman,
}

impl Marker {
    fn of(css: &str) -> Option<Self> {
        let one = |word: &str| {
            Some(match word {
                "none" => Self::Nothing,
                "disc" | "circle" | "square" => Self::Dot,
                "decimal" | "decimal-leading-zero" => Self::Number,
                "lower-alpha" | "lower-latin" => Self::Letters,
                "upper-alpha" | "upper-latin" => Self::Capitals,
                "lower-roman" => Self::SmallRoman,
                "upper-roman" => Self::Roman,
                _ => return None,
            })
        };
        let words: Vec<Self> = css.split_whitespace().filter_map(one).collect();
        // "none" may also be said of a picture beside the sign.
        words.iter().find(|marker| **marker != Self::Nothing).or(words.first()).copied()
    }
}

/// What a rule says about letters; `None` where it says nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Change {
    italic: Option<bool>,
    bold: Option<bool>,
    raised: Option<bool>,
    lowered: Option<bool>,
    struck: Option<bool>,
    capitals: Option<bool>,
    marker: Option<Marker>,
}

impl Change {
    /// Of the declarations of CSS those that are about letters: `font-style: italic; vertical-align: super`.
    fn of(css: &str) -> Self {
        let mut out = Self::default();
        for (name, value) in css.split(';').filter_map(|line| line.split_once(':')) {
            let value = value.trim().to_ascii_lowercase();
            let value = value.trim_end_matches("!important").trim();
            if matches!(value, "inherit" | "initial" | "unset") {
                continue;
            }
            match name.trim().to_ascii_lowercase().as_str() {
                "font-style" => out.italic = Some(value.starts_with("italic") || value.starts_with("oblique")),
                "font-weight" => out.bold = Some(value.starts_with("bold") || value.parse().is_ok_and(|weight: u32| weight >= 600)),
                // "baseline" is said of raised letters that are moved in another way.
                "vertical-align" if matches!(value, "super" | "sub") => {
                    (out.raised, out.lowered) = (Some(value == "super"), Some(value == "sub"));
                }
                "text-decoration" | "text-decoration-line" => out.struck = Some(value.contains("line-through")),
                "font-variant" | "font-variant-caps" => out.capitals = Some(value.contains("small-caps")),
                "list-style" | "list-style-type" => out.marker = Marker::of(value).or(out.marker),
                _ => {}
            }
        }
        out
    }

    fn is_none(&self) -> bool {
        *self == Self::default()
    }

    fn apply(self, style: Style) -> Style {
        Style {
            italic: self.italic.unwrap_or(style.italic),
            bold: self.bold.unwrap_or(style.bold),
            raised: self.raised.unwrap_or(style.raised),
            lowered: self.lowered.unwrap_or(style.lowered),
            struck: self.struck.unwrap_or(style.struck),
            capitals: self.capitals.unwrap_or(style.capitals),
            ..style
        }
    }
}

/// The rules of the style sheets of a book, as far as they are about letters and simple enough: for a tag, for a class, for a
/// class of one tag. Whoever makes a book in a program for layout writes `<span class="Italic">` and says the rest there.
#[derive(Default)]
pub(super) struct Sheets(BTreeMap<(String, String), Change>);

impl Sheets {
    pub fn read(&mut self, css: &str) {
        // Remarks may hold anything, also braces.
        let mut plain = String::with_capacity(css.len());
        let mut rest = css;
        while let Some((before, after)) = rest.split_once("/*") {
            plain += before;
            rest = after.split_once("*/").map_or("", |(_, after)| after);
        }
        plain += rest;
        for (head, body) in plain.split('}').filter_map(|rule| rule.rsplit_once('{')) {
            let change = Change::of(body);
            if change.is_none() {
                continue;
            }
            // Before the names of a rule may stand the beginning of a block around it, or a line of its own.
            let names = head.rsplit(['{', ';']).next().unwrap_or(head);
            for name in names.split(',').map(str::trim) {
                let (tag, class) = name.split_once('.').unwrap_or((name, ""));
                let word = |part: &str| part.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'));
                if !name.is_empty() && word(tag) && word(class) {
                    let known = self.0.entry((tag.to_owned(), class.to_owned())).or_default();
                    // Said twice, the later one holds.
                    *known = Change {
                        italic: change.italic.or(known.italic),
                        bold: change.bold.or(known.bold),
                        raised: change.raised.or(known.raised),
                        lowered: change.lowered.or(known.lowered),
                        struck: change.struck.or(known.struck),
                        capitals: change.capitals.or(known.capitals),
                        marker: change.marker.or(known.marker),
                    };
                }
            }
        }
    }

    /// What the book wants before the items of this list, or before this one of them.
    pub fn marker(&self, n: roxmltree::Node<'_, '_>) -> Option<Marker> {
        let own = n.attribute("style").and_then(|css| Change::of(css).marker);
        let tag = n.tag_name().name();
        let of = |tag: &str, class: &str| self.0.get(&(tag.to_owned(), class.to_owned())).and_then(|change| change.marker);
        let classes = n.attribute("class").unwrap_or("").split_whitespace().filter(|_| !self.0.is_empty());
        own.or_else(|| classes.filter_map(|class| of(tag, class).or_else(|| of("", class))).next_back()).or_else(|| of(tag, ""))
    }

    /// The letters inside of an element that stands among letters of this style.
    pub fn style(&self, n: roxmltree::Node<'_, '_>, around: Style) -> Style {
        let tag = n.tag_name().name();
        let mut style = around;
        match tag {
            "em" | "i" | "dfn" | "var" | "emphasis" => style.italic = true,
            // In FB2 this is a whole quotation with paragraphs of its own.
            "cite" if n.children().all(|child| boundary(child.tag_name().name()) == 0) => style.italic = true,
            "b" | "strong" | "th" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "subtitle" => style.bold = true,
            "sup" => (style.raised, style.lowered) = (true, false),
            "sub" => (style.raised, style.lowered) = (false, true),
            "s" | "strike" | "del" | "strikethrough" => style.struck = true,
            _ => {}
        }
        if !self.0.is_empty() {
            let mut apply = |tag: &str, class: &str| {
                if let Some(change) = self.0.get(&(tag.to_owned(), class.to_owned())) {
                    style = change.apply(style);
                }
            };
            apply(tag, "");
            for class in n.attribute("class").unwrap_or("").split_whitespace() {
                apply("", class);
                apply(tag, class);
            }
        }
        match n.attribute("style") {
            Some(own) => Change::of(own).apply(style),
            None => style,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::books::{import_bytes, Book, Chapter};

    #[test]
    fn style_sheets_are_read_as_far_as_they_are_simple() {
        let mut sheets = Sheets::default();
        sheets.read(
            "@charset \"utf-8\"; /* .no { font-weight: bold } */ @font-face { font-family: X; font-style: italic }\n\
             .it, p.epigraph { FONT-STYLE: Italic !important; margin: 0 }\n span.b{font-weight:700}\n.thin{font-weight:500}\n\
             div p .deep, a:hover, #one, p > b { font-style: italic }\n@media print { .paper { font-variant: small-caps } }\n\
             em { font-style: normal; font-weight: bold } .note { vertical-align: super; font-size: 60% } .it { text-decoration: line-through }",
        );
        let doc = |inner: &str| format!("<p>{inner}</p>");
        let style = |inner: &str| {
            let text = doc(inner);
            let parsed = super::super::xml(&text).unwrap();
            sheets.style(parsed.root_element().first_element_child().unwrap(), Style::default())
        };
        let plain = Style::default();
        assert_eq!(style("<span class=\"x it\"/>"), Style { italic: true, struck: true, ..plain });
        assert_eq!((style("<p class=\"epigraph\"/>").italic, style("<i class=\"epigraph\"/>").italic), (true, true));
        assert_eq!((style("<span class=\"b\"/>").bold, style("<a class=\"b\"/>").bold, style("<a class=\"thin\"/>").bold), (true, false, false));
        assert_eq!(style("<span class=\"paper\"/>"), Style { capitals: true, ..plain });
        assert_eq!(style("<em/>"), Style { bold: true, ..plain });
        assert_eq!(style("<a class=\"note\" style=\"font-weight: bold; vertical-align: sub\"/>"), Style { bold: true, lowered: true, ..plain });
        for none in ["<span class=\"no\"/>", "<span class=\"deep\"/>", "<a/>", "<b style=\"font-weight:normal\"/>", "<span style=\"color:red\"/>"] {
            assert_eq!(style(none), plain, "{none}");
        }
    }

    /// What is set in another way: the words, and how, by the first letters of the names.
    fn told(chapter: &Chapter) -> Vec<(String, String)> {
        let chars: Vec<char> = chapter.text.chars().collect();
        let how = |s: Style| {
            let all = [(s.italic, 'i'), (s.bold, 'b'), (s.raised, 'r'), (s.lowered, 'l'), (s.struck, 's'), (s.capitals, 'c'), (s.hidden, 'h')];
            all.into_iter().filter(|(on, _)| *on).map(|(_, letter)| letter).collect::<String>()
        };
        assert!(chapter.runs.windows(2).all(|two| two[0].to <= two[1].from) && chapter.runs.iter().all(|run| run.from < run.to));
        chapter.runs.iter().map(|run| (chars[run.from..run.to].iter().collect(), how(run.style))).collect()
    }

    fn words(told: &[(String, String)]) -> Vec<(&str, &str)> {
        told.iter().map(|(words, how)| (words.as_str(), how.as_str())).collect()
    }

    /// The words of the links, and what stands where they lead.
    fn led(book: &Book) -> Vec<(String, usize, String)> {
        let some = |chapter: usize, from: usize, to: usize| book.chapters[chapter].text.chars().skip(from).take(to - from).collect::<String>();
        let link = |(n, link): (usize, &Link)| (some(n, link.from, link.to), link.chapter, some(link.chapter, link.offset, link.offset + 9));
        book.chapters.iter().enumerate().flat_map(|(n, chapter)| chapter.links.iter().map(move |link| (n, link))).map(link).collect()
    }

    /// An EPUB of these files: chapters, style sheets, and contents, which are called `nav.html` or `toc.ncx`.
    pub fn epub_with(files: &[(&str, &str)]) -> Vec<u8> {
        use std::io::Write;
        let items = files.iter().enumerate().map(|(n, (name, _))| {
            let kind = match *name {
                "nav.html" => "application/xhtml+xml\" properties=\"nav",
                name if name.ends_with(".css") => "text/css",
                name if name.ends_with(".ncx") => "application/x-dtbncx+xml",
                _ => "application/xhtml+xml",
            };
            format!("<item id=\"f{n}\" href=\"{name}\" media-type=\"{kind}\"/>")
        });
        let chapters = files.iter().enumerate().filter(|(_, (name, _))| name.ends_with(".xhtml"));
        let spine = chapters.map(|(n, _)| format!("<itemref idref=\"f{n}\"/>"));
        let (items, spine) = (items.collect::<String>(), spine.collect::<String>());
        let package = format!("<package><metadata><title>Маяк</title></metadata><manifest>{items}</manifest><spine>{spine}</spine></package>");
        let container = "<container><rootfiles><rootfile full-path=\"OPS/a.opf\"/></rootfiles></container>";
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let own = [("META-INF/container.xml".to_owned(), container), ("OPS/a.opf".to_owned(), package.as_str())];
        for (name, text) in own.into_iter().chain(files.iter().map(|(name, text)| (format!("OPS/{name}"), *text))) {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn an_epub_says_which_words_stand_out_and_where_they_lead() {
        let story = "<html><body><h1>Глава 1</h1>\n<p>Лодка <em>пришла <b>к вечеру</b></em>, и <i> сразу </i> стихло<a href=\"notes.xhtml#n%201\"><sup>1</sup></a>.</p>\
                     <p>На 5 м<sup>2</sup> палубы H<sub>2</sub>O<sup><a href=\"#own\">*</a></sup>; <span class=\"cut\">долой</span> <span style=\"font-weight:bold\">всё</span>.</p>\
                     <blockquote><p class=\"letter\">Дорогой друг!</p><p class=\"letter\">Пишу издалека.</p></blockquote>\
                     <p><cite>Маяк</cite> и <a href=\"https://example.org\">сеть</a>, <a href=\"gone.xhtml\">нигде</a>, <a href=\"notes.xhtml#no\">ничто</a>, <a href=\"notes.xhtml\">заметки</a></p>\
                     <p id=\"own\">* Морская вода.</p></body></html>";
        let files = [
            ("one.xhtml", story),
            ("empty.xhtml", "<html><body><p/></body></html>"),
            ("notes.xhtml", "<html><body><h2>Примечания</h2><p id=\"n 1\"><a href=\"one.xhtml\">1</a>. Ветер был северный.</p></body></html>"),
            ("a.css", ".letter { font-style: italic } .cut { text-decoration: line-through }"),
        ];
        let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&files)).unwrap();
        let text = "Глава 1\n\nЛодка пришла к вечеру, и сразу стихло1.\n\nНа 5 м2 палубы H2O*; долой всё.\n\nДорогой друг!\n\nПишу издалека.\n\nМаяк и сеть, нигде, ничто, заметки\n\n* Морская вода.";
        assert_eq!(book.chapters[0].text, text);
        assert_eq!(
            words(&told(&book.chapters[0])),
            [
                ("Глава 1", "b"), ("пришла", "i"), ("к вечеру", "ib"), ("сразу", "i"), ("1", "r"), ("2", "r"), ("2", "l"), ("*", "r"), ("долой", "s"), ("всё", "b"),
                ("Дорогой друг!\n\nПишу издалека.\n\nМаяк", "i"),
            ]
        );
        let led = led(&book);
        let led: Vec<_> = led.iter().map(|(words, chapter, there)| (words.as_str(), *chapter, there.as_str())).collect();
        assert_eq!(led, [("1", 1, "1. Ветер "), ("*", 0, "* Морская"), ("заметки", 1, "Примечани"), ("1", 0, "Глава 1\n\n")]);
        // What the shelf writes down comes back, and a chapter without all that says nothing of it.
        let json = serde_json::to_string(&book.chapters[0]).unwrap();
        let back: Chapter = serde_json::from_str(&json).unwrap();
        assert_eq!((&back.runs, &back.links), (&book.chapters[0].runs, &book.chapters[0].links));
        assert!(!serde_json::to_string(&Chapter::default()).unwrap().contains("runs"));
    }

    #[test]
    fn an_fb2_says_which_words_stand_out_and_where_they_lead() {
        let source = "<?xml version=\"1.0\" encoding=\"windows-1251\"?><FictionBook xmlns:l=\"http://www.w3.org/1999/xlink\"><body>\
            <section><title><p>Часть</p></title><section id=\"s1\"><title><p>Глава 1</p></title><p>Лодка <emphasis>пришла <strong>к вечеру</strong></emphasis><a l:href=\"#n2\" type=\"note\">[2]</a>.</p>\
            <subtitle>Ночь</subtitle><cite><p>Ветер <strikethrough>был</strikethrough> северный<sup>3</sup>.</p></cite></section>\
            <section><p>Смотри <a l:href=\"#s1\">главу 1</a> и <a l:href=\"#p\">её конец</a>.</p><p id=\"p\">Конец.</p></section></section></body>\
            <body name=\"notes\"><title><p>Примечания</p></title><section id=\"n1\"><title><p>1</p></title><p>Раз.</p></section><section id=\"n2\"><title><p>2</p></title><p>Два.</p></section></body></FictionBook>";
        let bytes = encoding_rs::WINDOWS_1251.encode(source).0;
        let book = import_bytes("a.fb2".as_ref(), "a.fb2", &bytes).unwrap();
        assert_eq!(book.chapters.iter().map(|chapter| chapter.title.as_str()).collect::<Vec<_>>(), ["Глава 1", "Часть 2", "1", "2"]);
        assert_eq!(book.chapters[0].text, "Лодка пришла к вечеру[2].\n\nНочь\n\nВетер был северный3.");
        assert_eq!(words(&told(&book.chapters[0])), [("пришла", "i"), ("к вечеру", "ib"), ("Ночь", "b"), ("был", "s"), ("3", "r")]);
        let led = led(&book);
        let led: Vec<_> = led.iter().map(|(words, chapter, there)| (words.as_str(), *chapter, there.as_str())).collect();
        assert_eq!(led, [("[2]", 3, "Два."), ("главу 1", 0, "Лодка при"), ("её конец", 1, "Конец.")]);
    }

    #[test]
    fn pieces_are_counted_in_characters_without_the_space_around_them() {
        let mut beside = Beside::default();
        let mut text = String::new();
        let add = |beside: &mut Beside, text: &mut String, part: &str, style: Style| {
            beside.style = style;
            text.push_str(part);
            beside.grew(text.len() - part.len()..text.len());
        };
        let (plain, italic) = (Style::default(), Style { italic: true, ..Style::default() });
        add(&mut beside, &mut text, "Ёж ", plain);
        add(&mut beside, &mut text, " сам ", italic);
        // Its last space leaves the text again.
        text.pop();
        text.push_str("\n\n");
        add(&mut beside, &mut text, "по себе", italic);
        add(&mut beside, &mut text, ". ", plain);
        add(&mut beside, &mut text, " ", italic);
        assert_eq!(beside.finish(&text).0, [Run { from: 4, to: 16, style: italic }]);
        assert!(beside.finish(&text).0.is_empty());
    }
}
