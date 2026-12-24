//! What some lines of a chapter are, when they are no paragraphs of a story: cells of a table, items of a list, lines of a program, headings.
//! The text of a chapter is only words, one after the other, and stays so: places on every device are counted in it. So "море" and
//! "1900" of two cells may stand there as one word, and a list without its numbers. What was between them is told here, beside the text.
use super::beside::{Marker, Sheets};
use roxmltree::Node;
use serde::{Deserialize, Serialize};
use std::ops::Range;

fn is_zero<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Characters `from..to` of a chapter that are more than words. Forms may lie in each other, an item of a list in another one; they are in
/// the order of their beginnings, the outer one first. A reader that does not know one of the fields misses only the look.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Form {
    pub from: usize,
    pub to: usize,
    /// A cell of a table: its column, from 1. The cells of a row follow each other, and an empty one is left out; where the column is
    /// not larger than the last one another row begins.
    #[serde(skip_serializing_if = "is_zero")]
    pub column: u16,
    /// An item of a list: how deep it lies, from 1.
    #[serde(skip_serializing_if = "is_zero")]
    pub depth: u16,
    /// What stands before the item: "3.", a dot, nothing.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sign: String,
    /// A line of a program. In the text it is only divided by a space from the next one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub code: bool,
    /// So many spaces stand before it, and so many empty lines above it.
    #[serde(skip_serializing_if = "is_zero")]
    pub indent: u16,
    #[serde(skip_serializing_if = "is_zero")]
    pub above: u16,
    /// A heading inside of the chapter, from 1 for the largest to 6.
    #[serde(skip_serializing_if = "is_zero")]
    pub heading: u8,
}

/// Forms of one chapter.
const MOST: usize = 300_000;

struct List {
    marker: Marker,
    next: i64,
    step: i64,
}

/// The line of a program that is being read.
#[derive(Default)]
struct Code {
    /// Its first letter in the text, when there was one.
    begun: Option<usize>,
    indent: u16,
    empty: u16,
}

/// Gathers forms while the text of a chapter grows, counted in its bytes until it is complete.
#[derive(Default)]
pub(super) struct Forms {
    found: Vec<(Range<usize>, Form)>,
    lists: Vec<List>,
    code: Option<Code>,
    /// How many elements for programs are open; only the outermost counts.
    programs: usize,
    /// The rows that are being read: the column of the next cell, and whether there are several.
    rows: std::collections::BTreeMap<u32, (i64, bool)>,
}

fn cells<'a, 'i>(row: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    row.children().filter(|n| matches!(n.tag_name().name(), "td" | "th"))
}

fn number(n: Node<'_, '_>, name: &str) -> Option<i64> {
    n.attribute(name)?.trim().parse().ok()
}

impl Forms {
    /// The column of a cell, from 1. `None` when it has its row for itself: such tables only hold a page together. Every row is counted once,
    /// from its first cell to its last: a hostile one has a million of them.
    fn column(&mut self, cell: Node<'_, '_>) -> Option<u16> {
        let row = cell.parent()?;
        let (next, several) = self.rows.entry(row.id().get()).or_insert_with(|| (1, cells(row).nth(1).is_some()));
        let own = *next;
        *next = next.saturating_add(number(cell, "colspan").unwrap_or(1).clamp(1, 100));
        several.then(|| u16::try_from(own).ok())?
    }

