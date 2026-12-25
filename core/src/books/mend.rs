//! Files that are nearly XML. Many FB2 were made by hand or by a small program: a tag stays open, two of them are crossed, an `&` stands
//! alone, a prefix was never declared. A parser of XML refuses the whole book at the first such place, with four good chapters behind it.
//! Here the file is written once more as its maker meant it, word for word, and tried again.
//!
//! Only what was refused comes here: for a file that can be read as it is nothing changes, so its text stays what it was.
use super::xml_text;
use std::collections::BTreeMap;

/// Elements that hold one line of words, and a title. Where another block begins, such a line has come to its end, whether somebody closed it
/// or not.
const ENDED: [&str; 6] = ["p", "v", "subtitle", "text-author", "dt", "title"];
const BLOCKS: [&str; 36] = [
    "p", "v", "subtitle", "text-author", "section", "title", "epigraph", "annotation", "poem", "stanza", "cite", "empty-line", "table", "tr", "body",
    "binary", "description", "navPoint", "itemref", "item", "div", "blockquote", "ul", "ol", "li", "dl", "dt", "dd", "pre", "hr", "h1", "h2", "h3",
    "h4", "h5", "h6",
];
/// Elements that never hold anything, in a page of HTML also without a sign for that.
const EMPTY: [&str; 12] = ["br", "img", "image", "hr", "empty-line", "input", "col", "area", "base", "wbr", "embed", "param"];
/// What may stand in a title. Everything else begins behind it, also when its end is missing: words that are taken for a title are lost.
const IN_TITLES: [&str; 4] = ["p", "v", "empty-line", "title"];
/// Parts of a book that lie in nothing but the book itself.
const PARTS: [&str; 3] = ["description", "body", "binary"];
/// All of it lies in one element more: what stands behind an end that came too early belongs to the book too.
const ROOT: (&str, &str) = ("<book>", "</book>");

/// More elements than this are never open at the same time.
const MOST: usize = 10_000;

#[derive(Default)]
struct Mender<'a> {
    out: String,
    /// The elements that are open, by their names.
    open: Vec<&'a str>,
    /// How often each name is open, and which of the elements end with the next block.
    names: BTreeMap<String, usize>,
    ended: Vec<usize>,
}

/// The same document with every tag closed and every sign readable. Nothing for one that is beyond help.
pub(super) fn mended(source: &str) -> String {
    let source = &*xml_text(source);
    let mut mender = Mender { out: String::with_capacity(source.len() + source.len() / 16 + 64), ..Mender::default() };
    mender.out.push_str(ROOT.0);
    let mut rest = source;
    while let Some(at) = rest.find('<') {
        if mender.open.len() > MOST {
            return String::new();
        }
        mender.text(&rest[..at]);
        rest = &rest[at + 1..];
        // Remarks may hold anything, also tags.
        if let Some(remark) = rest.strip_prefix("!--") {
            rest = remark.split_once("-->").map_or("", |(_, after)| after);
        } else if let Some(words) = rest.strip_prefix("![CDATA[") {
            let (words, after) = words.split_once("]]>").unwrap_or((words, ""));
            mender.verbatim(words);
            rest = after;
        } else if rest.starts_with(['!', '?']) {
            rest = behind_declaration(rest);
        } else if let Some(end) = rest.strip_prefix('/').filter(|end| end.starts_with(char::is_alphabetic)) {
            let to = end.find(['>', '<']).unwrap_or(end.len());
            mender.close(local(end[..to].trim()));
            rest = end[to..].strip_prefix('>').unwrap_or(&end[to..]);
        } else if rest.starts_with(char::is_alphabetic) {
            rest = mender.tag(rest);
        } else {
            mender.out.push_str("&lt;");
        }
    }
    mender.text(rest);
    while mender.pop() {}
    mender.out.push_str(ROOT.1);
    mender.out
}

/// What follows `<!DOCTYPE ... [ ... ]>` or `<?xml ... ?>`.
fn behind_declaration(rest: &str) -> &str {
    let end = rest.find('>').unwrap_or(rest.len());
    // The names a document declares for itself stand in its first lines.
    let near = &rest[..rest.floor_char_boundary(65_536)];
    let inner = rest[..end].find('[').and_then(|_| near.find("]>")).map(|at| at + 1);
    rest[inner.unwrap_or(end)..].strip_prefix('>').unwrap_or("")
}

