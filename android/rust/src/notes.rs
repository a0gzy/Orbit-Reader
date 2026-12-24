//! Footnotes. A sign in the text, "12" or "[12]" or "*", is a link, and the parser says where it leads. Here is told which
//! links are such signs, and which words belong to the note at the other end. Every program that makes books writes them in
//! another way: the shapes are in the tests.
use orbit_core::{
    books::{Form, Link},
    shelf::StoredChapter,
};
use std::ops::Range;

/// More of a note is not shown beside its sign: it can be read in the book.
const LONGEST: usize = 1200;
/// A note that stands among the text itself ends with its own paragraph when more characters than this follow and no other note: they are
/// the story.
const STORY: usize = 600;

const ARROWS: [char; 6] = ['\u{2190}', '\u{2191}', '\u{21a9}', '^', '\u{fe0e}', '\u{fe0f}'];
const SYMBOLS: [char; 4] = ['*', '\u{2020}', '\u{2021}', '\u{a7}'];

fn drawn(c: char) -> bool {
    !c.is_whitespace() && !matches!(c, '\u{ad}' | '\u{200b}' | '\u{feff}')
}

fn is_bracket(c: char) -> bool {
    matches!(c, '[' | ']' | '{' | '}' | '(' | ')')
}

/// What stands before the number of a note, and what stands behind it.
fn opens(c: char) -> bool {
    matches!(c, '[' | '{' | '(') || ARROWS.contains(&c)
}

fn closes(c: char) -> bool {
    matches!(c, ']' | '}' | ')' | '.' | ':' | ' ' | '\t' | '\u{a0}' | '\u{2013}' | '\u{2014}') || ARROWS.contains(&c)
}

/// The figure that a small and high one stands for.
fn figure(c: char) -> Option<char> {
    let value = match c {
        '\u{b9}' => 1,
        '\u{b2}' => 2,
        '\u{b3}' => 3,
        '\u{2070}' => 0,
        '\u{2074}'..='\u{2079}' => c as u32 - 0x2070,
        _ => return None,
    };
    char::from_digit(value, 10)
}

/// The sign without its brackets, with ordinary figures: what the note begins with too.
fn label(sign: &[char]) -> String {
    let bare = sign.iter().copied().filter(|c| drawn(*c) && !is_bracket(*c) && !ARROWS.contains(c));
    bare.map(|c| figure(c).unwrap_or(c)).collect()
}

/// Whether these letters can be the sign of a note: "12", "*", "[3]", "b", "xviii".
fn is_mark(words: &[char]) -> bool {
    let bare = label(words);
    let all = |test: fn(char) -> bool| bare.chars().all(test);
    let count = bare.chars().count();
    let roman = count <= 7 && (all(|c| "ivxlc".contains(c)) || all(|c| "IVXLC".contains(c)));
    let letters = count <= 3 && all(char::is_alphabetic) || roman;
    count > 0 && (letters || count <= 4 && (all(|c| c.is_ascii_digit()) || all(|c| SYMBOLS.contains(&c))))
}