    /// An element begins at this byte of the text. The answer is a number to be given back when it ends.
    pub fn enter(&mut self, n: Node<'_, '_>, sheets: &Sheets, at: usize) -> Option<usize> {
        let form = match n.tag_name().name() {
            tag @ ("ol" | "ul" | "menu") => {
                let usual = if tag != "ol" {
                    Marker::Dot
                } else {
                    match n.attribute("type").unwrap_or("1") {
                        "a" => Marker::Letters,
                        "A" => Marker::Capitals,
                        "i" => Marker::SmallRoman,
                        "I" => Marker::Roman,
                        _ => Marker::Number,
                    }
                };
                // The numbers of a printed table of contents are those of the browser, not of the book.
                let contents = n.ancestors().any(|outer| outer.has_tag_name("nav"));
                let marker = sheets.marker(n).unwrap_or(if contents { Marker::Nothing } else { usual });
                let count = || n.children().filter(|child| child.has_tag_name("li")).count() as i64;
                let step = if n.attribute("reversed").is_some() { -1 } else { 1 };
                let first = number(n, "start").unwrap_or_else(|| if step < 0 { count() } else { 1 });
                self.lists.push(List { marker, next: first, step });
                return None;
            }
            "li" => {
                let list = self.lists.last_mut()?;
                let own = number(n, "value").unwrap_or(list.next);
                list.next = own.saturating_add(list.step);
                let marker = sheets.marker(n).unwrap_or(list.marker);
                Form { depth: self.lists.len().min(50) as u16, sign: marker.sign(own), ..Form::default() }
            }
            "dd" => Form { depth: self.lists.len().min(50) as u16 + 1, ..Form::default() },
            "td" | "th" => Form { column: self.column(n)?, ..Form::default() },
            "pre" => {
                self.programs += 1;
                if self.programs == 1 {
                    self.code = Some(Code::default());
                }
                return None;
            }
            "br" => {
                self.line_ends(at);
                return None;
            }
            // Of FB2 are the last two: between scenes, and over a poem.
            tag => {
                let heading = match tag {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => tag.as_bytes()[1] - b'0',
                    "subtitle" => 3,
                    "title" => 4,
                    _ => return None,
                };
                Form { heading, ..Form::default() }
            }
        };
        if self.found.len() > MOST {
            return None;
        }
        self.found.push((at..at, form));
        Some(self.found.len() - 1)
    }

    /// It ends here.
    pub fn leave(&mut self, n: Node<'_, '_>, entered: Option<usize>, at: usize) {
        if let Some(form) = entered {
            self.found[form].0.end = at;
        }
        self.rows.remove(&n.id().get());
        match n.tag_name().name() {
            "ol" | "ul" | "menu" => drop(self.lists.pop()),
            "pre" => {
                self.programs = self.programs.saturating_sub(1);
                if self.programs == 0 {
                    self.line_ends(at);
                    self.code = None;
                }
            }
            _ => {}
        }
    }

    pub fn in_program(&self) -> bool {
        self.code.is_some()
    }

    /// A character of a program as it stands in the file, and where the text ends that was made of those before it.
    pub fn typed(&mut self, c: char, at: usize) {
        if c == '\n' {
            return self.line_ends(at);
        }
        let Some(code) = &mut self.code else { return };
        match c {
            ' ' if code.begun.is_none() => code.indent = code.indent.saturating_add(1),
            '\t' if code.begun.is_none() => code.indent = (code.indent / 4 + 1).saturating_mul(4),
            ' ' | '\t' | '\r' => {}
            _ => drop(code.begun.get_or_insert(at)),
        }
    }

    fn line_ends(&mut self, at: usize) {
        let Some(code) = &mut self.code else { return };
        match code.begun {
            Some(from) => {
                let form = Form { code: true, indent: code.indent.min(200), above: code.empty.min(3), ..Form::default() };
                *code = Code::default();
                if self.found.len() <= MOST {
                    self.found.push((from..at, form));
                }
            }
            // Those above the first line are none.
            None => {
                let any = self.found.last().is_some_and(|(_, form)| form.code);
                (code.indent, code.empty) = (0, if any { code.empty.saturating_add(1) } else { 0 });
            }
        }
    }

    /// The forms of a text that is complete now, counted in its characters and without the white space at their ends. After it another
    /// chapter can begin; lists that are open stay so.
    pub fn finish(&mut self, text: &str) -> Vec<Form> {
        // More of them than this nobody has written: then the words alone have to do.
        if self.found.len() > MOST {
            self.found = Vec::new();
        }
        let mut found: Vec<(Range<usize>, Form)> = Vec::with_capacity(self.found.len());
        for (bytes, form) in self.found.drain(..) {
            let Some(part) = text.get(bytes.start..bytes.end.min(text.len()).max(bytes.start)) else { continue };
            let from = bytes.start + (part.len() - part.trim_start().len());
            let to = from + part.trim().len();
            if to > from {
                found.push((from..to, form));
            }
        }
        // All of these bytes in one walk through the text.
        let mut ends: Vec<usize> = found.iter().flat_map(|(bytes, _)| [bytes.start, bytes.end]).collect();
        ends.sort_unstable();
        ends.dedup();
        let (mut byte, mut char) = (0, 0);
        let counted: Vec<usize> = ends
            .iter()
            .map(|&to| {
                char += text[byte..to].chars().count();
                byte = to;
                char
            })
            .collect();
        let count = |byte: usize| ends.binary_search(&byte).map_or(0, |n| counted[n]);
        let mut forms: Vec<Form> = found.into_iter().map(|(bytes, form)| Form { from: count(bytes.start), to: count(bytes.end), ..form }).collect();
        forms.sort_by_key(|form| (form.from, std::cmp::Reverse(form.to)));
        forms
    }
}

