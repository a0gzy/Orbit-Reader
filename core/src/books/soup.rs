//! Pages that are no XML: an attribute without quotation marks, a sign that nobody declared. They are read as browsers read them, by a library
//! that writes what it knows of the lines into the text: "# " stands before a heading, stars around words in italics, and a line ends after a
//! hundred characters. Places are counted in this text, so it stays as it is. What is a sign in it and no word is told here, beside the text.
use super::{Chapter, Form, Run, Style};

/// What may stand before the stars around some words, and behind them.
fn is_edge(c: Option<&char>) -> bool {
    c.is_none_or(|c| c.is_whitespace() || (c.is_ascii_punctuation() && *c != '*') || matches!(c, '\u{ab}' | '\u{bb}' | '\u{2014}' | '\u{2013}' | '\u{2026}' | '\u{201e}' | '\u{201c}'))
}

/// Words between stars in a paragraph that begins at the character `from`: one star for italics, two for bold letters, three for both.
fn stars(chars: &[char], from: usize, out: &mut Vec<Run>) {
    let mut open: Option<(usize, usize)> = None;
    let mut n = 0;
    while n < chars.len() {
        let count = chars[n..].iter().take_while(|c| **c == '*').count();
        if count == 0 {
            n += 1;
            continue;
        }
        let (before, after) = (n.checked_sub(1).and_then(|n| chars.get(n)), chars.get(n + count));
        let blank = |c: Option<&char>| c.is_none_or(|c| c.is_whitespace());
        match open {
            Some((at, own)) if own == count && !blank(before) && is_edge(after) => {
                let hidden = |at: usize| Run { from: from + at, to: from + at + count, style: Style { hidden: true, ..Style::default() } };
                let style = Style { italic: count != 2, bold: count != 1, ..Style::default() };
                out.extend([hidden(at), Run { from: from + at + count, to: from + n, style }, hidden(n)]);
                open = None;
            }
            _ if count < 4 && !blank(after) && is_edge(before) => open = Some((n, count)),
            _ => {}
        }
        n += count;
    }
}

/// Tells the signs of such a chapter apart from its words.
pub(super) fn tidy(chapter: &mut Chapter) {
    chapter.typed = true;
    let mut at = 0;
    for paragraph in chapter.text.split("\n\n") {
        let chars: Vec<char> = paragraph.chars().collect();
        let signs = chars.iter().take_while(|c| **c == '#').count();
        if (1..=6).contains(&signs) && chars.get(signs) == Some(&' ') && !chars.contains(&'\n') {
            chapter.runs.push(Run { from: at, to: at + signs + 1, style: Style { hidden: true, ..Style::default() } });
            chapter.forms.push(Form { from: at, to: at + chars.len(), heading: signs as u8, ..Form::default() });
        } else {
            stars(&chars, at, &mut chapter.runs);
        }
        at += chars.len() + 2;
    }
}

#[cfg(test)]
mod tests {
    use crate::books::{beside::tests::epub_with, import_bytes, Chapter};

    fn seen(chapter: &Chapter) -> String {
        let hidden = |n: usize| chapter.runs.iter().any(|run| run.style.hidden && (run.from..run.to).contains(&n));
        chapter.text.chars().enumerate().filter(|(n, _)| !hidden(*n)).map(|(_, c)| c).collect()
    }

    #[test]
    fn signs_of_a_page_that_is_no_xml_are_no_words() {
        let page = "<html><body class=x><h1>Глава 1</h1><p>Он <i>давно</i> <strong>всё</strong> знал: 2 * 2 = 4*, а <i>\u{ab}Море\u{bb}</i>, <em>тихое</em>.<p>* * *<h2>Туман</h2><p>Конец.</body></html>";
        let book = import_bytes("a.epub".as_ref(), "a.epub", &epub_with(&[("one.xhtml", page)])).unwrap();
        let chapter = &book.chapters[0];
        assert!(chapter.typed && chapter.text.starts_with("# Глава 1\n\nОн *давно* **всё** знал"), "{}", chapter.text);
        assert_eq!(seen(chapter), "Глава 1\n\nОн давно всё знал: 2 * 2 = 4*, а \u{ab}Море\u{bb}, тихое.\n\n* * *\n\nТуман\n\nКонец.");
        let words = |from: usize, to: usize| chapter.text.chars().skip(from).take(to - from).collect::<String>();
        let styled: Vec<_> = chapter.runs.iter().filter(|run| !run.style.hidden).map(|run| (words(run.from, run.to), run.style.italic, run.style.bold)).collect();
        assert_eq!(styled, [("давно", true, false), ("всё", false, true), ("\u{ab}Море\u{bb}", true, false), ("тихое", true, false)].map(|(a, b, c)| (a.to_owned(), b, c)));
        assert!(chapter.runs.windows(2).all(|two| two[0].to <= two[1].from));
        // Its headings are the contents of such a book.
        assert_eq!(book.toc.iter().map(|entry| (entry.title.as_str(), entry.level)).collect::<Vec<_>>(), [("Глава 1", 0), ("Туман", 1)]);
    }
}