/// A name without its prefix, which nobody may have declared: `l:href` is `href`.
fn local(name: &str) -> &str {
    let name = name.split_whitespace().next().unwrap_or("");
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

/// Whether two names differ by one letter: `</titl>` ends a title.
fn alike(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let begin = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[begin..], &b[begin..]);
    let end = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a == b).count();
    begin + end > 1 && a.len() - end < 2 && b.len() - end < 2
}

fn is(names: &[&str], name: &str) -> bool {
    names.iter().any(|other| other.eq_ignore_ascii_case(name))
}

fn is_name(name: &str) -> bool {
    name.starts_with(char::is_alphabetic) && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
}

/// Whether an XML may hold this character at all.
fn may_stand(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)
}

/// The name of a sign after `&`, with its `;`, when every parser knows it.
fn known(rest: &str) -> Option<&str> {
    // Never further than the longest name: a picture in letters has no ";" for a million of them.
    let end = rest.bytes().take(9).position(|byte| byte == b';').filter(|end| *end > 0)?;
    let name = &rest[..end];
    let number = name.strip_prefix('#').and_then(|number| match number.strip_prefix(['x', 'X']) {
        Some(number) => u32::from_str_radix(number, 16).ok(),
        None => number.parse().ok(),
    });
    let sign = matches!(name, "amp" | "lt" | "gt" | "quot" | "apos") || number.and_then(char::from_u32).is_some_and(may_stand);
    sign.then(|| &rest[..=end])
}

impl<'a> Mender<'a> {
    fn sign(&mut self, c: char) {
        match c {
            '<' => self.out.push_str("&lt;"),
            '>' => self.out.push_str("&gt;"),
            '&' => self.out.push_str("&amp;"),
            '"' => self.out.push_str("&quot;"),
            c if may_stand(c) => self.out.push(c),
            _ => {}
        }
    }

    /// Words in which `&lt;` is a sign.
    fn text(&mut self, text: &str) {
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            rest = &rest[c.len_utf8()..];
            match if c == '&' { known(rest) } else { None } {
                Some(name) => {
                    self.out.push('&');
                    self.out.push_str(name);
                    rest = &rest[name.len()..];
                }
                None => self.sign(c),
            }
        }
    }

    /// Words in which it is five letters.
    fn verbatim(&mut self, text: &str) {
        text.chars().for_each(|c| self.sign(c));
    }

    fn push(&mut self, name: &'a str) {
        if is(&ENDED, name) {
            self.ended.push(self.open.len());
        }
        *self.names.entry(name.to_lowercase()).or_default() += 1;
        self.open.push(name);
    }

    fn pop(&mut self) -> bool {
        let Some(name) = self.open.pop() else { return false };
        self.ended.pop_if(|last| *last == self.open.len());
        let small = name.to_lowercase();
        match self.names.get_mut(&small) {
            Some(count) if *count > 1 => *count -= 1,
            _ => drop(self.names.remove(&small)),
        }
        self.out.push_str("</");
        self.push_name(name);
        self.out.push('>');
        true
    }

    /// Somebody wrote the tags of a whole book in capitals.
    fn push_name(&mut self, name: &str) {
        if name.chars().any(char::is_lowercase) { self.out.push_str(name) } else { self.out.push_str(&name.to_lowercase()) }
    }

    /// The end of an element also ends what is still open in it; one that was never begun is no end.
    fn close(&mut self, name: &str) {
        let small = name.to_lowercase();
        let known = self.names.contains_key(&small).then_some(&small);
        let Some(name) = known.or_else(|| self.names.keys().take(50).find(|open| alike(open, &small))).cloned() else { return };
        while self.open.last().is_some_and(|open| open.to_lowercase() != name) {
            self.pop();
        }
        self.pop();
    }

    /// The beginning of an element, after its `<`. Returns what follows it.
    fn tag(&mut self, rest: &'a str) -> &'a str {
        let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '>' | '/' | '<')).unwrap_or(rest.len());
        let (name, mut rest) = (local(&rest[..end]), &rest[end..]);
        if !is_name(name) {
            // "a<b" or worse: the words stay.
            self.out.push_str("&lt;");
            self.verbatim(name);
            return rest;
        }
        if is(&PARTS, name) {
            let book = self.open.iter().rposition(|open| PARTS.iter().any(|part| part.eq_ignore_ascii_case(open)));
            while book.is_some_and(|at| self.open.len() > at) {
                self.pop();
            }
        } else if is(&BLOCKS, name) {
            let inner = is(&IN_TITLES, name);
            let last = self.ended.iter().copied().find(|&at| !inner || !self.open[at].eq_ignore_ascii_case("title"));
            while last.is_some_and(|at| self.open.len() > at) {
                self.pop();
            }
        }
        self.out.push('<');
        self.push_name(name);
        let mut told: Vec<&str> = Vec::new();
        let empty = loop {
            rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix("/>") {
                rest = after;
                break true;
            } else if let Some(after) = rest.strip_prefix('>') {
                rest = after;
                break false;
            } else if rest.is_empty() || rest.starts_with('<') {
                break false;
            }
            let (whole, value, after) = attribute(rest);
            rest = after;
            let name = local(whole);
            if is_name(name) && !whole.starts_with("xmlns") && !told.contains(&name) {
                told.push(name);
                self.out.push(' ');
                self.out.push_str(name);
                self.out.push_str("=\"");
                self.text(value);
                self.out.push('"');
            }
        };
        if empty || is(&EMPTY, name) {
            self.out.push_str("/>");
        } else {
            self.out.push('>');
            self.push(name);
        }
        rest
    }
}

