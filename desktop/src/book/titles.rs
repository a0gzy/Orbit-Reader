//! What a title says besides the name. "Coast. Volume 4. The box" holds a series, a unit, a number and a name, and files often
//! say it only there: a shelf that repeats it under every cover is hard to read. "Chapter 12. The stairs" holds a number and a
//! name, which every screen shows apart.
use super::letters::{NOTHING, dressed, fold, fold_char};
use crate::ui::{t, text};
use gpui::SharedString;
use std::{collections::HashMap, sync::LazyLock};

/// The title of a chapter in its parts, with the signs a printer would use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heading {
    /// "Chapter 12", empty when the title is only a name.
    pub label: SharedString,
    /// The number that is printed in the book. In a long series it goes on from volume to volume, so show this one and not the
    /// place in the list; `None` for a prologue, a cover, notes.
    pub number: Option<u32>,
    /// "The stairs". Never empty in a book with titles: "Chapter 12" alone is a name.
    pub name: SharedString,
}

impl Heading {
    /// The whole title in one line: "Chapter 12. The stairs".
    pub fn title(&self) -> SharedString {
        if self.label.is_empty() { self.name.clone() } else { format!("{}. {}", self.label, self.name).into() }
    }

    /// Of a chapter without words. The cover of a book is often one, and some program has given it an English name.
    pub fn of_a_picture(self) -> Self {
        let cover = ["cover", "title page", "titlepage"].iter().any(|name| self.name.eq_ignore_ascii_case(name));
        if cover { Self { name: t("reader.cover"), ..self } } else { self }
    }
}

/// What a series calls its parts.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Unit {
    #[default]
    Book,
    Volume,
}

/// The title of a book taken apart around "Volume 4".
#[derive(Clone, PartialEq, Debug)]
pub struct Parts {
    /// What stands before the number: the series, as the title calls it. Empty when there is nothing.
    pub series: String,
    pub unit: Unit,
    pub number: f32,
    /// What stands after it. Empty when there is nothing.
    pub name: String,
}

/// Words for the parts of a series and for numbers, folded; those with a point are abbreviations. They belong to the books and not to the
/// language of the program.
struct Words {
    volume: Vec<String>,
    book: Vec<String>,
    chapter: Vec<String>,
    cycle: Vec<String>,
    ordinals: HashMap<String, f32>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let list = |key| text::list(key).iter().map(|word| fold(word)).collect();
    let ordinals = text::lists("books.ordinals").iter().zip(1_u8..);
    Words {
        volume: list("books.volume"),
        book: list("books.book"),
        chapter: list("books.chapter"),
        cycle: list("books.cycle"),
        ordinals: ordinals.flat_map(|(forms, n)| forms.iter().map(move |form| (fold(form), f32::from(n)))).collect(),
    }
});

/// What a chapter is called before its number, folded.
pub fn chapter_words() -> impl Iterator<Item = &'static str> {
    WORDS.chapter.iter().map(String::as_str)
}

/// Whether a word is a number: 12, XII, "twelfth".
pub fn is_number(word: &str) -> bool {
    let text = Text::new(word);
    text.number(0).is_some_and(|(_, end)| end == text.chars.len())
}

/// Characters of a title and the same ones folded, so that a place found in one holds in the other.
struct Text {
    chars: Vec<char>,
    folded: Vec<char>,
}

fn separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '.' | ',' | ':' | ';' | '-' | '\u{2010}'..='\u{2015}' | '/' | '|')
}

fn roman(digits: &[char]) -> Option<f32> {
    let value = |c| {
        Some(match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            _ => return None,
        })
    };
    let values: Vec<i32> = digits.iter().map(|&c| value(c)).collect::<Option<_>>()?;
    let sum: i32 = values.iter().enumerate().map(|(i, &v)| if values.get(i + 1).is_some_and(|&next| next > v) { -v } else { v }).sum();
    (sum > 0).then_some(sum as f32)
}

impl Text {
    fn new(text: &str) -> Self {
        let chars: Vec<char> = text.trim().chars().collect();
        Self { folded: chars.iter().map(|&c| fold_char(c).unwrap_or(NOTHING)).collect(), chars }
    }

    fn skip(&self, mut at: usize, what: impl Fn(char) -> bool) -> usize {
        while self.chars.get(at).is_some_and(|&c| what(c)) {
            at += 1;
        }
        at
    }

    /// A part of the title without the points and dashes around it. An ellipsis belongs to the name.
    fn part(&self, from: usize, to: usize) -> String {
        let part = &self.chars[from.min(to)..to];
        let outside = |i: usize| separator(part[i]) && !(part[i] == '.' && (part.get(i + 1) == Some(&'.') || i > 0 && part[i - 1] == '.'));
        let (mut start, mut end) = (0, part.len());
        while start < end && outside(start) {
            start += 1;
        }
        while end > start && outside(end - 1) {
            end -= 1;
        }
        part[start..end].iter().collect()
    }