/// The characters of the sign of a note, when a link is one: short, and above the line, or close behind a word, or in brackets.
/// The number with which a paragraph begins is none: there the note itself leads back. The brackets belong to the sign, also when
/// they stand outside of the link. `text` is that of the chapter.
pub fn sign(text: &[char], chapter: &StoredChapter, link: &Link) -> Option<Range<usize>> {
    let (mut from, mut to) = (link.from, link.to.min(text.len()));
    if from >= to || !is_mark(&text[from..to]) {
        return None;
    }
    let pair = |open: Option<&char>, close: Option<&char>| matches!((open, close), (Some('['), Some(']')) | (Some('{'), Some('}')));
    if from > 0 && pair(text.get(from - 1), text.get(to)) {
        (from, to) = (from - 1, to + 1);
    }
    let mut before = text[..from].iter().rev().take_while(|c| **c != '\n');
    if !before.clone().any(|c| drawn(*c)) {
        return None;
    }
    // Nor is it the number of a page, alone in a cell of a table: in the text cells follow each other without a space.
    let cell = chapter.forms.partition_point(|form| form.from < from);
    if chapter.forms[cell..].iter().take_while(|form| form.from == from).any(|form| form.column > 0) {
        return None;
    }
    let first = chapter.runs.partition_point(|run| run.to <= from);
    let raised = chapter.runs[first..].iter().take_while(|run| run.from < to).any(|run| run.style.raised);
    let apart = |c: char| matches!(c, '(' | '[' | '{' | '\u{ab}' | '\u{201e}' | '\u{2014}' | '\u{2013}' | '-' | '/');
    let bracketed = pair(text.get(from), text.get(to - 1));
    (raised || before.next().is_some_and(|c| if drawn(*c) { !apart(*c) } else { bracketed })).then_some(from..to)
}

/// A line of a chapter that has something in it: its characters without the white space at both ends, and where it really begins.
struct Line {
    start: usize,
    from: usize,
    to: usize,
}

fn lines(text: &[char]) -> Vec<Line> {
    let mut out = Vec::new();
    let mut at = 0;
    for line in text.split(|c| *c == '\n') {
        if let (Some(first), Some(last)) = (line.iter().position(|c| drawn(*c)), line.iter().rposition(|c| drawn(*c))) {
            out.push(Line { start: at, from: at + first, to: at + last + 1 });
        }
        at += line.len() + 1;
    }
    out
}

/// What follows the sign at the beginning of a note: "12. Words", "[12] Words", also "12Words" where the figures stand above the line.
fn after(line: &[char], label: &str) -> Option<usize> {
    let begin = line.iter().position(|c| !opens(*c))?;
    let count = label.chars().count();
    let found = line.get(begin..begin + count).filter(|_| count > 0)?;
    if !found.iter().map(|c| figure(*c).unwrap_or(*c)).eq(label.chars()) {
        return None;
    }
    let goes_on = |c: char| c.is_ascii_digit() || label.ends_with(c) || c.is_alphabetic() && label.ends_with(char::is_alphabetic);
    let rest = begin + count;
    (!line.get(rest).is_some_and(|c| goes_on(*c))).then_some(rest)
}

/// What follows any number at the beginning of a line: "12. ", "[12]", "12" alone. A number that is only followed by a space may be a year.
fn numbered(line: &[char]) -> Option<usize> {
    let begin = line.iter().position(|c| !opens(*c))?;
    let count = line[begin..].iter().take_while(|c| c.is_ascii_digit()).count();
    let rest = begin + count;
    let closed = match line.get(rest) {
        None => true,
        Some(c) => matches!(c, ']' | '}' | ')' | '.' | ':') || begin > 0 && !drawn(*c),
    };
    (closed && (1..=4).contains(&count)).then_some(rest)
}

/// A chapter with notes in it.
struct Notes<'a> {
    chapter: &'a StoredChapter,
    text: &'a [char],
    lines: Vec<Line>,
}