impl Marker {
    /// What stands before the item with this number.
    fn sign(self, n: i64) -> String {
        let letters = |first: u8| {
            let (mut n, mut out) = (n, Vec::new());
            while n > 0 {
                out.push(char::from(first + ((n - 1) % 26) as u8));
                n = (n - 1) / 26;
            }
            out.iter().rev().collect::<String>()
        };
        let text = match self {
            Marker::Nothing => return String::new(),
            Marker::Dot => return "\u{2022}".into(),
            Marker::Letters if n > 0 => letters(b'a'),
            Marker::Capitals if n > 0 => letters(b'A'),
            Marker::SmallRoman if (1..4000).contains(&n) => roman(n).to_lowercase(),
            Marker::Roman if (1..4000).contains(&n) => roman(n),
            _ => n.to_string(),
        };
        text + "."
    }
}

fn roman(mut n: i64) -> String {
    const VALUES: [(i64, &str); 13] = [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ];
    let mut out = String::new();
    for (value, letters) in VALUES {
        while n >= value {
            out.push_str(letters);
            n -= value;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::{beside::tests::epub_with, import_bytes, Chapter};

    fn chapter(body: &str, css: &str) -> Chapter {
        let page = format!("<html><body>{body}</body></html>");
        let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&[("one.xhtml", &page), ("a.css", css)])).unwrap();
        book.chapters.into_iter().next().unwrap()
    }

    /// The words of the forms, and what was told of each.
    fn told(chapter: &Chapter) -> Vec<(String, String)> {
        let chars: Vec<char> = chapter.text.chars().collect();
        let how = |form: &Form| match form {
            Form { column: column @ 1.., .. } => format!("column {column}"),
            Form { depth: depth @ 1.., sign, .. } => format!("{depth} {sign}").trim_end().to_owned(),
            Form { code: true, indent, above, .. } => format!("code {indent} {above}"),
            Form { heading, .. } => format!("h{heading}"),
        };
        chapter.forms.iter().map(|form| (chars[form.from..form.to].iter().collect(), how(form))).collect()
    }

    fn check(body: &str, css: &str, text: &str, wanted: &[(&str, &str)]) {
        let chapter = chapter(body, css);
        assert_eq!(chapter.text, text);
        let told = told(&chapter);
        assert_eq!(told.iter().map(|(words, how)| (words.as_str(), how.as_str())).collect::<Vec<_>>(), wanted, "{body}");
    }

    #[test]
    fn the_cells_of_a_row_are_told_apart() {
        check(
            "<p>До</p><table><tr><th>Город</th><th>Год</th><th>Что</th></tr><tr><td>море</td><td></td><td> Лодка </td></tr>\n<tr><td colspan=\"2\">а</td> <td>б</td></tr></table>",
            "",
            "До\n\nГородГодЧто\nморе Лодка\nа б",
            &[("Город", "column 1"), ("Год", "column 2"), ("Что", "column 3"), ("море", "column 1"), ("Лодка", "column 3"), ("а", "column 1"), ("б", "column 3")],
        );
        // A table that only holds the page together.
        check("<table><tr><td><p>Один</p><p>Два</p></td></tr></table>", "", "Один\n\nДва", &[]);
        check("<table><tr><td><p>Один</p></td><td><p>Два</p></td></tr></table>", "", "Один\n\nДва", &[("Один", "column 1"), ("Два", "column 2")]);
    }

    #[test]
    fn the_items_of_a_list_have_their_signs_and_their_depth() {
        check(
            "<ol start=\"3\"><li>раз<ul><li>два</li></ul></li><li value=\"7\"><p>три</p><p>и ещё</p></li><li>четыре</li></ol>",
            "",
            "раз\n\nдва\n\nтри\n\nи ещё\n\nчетыре",
            &[("раз\n\nдва", "1 3."), ("два", "2 \u{2022}"), ("три\n\nи ещё", "1 7."), ("четыре", "1 8.")],
        );
        check(
            "<ol type=\"a\"><li>раз</li></ol><ol class=\"r\"><li>два</li><li class=\"no\">три</li></ol><ul style=\"list-style: none inside\"><li>1) пять</li></ul>\
             <dl><dt>Слово</dt><dd>Значение</dd></dl><ol reversed=\"\"><li>х</li><li>у</li></ol>",
            ".r { list-style-type: upper-roman; margin: 0 } li.no { list-style-type:none }",
            "раз\n\nдва\nтри\n\n1) пять\n\nСлово\nЗначение\n\nх\nу",
            &[("раз", "1 a."), ("два", "1 I."), ("три", "1"), ("1) пять", "1"), ("Значение", "1"), ("х", "1 2."), ("у", "1 1.")],
        );
        check("<nav><ol><li><a href=\"#x\">Глава</a></li></ol></nav>", "", "Глава", &[("Глава", "1")]);
        for (marker, n, sign) in [
            (Marker::Letters, 26, "z."), (Marker::Capitals, 28, "AB."), (Marker::Roman, 1994, "MCMXCIV."), (Marker::SmallRoman, 4, "iv."),
            (Marker::Letters, 0, "0."), (Marker::Roman, 5000, "5000."), (Marker::Number, -2, "-2."), (Marker::Nothing, 1, ""),
        ] {
            assert_eq!(marker.sign(n), sign);
        }
    }

    #[test]
    fn the_lines_of_a_program_are_told_with_their_indents() {
        check(
            "<h2>Код</h2><pre>\nif (a &lt; 1) {\n    print(\"x\");\r\n\n\n\t\treturn;<br/>}\n</pre><p>Дальше</p>",
            "",
            "Код\n\nif (a < 1) { print(\"x\"); return;\n}\n\nДальше",
            &[("Код", "h2"), ("if (a < 1) {", "code 0 0"), ("print(\"x\");", "code 4 0"), ("return;", "code 8 2"), ("}", "code 0 0")],
        );
        // What stands in a line in another font is a part of the line.
        check("<pre><code><b>let</b> x\n  = <i>1</i>;</code></pre>", "", "let x = 1;", &[("let x", "code 0 0"), ("= 1;", "code 2 0")]);
    }

    #[test]
    fn headings_are_told_and_a_story_tells_nothing() {
        check("<h1>Один</h1><h4>Два</h4><p>Три</p>", "", "Один\n\nДва\n\nТри", &[("Один", "h1"), ("Два", "h4")]);
        let plain = chapter("<p>Лодка <i>пришла</i>.</p>", "");
        assert!(plain.forms.is_empty() && !serde_json::to_string(&plain).unwrap().contains("forms"));
        let source = "<FictionBook><body><section><title><p>1</p></title><p>Раз.</p><subtitle>* * *</subtitle><table><tr><td>1</td><td>2</td></tr></table></section></body></FictionBook>";
        let book = import_bytes("a.fb2".as_ref(), "a.fb2", source.as_bytes()).unwrap();
        assert_eq!(book.chapters[0].text, "Раз.\n\n* * *\n\n12");
        assert_eq!(told(&book.chapters[0]), [("* * *", "h3"), ("1", "column 1"), ("2", "column 2")].map(|(words, how)| (words.to_owned(), how.to_owned())));
    }

    #[test]
    fn forms_come_back_from_the_disk_and_unknown_ones_do_no_harm() {
        let form = Form { from: 3, to: 9, depth: 2, sign: "3.".into(), ..Form::default() };
        let json = serde_json::to_string(&form).unwrap();
        assert_eq!((json.as_str(), serde_json::from_str::<Form>(&json).unwrap()), (r#"{"from":3,"to":9,"depth":2,"sign":"3."}"#, form));
        assert_eq!(serde_json::from_str::<Form>(r#"{"from":1,"to":2,"quote":true}"#).unwrap(), Form { from: 1, to: 2, ..Form::default() });
    }
}