    /// One of the words, with its point if it is written with one, that begins here. Returns its end.
    fn one_of(&self, at: usize, words: &[String]) -> Option<usize> {
        if at > 0 && self.chars[at - 1].is_alphanumeric() {
            return None;
        }
        let ends = words.iter().filter_map(|w| {
            let end = at + w.chars().count();
            let whole = self.folded.get(at..end)?.iter().copied().eq(w.chars());
            (whole && !(self.chars[end - 1].is_alphabetic() && self.chars.get(end).is_some_and(|c| c.is_alphabetic()))).then_some(end)
        });
        ends.max()
    }

    /// A number in digits, Roman digits or as a word like "third". Returns it with its end.
    fn number(&self, at: usize) -> Option<(f32, usize)> {
        let digits = self.skip(at, |c| c.is_ascii_digit());
        if digits > at {
            let mut end = digits;
            // "2.5" is a number, "10. Name" is a number and a point.
            if self.chars.get(end).is_some_and(|c| matches!(c, '.' | ',')) && self.chars.get(end + 1).is_some_and(char::is_ascii_digit) {
                end = self.skip(end + 1, |c| c.is_ascii_digit());
            }
            let text: String = self.chars[at..end].iter().map(|&c| if c == ',' { '.' } else { c }).collect();
            return text.parse().ok().filter(|n: &f32| *n < 10_000.).map(|n| (n, end));
        }
        let end = self.skip(at, char::is_alphabetic);
        let found = roman(&self.chars[at..end]).or_else(|| WORDS.ordinals.get(&self.folded[at..end].iter().collect::<String>()).copied());
        found.map(|n| (n, end))
    }

    /// Whether a number may end here: "Book 1000 and one night" names no thousandth book.
    fn closed(&self, end: usize) -> bool {
        let next = self.skip(end, char::is_whitespace);
        match self.chars.get(next) {
            None => true,
            Some(c) if separator(*c) || matches!(c, ')' | ']' | '(' | '[' | '"' | '\u{ab}' | '\u{bb}') => true,
            Some(c) => next > end && (c.is_uppercase() || c.is_ascii_digit()),
        }
    }

    /// The first of the words with a number behind it: where it begins, the number, where that ends.
    fn numbered(&self, words: &[String]) -> Option<(usize, f32, usize)> {
        (0..self.chars.len()).find_map(|at| {
            let end = self.one_of(at, words)?;
            let start = self.skip(end, |c| c.is_whitespace() || matches!(c, '.' | '\u{2116}' | '#' | '-'));
            let (number, end) = self.number(start)?;
            self.closed(end).then_some((at, number, end))
        })
    }

    /// The bracket that is still open at this place.
    fn bracket(&self, at: usize) -> Option<usize> {
        let mut open = None;
        for (i, c) in self.chars[..at].iter().enumerate() {
            match c {
                '(' | '[' => open = Some(i),
                ')' | ']' => open = None,
                _ => {}
            }
        }
        open
    }
}

/// Without the word "cycle" and the quotes around it.
fn series_name(text: &str) -> String {
    let quote = |c: char| matches!(c, '\u{ab}' | '\u{bb}' | '"' | '\u{201e}' | '\u{201c}' | '\u{201d}');
    let text = Text::new(text.trim_matches(quote));
    let from = text.one_of(0, &WORDS.cycle).filter(|&end| end < text.chars.len()).unwrap_or(0);
    text.part(from, text.chars.len()).trim_matches(quote).to_owned()
}