/// The next attribute of a tag: its name, its value, with quotes or without, and what follows. It takes at least one character.
fn attribute(rest: &str) -> (&str, &str, &str) {
    let ends = |c: char| c.is_whitespace() || matches!(c, '=' | '>' | '<' | '/');
    let end = rest.find(ends).unwrap_or(rest.len());
    let (name, after) = rest.split_at(end);
    let Some(value) = after.trim_start().strip_prefix('=').map(str::trim_start) else {
        // A sign that means nothing here.
        let next = if name.is_empty() { after.chars().next().map_or(0, char::len_utf8) } else { 0 };
        return (name, "", &after[next..]);
    };
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
    if let Some((value, after)) = quote.and_then(|quote| value[1..].split_once(quote)).filter(|(value, _)| !value.contains('<')) {
        return (name, value, after);
    }
    let end = value.find(|c: char| c.is_whitespace() || matches!(c, '>' | '<')).unwrap_or(value.len());
    (name, value[..end].trim_matches(['"', '\'']), &value[end..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::{golden, import_bytes, xml, Book};

    /// The document as the parser sees it afterwards: tags, their attributes and the words.
    fn seen(source: &str) -> String {
        let text = mended(source);
        let doc = xml(&text).unwrap_or_else(|error| panic!("{error}: {text}"));
        fn tell(n: roxmltree::Node<'_, '_>, out: &mut String) {
            if let Some(words) = n.text().filter(|_| n.is_text()) {
                *out += words;
            }
            for child in n.children() {
                if child.is_element() {
                    let list: String = child.attributes().map(|a| format!(" {}={}", a.name(), a.value())).collect();
                    *out += &format!("[{}{list}:", child.tag_name().name());
                    tell(child, out);
                    out.push(']');
                } else {
                    tell(child, out);
                }
            }
        }
        let mut out = String::new();
        assert_eq!(doc.root_element().tag_name().name(), "book");
        tell(doc.root_element(), &mut out);
        out
    }

    #[test]
    fn what_was_left_open_or_crossed_is_closed_where_it_was_meant() {
        for (broken, wanted) in [
            ("<a><p>One <i>two<p>Three</p></a>", "[a:[p:One [i:two]][p:Three]]"),
            ("<a><b>x<i>y</b>z</i></a>", "[a:[b:x[i:y]]z]"),
            ("<a></b><p>x</p></p></a></a>y", "[a:[p:x]]y"),
            ("<a><p>x", "[a:[p:x]]"),
            // A title holds its lines, and a chapter that follows it is not one of them.
            ("<a><title><p>One<p>Two</title><section><p>x</section>", "[a:[title:[p:One][p:Two]][section:[p:x]]]"),
            // What lies only in the book ends whatever is still open there.
            ("<Fb><body><section><p>x<binary id=\"1\">QUJD</binary></Fb>", "[Fb:[body:[section:[p:x]]][binary id=1:QUJD]]"),
            ("<P>x</p>", "[p:x]"),
            // A letter is missing in the end of the title, or all of it.
            ("<section><title><p>One</p></titl><p>x</p></section>", "[section:[title:[p:One]][p:x]]"),
            ("<section><title><p>One</p><subtitle>x</subtitle></section>", "[section:[title:[p:One]][subtitle:x]]"),
        ] {
            assert_eq!(seen(broken), wanted, "{broken}");
        }
    }

    #[test]
    fn signs_and_names_nobody_can_read_are_written_so_that_everybody_can() {
        for (broken, wanted) in [
            ("<p>a & b &amp; c &nbsp;&unknown; &#8212; &#0; 1 < 2 <3 ]]></p>", "[p:a & b & c \u{a0}&unknown; \u{2014} &#0; 1 < 2 <3 ]]>]"),
            ("<p>\u{1}x\u{b}y</p>", "[p:xy]"),
            ("<image l:href=\"#a&b\" href='2' broken wide=5/>", "[image href=#a&b broken= wide=5/:]"),
            ("<a x=\"1>2\" y='\"'>z</a>", "[a x=1>2 y=\":z]"),
            ("<!DOCTYPE a [<!ENTITY b \"c\">]><?xml version='1.0'?><a><!-- <p> -- --><![CDATA[<b>&amp;]]></a>", "[a:<b>&amp;]"),
            ("<fb:p xmlns:fb=\"x\">x</fb:p>", "[p:x]"),
            ("<a <p>x</p>", "[a:[p:x]]"),
        ] {
            assert_eq!(seen(broken), wanted, "{broken}");
        }
        assert_eq!((seen(""), seen("no tags & no end <"), seen("<a b")), (String::new(), "no tags & no end <".into(), "[a b=:]".into()));
    }

    fn fb2(text: &str) -> Result<Book, crate::trouble::Trouble> {
        import_bytes("a.fb2".as_ref(), "a.fb2", text.as_bytes())
    }

    #[test]
    fn a_book_with_an_open_tag_is_read_whole() {
        let source = "<?xml version=\"1.0\" encoding=\"utf-8\"?><FictionBook xmlns:l=\"http://www.w3.org/1999/xlink\"><description><title-info>\
            <book-title>Маяк & море</book-title><author><last-name>Берег</last-name></author></title-info></description><body>\
            <section><title><p>Глава 1</p></title><p>Начало <emphasis>курсив без конца<p>Дальше.</p><p>И ещё.</p></section>\
            <section><title><p>Глава 2</p></title><p>Конец.</p></section></body><binary id=\"a\">QUJD";
        let book = fb2(source).unwrap();
        assert_eq!((book.title.as_str(), book.author.as_str()), ("Маяк & море", "Берег"));
        let chapters: Vec<_> = book.chapters.iter().map(|chapter| (chapter.title.as_str(), chapter.text.as_str())).collect();
        assert_eq!(chapters, [("Глава 1", "Начало курсив без конца\n\nДальше.\n\nИ ещё."), ("Глава 2", "Конец.")]);
        // The slanted words end with their paragraph.
        assert_eq!(book.chapters[0].runs.iter().map(|run| (run.from, run.to)).collect::<Vec<_>>(), [(7, 23)]);
        assert!(fb2("no book at all").is_err() && fb2("").is_err());
    }

    /// Whatever is damaged in a good file: it is read, and most of its words are there.
    #[test]
    fn a_good_file_that_is_cut_anywhere_is_read_as_far_as_it_goes() {
        let whole = String::from_utf8(golden::fb2()).unwrap();
        let letters = |book: &Book| book.chapters.iter().flat_map(|chapter| chapter.text.chars()).filter(|c| c.is_alphabetic()).count();
        let all = letters(&fb2(&whole).unwrap());
        // To write a good file anew changes nothing of its text.
        assert_eq!(golden::revision(&fb2(&mended(&whole)).unwrap()), golden::revision(&fb2(&whole).unwrap()));
        let ends = whole.char_indices().map(|(at, _)| at).collect::<Vec<_>>();
        let mut read = 0;
        for (n, &at) in ends.iter().enumerate().skip(1) {
            if let Ok(book) = fb2(&whole[..at]) {
                assert!(letters(&book) <= all + 40, "cut at {at}");
                read += 1;
            }
            // One sign less in the middle.
            if n % 7 == 0 {
                let without: String = whole.chars().enumerate().filter(|(k, _)| *k != n).map(|(_, c)| c).collect();
                let book = fb2(&without).unwrap_or_else(|error| panic!("without the sign {n}: {error}"));
                assert!(letters(&book) * 10 > all * 5, "without the sign {n}: {} of {all}", letters(&book));
            }
        }
        assert!(read * 2 > ends.len(), "{read} of {}", ends.len());
    }
}