impl Notes<'_> {
    fn words(&self, line: &Line) -> &[char] {
        &self.text[line.from..line.to]
    }

    /// Where the link ends with which a line begins and which leads back to the text, "1" or "[<-1]" or an arrow: such a line begins a note.
    fn way_back(&self, line: &Line) -> Option<usize> {
        let first = self.chapter.links.partition_point(|link| link.from < line.from);
        let link = self.chapter.links[first..].first().filter(|link| link.from <= line.from + 2 && link.to <= line.to)?;
        let words = &self.text[link.from.min(link.to)..link.to];
        let before = self.text[line.from..link.from].iter().all(|c| opens(*c) || !drawn(*c));
        (before && (is_mark(words) || label(words).is_empty() && words.iter().any(|c| ARROWS.contains(c)))).then_some(link.to - line.from)
    }

    fn is_heading(&self, line: &Line) -> bool {
        let first = self.chapter.forms.partition_point(|form| form.from < line.from);
        self.chapter.forms[first..].iter().take_while(|form| form.from < line.to).any(|form| form.heading > 0)
    }

    /// The item of a list at a place: the outermost that begins there, or the innermost around it.
    fn item(&self, at: usize) -> Option<&Form> {
        let last = self.chapter.forms.partition_point(|form| form.from <= at + 1);
        let around = || self.chapter.forms[..last].iter().filter(|form| form.depth > 0 && at < form.to);
        around().find(|form| form.from + 1 >= at).or_else(|| around().next_back())
    }

    /// The lines behind the first one that belong to the same note. `next`: there begins another one, as the other signs of the text say.
    /// `bare`: the first line is only its number. `among`: the note stands in the chapter of its sign, and the story may go on behind it.
    fn more(&self, own: usize, next: Option<usize>, label: &str, bare: bool, among: bool) -> &[Line] {
        let symbols = label.chars().all(|c| SYMBOLS.contains(&c));
        // The next one, or the first one of another chapter.
        let following = label.parse::<u32>().map(|n| [(n + 1).to_string(), "1".to_owned()]);
        let begins = |line: &Line| {
            let words = self.words(line);
            next.is_some_and(|next| next < line.to)
                || numbered(words).is_some()
                || following.as_ref().is_ok_and(|following| following.iter().any(|label| after(words, label).is_some()))
                || self.way_back(line).is_some()
                || symbols && SYMBOLS.contains(&words[0])
        };
        let rest = &self.lines[own + 1..];
        let mut heads = rest.iter().enumerate();
        let end = heads.position(|(n, line)| begins(line) || self.is_heading(line) && !(bare && n == 0));
        let more = &rest[..end.unwrap_or(rest.len())];
        let (true, Some(first), Some(last)) = (among, more.first(), more.last()) else { return more };
        // Another note says that this one is over, unless its sign stands before it: then that is the story.
        let sure = end.is_some_and(|end| begins(&rest[end]));
        let from = self.chapter.links.partition_point(|link| link.from < first.from);
        let story = self.chapter.links[from..].iter().take_while(|link| link.from < last.to).any(|link| sign(self.text, self.chapter, link).is_some());
        // The words of a bare number stand under it.
        if story || !sure && last.to - first.from > STORY { &more[..usize::from(bare)] } else { more }
    }
}