/// Takes the title of a book apart, when it holds a volume or a book with a number.
pub fn parts(title: &str) -> Option<Parts> {
    let text = Text::new(title);
    let (unit, (from, number, to)) = [(Unit::Volume, &WORDS.volume), (Unit::Book, &WORDS.book)]
        .into_iter()
        .filter_map(|(unit, words)| Some((unit, text.numbered(words)?)))
        .min_by_key(|(_, found)| found.0)?;
    let (series, name) = match text.bracket(from) {
        // "The box (Coast, book 2)": the name stands before the bracket.
        Some(open) => (text.part(open + 1, from), text.part(0, open)),
        None => (text.part(0, from), text.part(to, text.chars.len())),
    };
    Some(Parts { series: series_name(&series), unit, number, name })
}

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// The title of a book without the series and the number it repeats. Outside of a series nothing is cut: what it says would be
/// lost.
pub fn short(title: &str, series: Option<&str>, number: Option<f32>) -> String {
    let title = title.trim();
    let Some(series) = series.map(series_name).filter(|s| !s.is_empty()) else { return title.to_owned() };
    if let Some(found) = parts(title).filter(|found| number.is_none_or(|n| same(n, found.number))) {
        // A volume without a name of its own is called like the whole.
        return [found.name, found.series].into_iter().find(|part| !part.is_empty()).unwrap_or_else(|| title.to_owned());
    }
    let text = Text::new(title);
    let mut from = 0;
    let mut to = text.chars.len();
    let folded = |from: usize, to: usize| text.folded[from..to].iter().collect::<String>();
    // "The box (Coast)", "The box [Coast 2]".
    let known = fold(&series);
    let last = text.bracket(to.saturating_sub(1)).filter(|&open| open > 0 && matches!(text.chars[to - 1], ')' | ']'));
    if let Some(open) = last.filter(|&open| folded(open, to).contains(&known)) {
        to = open;
    }
    // "Coast 2. The box", "Coast: The box", but not "Coast and other places".
    if folded(from, to).starts_with(&known) {
        let end = known.chars().count();
        let digits = text.skip(end, |c| c.is_whitespace() || matches!(c, '-' | '#' | '\u{2116}'));
        let end =
            text.number(digits).filter(|(n, end)| number.is_none_or(|own| same(own, *n)) && text.closed(*end)).map_or(end, |(_, end)| end);
        let next = text.skip(end, char::is_whitespace);
        if text.chars.get(next).is_some_and(|&c| separator(c)) && !text.part(end, to).is_empty() {
            from = end;
        }
    } else if let Some((_, end)) = text.number(0).filter(|(n, _)| number.is_some_and(|own| same(own, *n))) {
        // "2. The box"
        if text.chars[0].is_ascii_digit() && text.chars.get(end).is_some_and(|&c| separator(c) && !c.is_whitespace()) {
            from = end;
        }
    }
    Some(text.part(from, to)).filter(|name| !name.is_empty()).unwrap_or_else(|| title.to_owned())
}

/// Takes the title of a chapter apart.
pub fn heading(title: &str) -> Heading {
    let text = Text::new(&dressed(title));
    let all = text.chars.len();
    let whole = |number: Option<u32>| {
        let name: String = text.chars.iter().collect();
        Heading { label: SharedString::default(), number, name: name.trim_end_matches(['.', ':']).to_owned().into() }
    };
    let named = |number: f32, label: String, name: String| {
        if name.is_empty() {
            return whole(Some(number as u32));
        }
        Heading { label: label.into(), number: Some(number as u32), name: name.into() }
    };
    if let Some((from, number, to)) = text.numbered(&WORDS.chapter).filter(|found| found.1.fract() == 0.) {
        return match text.bracket(from) {
            // "The stairs (chapter 12)"
            Some(open) => named(number, text.part(from, to), text.part(0, open)),
            None => named(number, text.part(0, to), text.part(to, all)),
        };
    }
    // "12. The stairs", but not "12 chairs".
    let digits = text.skip(0, |c| c.is_ascii_digit());
    let next = text.skip(digits, char::is_whitespace);
    let closed = match text.chars.get(next) {
        None => true,
        Some('.' | ':' | ')') => next == digits,
        Some(&c) => next > digits && matches!(c, '\u{2013}' | '\u{2014}'),
    };
    match text.number(0).filter(|(number, _)| (1..=4).contains(&digits) && closed && number.fract() == 0.) {
        Some((number, _)) => named(number, text.part(0, digits), text.part(digits, all).trim_start_matches([')', ' ']).to_owned()),
        None => whole(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::rows;

    #[test]
    fn a_title_falls_apart_around_its_volume() {
        // Series, unit, number and name.
        for (title, wanted) in rows::<(String, Option<(String, u8, f32, String)>)>("titles.parts") {
            let found = parts(&title).map(|p| (p.series, p.unit as u8, p.number, p.name));
            assert_eq!(found, wanted, "{title}");
        }
    }

    #[test]
    fn short_titles_do_not_repeat_the_series() {
        for (title, series, number, wanted) in rows::<(String, Option<String>, Option<f32>, String)>("titles.short") {
            assert_eq!(short(&title, series.as_deref(), number), wanted, "{title} of {series:?} {number:?}");
        }
    }

    #[test]
    fn chapters_have_a_label_a_number_and_a_name() {
        for (title, label, number, name) in rows::<(String, String, Option<u32>, String)>("titles.chapters") {
            let found = heading(&title);
            assert_eq!((found.label.as_ref(), found.number, found.name.as_ref()), (label.as_str(), number, name.as_str()), "{title}");
        }
        assert_eq!(heading("Chapter 3: The door").title(), "Chapter 3. The door");
        assert_eq!(heading("The door").title(), "The door");
    }

    #[test]
    fn numbers_are_known_in_every_form() {
        assert!(["12", "XIV", "Third", "two", "2.5"].iter().all(|word| is_number(word)));
        assert!(["", "door", "12th floor", "IIx"].iter().all(|word| !is_number(word)));
    }
}