/// The words of the note to which a link of the chapter `own` leads, and their place in the chapter `there`: the line at that place and
/// those behind it that still belong to it. `None` when nothing stands there.
pub fn note(own: &StoredChapter, link: &Link, there: &StoredChapter) -> Option<(usize, String)> {
    let label = label(&own.text.chars().skip(link.from).take(link.to.saturating_sub(link.from)).collect::<Vec<_>>());
    let text: Vec<char> = there.text.chars().collect();
    let notes = Notes { chapter: there, text: &text, lines: lines(&text) };
    let n = notes.lines.partition_point(|line| line.start <= link.offset).saturating_sub(1);
    let line = notes.lines.get(n)?;
    let words = notes.words(line);
    // In FB2 every note is a chapter that is called like its sign, and its number does not stand in the text.
    let title: Vec<char> = there.title.trim().chars().collect();
    let bare = numbered(&title).is_some_and(|rest| title[rest..].iter().all(|c| closes(*c)));
    let alone = link.offset == 0 && words != title && (bare || !label.is_empty() && self::label(&title) == label);

    // How many letters of the first line are the number, and the lines behind it.
    let back = notes.way_back(line);
    let (number, more): (usize, &[Line]) = if alone {
        (0, &notes.lines[n + 1..])
    } else if let Some(item) = notes.item(link.offset) {
        // Where the list counts, figures in its items are words.
        let counts = item.sign.contains(char::is_alphanumeric);
        let rest = &notes.lines[n + 1..];
        let number = back.or_else(|| after(words, &label).filter(|_| !counts));
        (number.unwrap_or(0), &rest[..rest.iter().take_while(|line| line.from < item.to).count()])
    } else {
        let next = own.links.iter().filter(|other| other.chapter == link.chapter && other.offset > link.offset).map(|other| other.offset).min();
        match back.or_else(|| after(words, &label)).or_else(|| numbered(words)) {
            Some(number) => (number, notes.more(n, next, &label, words[number..].iter().all(|c| closes(*c)), std::ptr::eq(own, there))),
            // "Note 1" over its words.
            None if notes.is_heading(line) => (words.len(), notes.more(n, next, &label, true, std::ptr::eq(own, there))),
            None => (0, &[]),
        }
    };
    let begin = if number == 0 { 0 } else { number + words[number..].iter().take_while(|c| closes(**c)).count() };
    let mut out: String = words[begin..].iter().collect();
    for line in more {
        if out.chars().count() >= LONGEST {
            break;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.extend(notes.words(line));
    }
    let out = out.replace('\u{fffc}', "");
    // Many notes end with a way back to their sign.
    let out = out.trim().trim_end_matches(|c: char| ARROWS.contains(&c) || c.is_whitespace());
    if out.is_empty() {
        return None;
    }
    let short: String = out.chars().take(LONGEST).collect();
    Some((line.from, if short.len() < out.len() { short.trim_end().to_owned() + "\u{2026}" } else { short }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::books::{Run, Style};

    fn chapter(title: &str, text: &str, links: Vec<Link>) -> StoredChapter {
        StoredChapter { title: title.into(), text: text.into(), links, ..Default::default() }
    }

    fn place(text: &str, words: &str) -> usize {
        text[..text.find(words).unwrap()].chars().count()
    }

    /// The first place of some words in a text, as a link that leads nowhere.
    fn link_at(text: &str, words: &str) -> Link {
        let from = place(text, words);
        Link { from, to: from + words.chars().count(), chapter: 0, offset: 0 }
    }

    #[test]
    fn signs_are_told_from_other_links() {
        let raised = |from, to| Run { from, to, style: Style { raised: true, ..Style::default() } };
        let seen = |text: &str, words: &str, runs: Vec<Run>, forms: Vec<Form>| {
            let chapter = StoredChapter { text: text.into(), runs, forms, ..Default::default() };
            sign(&text.chars().collect::<Vec<_>>(), &chapter, &link_at(text, words)).map(|sign| text.chars().skip(sign.start).take(sign.len()).collect::<String>())
        };
        let is = |text: &str, words: &str, runs: Vec<Run>| seen(text, words, runs, vec![]).is_some();
        for sign in ["[12]", "12", "*", "**", "{3}", "\u{b9}\u{b2}", "a", "\u{2020}", "[xviii]", "viii"] {
            assert!(is(&format!("Море{sign} и лодка"), sign, vec![]), "{sign}");
        }
        // Other links: a chapter of a printed table of contents, a word, a year, the number in a list.
        assert!(!is("Содержание\nГлава 1. Маяк", "Глава 1. Маяк", vec![]));
        assert!(!is("Смотри примечание", "примечание", vec![]) && !is("Смотри Нева", "Нева", vec![]));
        assert!(!is("Это было в 1998", "1998", vec![]) && !is("Смотри (12)", "12", vec![]));
        // Behind a space a figure is only a sign when it stands above the line, or in brackets of its own.
        assert!(!is("Море 12 и лодка", "12", vec![]) && is("Море 12 и лодка", "12", vec![raised(5, 7)]));
        assert!(!is("Море 12 и лодка", "12", vec![raised(0, 4), raised(8, 9)]) && is("Море\u{a0}[1] и лодка", "[1]", vec![]));
        // With it begins the note, and it leads back to the text.
        assert!(!is("Море.\n[12] Большое.", "[12]", vec![]) && !is("1 Первое", "1", vec![raised(0, 1)]) && !is("[1] Первое", "1", vec![raised(0, 3)]));
        // The brackets stand outside of the link: they belong to the sign all the same.
        assert_eq!(seen("Море[1] и лодка", "1", vec![], vec![]).as_deref(), Some("[1]"));
        assert_eq!((seen("Море[1", "1", vec![], vec![]), seen("Море(1)", "1", vec![], vec![])), (None, None));
        // The page of a printed contents in the second cell of a table.
        let cell = |from, to, column| Form { from, to, column, ..Form::default() };
        assert_eq!(seen("Маяк12", "12", vec![], vec![cell(0, 4, 1), cell(4, 6, 2)]), None);
        // A link that lies behind the end of its text, as a damaged file may have it.
        assert_eq!(sign(&['a'], &StoredChapter::default(), &Link { from: 4, to: 9, chapter: 0, offset: 0 }), None);
    }

    /// The note of the first sign "1" of a story, which leads to `at` in `there`; the second one leads to `next`.
    fn told(there: &StoredChapter, sign: &str, at: &str, next: Option<&str>) -> Option<String> {
        let story = format!("Лодка{sign} и море2.");
        let to = |words: &str, link: Link| Link { chapter: 1, offset: place(&there.text, words), ..link };
        let mut links = vec![to(at, link_at(&story, sign))];
        links.extend(next.map(|next| to(next, link_at(&story, "2"))));
        let own = chapter("Глава", &story, links);
        note(&own, &own.links[0], there).map(|(_, words)| words)
    }

    #[test]
    fn a_sign_finds_the_words_of_its_note() {
        // The number raised without a space behind it, two paragraphs, the way back; the next note belongs to another sign.
        let text = "Heading\n\n1First.\n\nMore of it. \u{21a9}\n\n2 Second.\n\nMore.\n\nThird without a number.\n\nFourth.";
        let notes = chapter("Words", text, vec![]);
        assert_eq!(told(&notes, "1", "1First", Some("2 Second")).unwrap(), "First.\nMore of it.");
        assert_eq!(told(&notes, "2", "2 Second", None).unwrap(), "Second.\nMore.\nThird without a number.\nFourth.");
        assert_eq!(told(&notes, "a", "without", None).unwrap(), "Third without a number.");
        // A note of FB2 is a chapter of its own, with all its lines; its title is the number or the sign.
        for title in ["1", "[1]", "1."] {
            assert_eq!(told(&chapter(title, "2 miles.\n\n3 miles.", vec![]), "1", "2 miles", None).unwrap(), "2 miles.\n3 miles.", "{title}");
        }
        assert_eq!(told(&chapter("*", "Miles.\n\nMore.", vec![]), "*", "Miles", None).unwrap(), "Miles.\nMore.");
        // Nothing stands there, or only a picture.
        assert_eq!((told(&chapter("Notes", " \n", vec![]), "1", " ", None), told(&chapter("1", "\u{fffc}", vec![]), "1", "\u{fffc}", None)), (None, None));
        // Behind the end of the chapter lies its last paragraph.
        let own = chapter("One", "Ship1", vec![Link { from: 4, to: 5, chapter: 1, offset: 99 }]);
        assert_eq!(note(&own, &own.links[0], &chapter("Notes", "1. First.", vec![])), Some((0, "First.".into())));
        let long = format!("1. {}", "word ".repeat(600));
        let words = told(&chapter("Notes", &long, vec![]), "1", "1.", None).unwrap();
        assert!(words.ends_with('\u{2026}') && words.chars().count() <= LONGEST + 1);
    }

    #[test]
    fn a_note_ends_where_the_next_one_begins() {
        // Notes under a chapter that has only a number for a title.
        let text = "Утро.\n\n1 Рыбацкая.\n\n2 Северный.";
        assert_eq!(told(&chapter("5", text, vec![]), "1", "1 Рыб", Some("2 Сев")).unwrap(), "Рыбацкая.");
        // The last sign of a chapter: the next note belongs to the next chapter, and only its beginning tells it. By its asterisk,
        let text = "* Рыбацкая.\n* Северный.\n* Из третьей главы.";
        assert_eq!(told(&chapter("Примечания", text, vec![]), "*", "* Рыб", None).unwrap(), "Рыбацкая.");
        // by its way back to the text,
        let text = "[i] Рыбацкая.\n\nСтарая.\n\n[ii] Северный.";
        let back = vec![link_at(text, "[i]"), link_at(text, "[ii]")];
        assert_eq!(told(&chapter("Примечания", text, back), "i", "[i] Рыб", None).unwrap(), "Рыбацкая.\nСтарая.");
        let text = "7Рыбацкая.\n9Северный.";
        let back = vec![link_at(text, "7"), link_at(text, "9")];
        assert_eq!(told(&chapter("Примечания", text, back), "7", "7Рыб", None).unwrap(), "Рыбацкая.");
        // by the number that follows,
        assert_eq!(told(&chapter("Примечания", "1 Рыбацкая.\n2 Северный.", vec![]), "1", "1 Рыб", None).unwrap(), "Рыбацкая.");
        // or by a number that begins anew,
        assert_eq!(told(&chapter("Примечания", "5 Рыбацкая.\n1 Чужая.\n2 И эта.", vec![]), "5", "5 Рыб", None).unwrap(), "Рыбацкая.");
        // or because its place lies inside of the paragraph.
        let text = "† Рыбацкая.\n\n‡ Северный.";
        assert_eq!(told(&chapter("Примечания", text, vec![]), "†", "† Рыб", Some("Северный")).unwrap(), "Рыбацкая.");
        // As calibre writes the notes of Word.
        let text = "[\u{2190}1]\n\nРыбацкая.\n\nСтарая.\n\n[\u{2190}2]\n\nСеверный.";
        let back = vec![link_at(text, "\u{2190}1"), link_at(text, "\u{2190}2")];
        assert_eq!(told(&chapter("Примечания", text, back), "1", "[\u{2190}1", None).unwrap(), "Рыбацкая.\nСтарая.");
    }

    #[test]
    fn the_story_is_no_part_of_a_note() {
        // The note stands in the chapter of its sign; every "<n>" in the text is a sign that leads to the place of "=n=".
        let told = |text: &str| {
            let (mut plain, mut signs, mut places) = (String::new(), Vec::new(), Vec::new());
            for (n, part) in text.split(['<', '>', '=']).enumerate() {
                match n % 2 {
                    0 => plain += part,
                    _ if text.contains(&format!("={part}=")) && places.len() < signs.len() => places.push((part.to_owned(), plain.chars().count())),
                    _ => {
                        let from = plain.chars().count();
                        plain += part;
                        signs.push((part.to_owned(), from, plain.chars().count()));
                    }
                }
            }
            let links = signs.iter().map(|(name, from, to)| Link { from: *from, to: *to, chapter: 0, offset: places.iter().find(|(place, _)| place == name).unwrap().1 });
            let own = chapter("Глава", &plain, links.collect());
            note(&own, &own.links[0], &own).map(|(_, words)| words).unwrap()
        };
        // Right behind its paragraph, and the story goes on for long, or not for long.
        let story = "Ветер стих к вечеру.\n\n";
        assert_eq!(told(&format!("Лодка<1> пришла.\n\n=1=[1] Рыбацкая.\n\n{}", story.repeat(40))), "Рыбацкая.");
        assert_eq!(told("Лодка<1> пришла.\n\n=1=[1] Рыбацкая.\n\nСтарая."), "Рыбацкая.\nСтарая.");
        // The sign of the next note stands in the story between the two.
        assert_eq!(told("Лодка<1> пришла.\n\n=1=[1] Рыбацкая.\n\nВетер стих<2> к вечеру.\n\n=2=[2] Северный."), "Рыбацкая.");
        // Only its number stands on the first line.
        assert_eq!(told(&format!("Лодка<1> пришла.\n\n=1=1\n\nРыбацкая.\n\n{}", story.repeat(40))), "Рыбацкая.");
    }

    #[test]
    fn a_heading_ends_a_note() {
        // The names of the chapters stand between their notes.
        let text = "[1] Рыбацкая.\n\nСтарая.\n\nГлава 2\n\n[1] Чужая.";
        let mut there = chapter("Примечания", text, vec![]);
        there.forms = vec![Form { from: place(text, "Глава 2"), to: place(text, "Глава 2") + 7, heading: 1, ..Form::default() }];
        assert_eq!(told(&there, "1", "[1]", None).unwrap(), "Рыбацкая.\nСтарая.");
        // One that stands over the words is their name.
        let text = "Примечание 1\n\nРыбацкая.\n\nПримечание 2\n\nСеверный.";
        let mut there = chapter("Примечания", text, vec![]);
        let head = |words: &str| Form { from: place(text, words), to: place(text, words) + words.chars().count(), heading: 3, ..Form::default() };
        there.forms = vec![head("Примечание 1"), head("Примечание 2")];
        assert_eq!(told(&there, "1", "Примечание 1", None).unwrap(), "Рыбацкая.");
        // In a chapter of notes a long one is shown with all its verses, also the last one.
        let verses = "Ветер стих к вечеру.\n".repeat(30);
        assert_eq!(told(&chapter("Примечания", &format!("1. Гораций:\n\n{verses}"), vec![]), "1", "1.", None).unwrap(), format!("Гораций:\n{}", verses.trim_end()));
    }

    #[test]
    fn a_line_may_begin_with_white_space_that_stays_in_the_text() {
        for space in ["\u{a0}", "\u{3000}\u{3000}", "\u{ad}"] {
            let there = chapter("Примечания", &format!("Примечания\n\n{space}1. Рыбацкая.\n\n{space}2. Северный."), vec![]);
            // The place of a note is that of its paragraph, before the white space.
            assert_eq!(told(&there, "1", &format!("{space}1."), Some(&format!("{space}2."))).unwrap(), "Рыбацкая.");
            assert_eq!(told(&there, "2", &format!("{space}2."), None).unwrap(), "Северный.");
        }
    }

    #[test]
    fn figures_that_are_words_stay() {
        // An item of a list has its number from the list.
        let text = "1 Кор. 13:4.\n\nИ дальше.\n\n1812 год был тёплым.";
        let mut there = chapter("Примечания", text, vec![]);
        let item = |from: usize, to: usize| Form { from, to, depth: 1, sign: "1.".into(), ..Form::default() };
        there.forms = vec![item(0, place(text, "\n\n1812")), item(place(text, "1812"), text.chars().count())];
        assert_eq!(told(&there, "1", "1 Кор", None).unwrap(), "1 Кор. 13:4.\nИ дальше.");
        assert_eq!(told(&there, "2", "1812", None).unwrap(), "1812 год был тёплым.");
        // One that does not count may have its numbers in the text, and a way back in a paragraph of its own.
        let text = "1. Рыбацкая.\n\n\u{21a9}";
        let mut there = chapter("Примечания", text, vec![]);
        there.forms = vec![Form { from: 0, to: text.chars().count(), depth: 1, sign: "\u{2022}".into(), ..Form::default() }];
        assert_eq!(told(&there, "1", "1.", None).unwrap(), "Рыбацкая.");
        // Without a number before it a year is no number of a note, but "57." is one, whatever the sign says.
        assert_eq!(told(&chapter("Примечания", "1812 год был тёплым.", vec![]), "1", "1812", None).unwrap(), "1812 год был тёплым.");
        assert_eq!(told(&chapter("Примечания", "57. Рыбацкая.", vec![]), "1", "57.", None).unwrap(), "Рыбацкая.");
    }
}
