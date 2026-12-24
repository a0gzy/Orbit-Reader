//! Footnotes. In the text stands a small raised sign, "12" or "[12]". Often it is a link and says itself where its words are. Otherwise they lie
//! somewhere behind it: as a chapter of its own that is called "12" (so the notes of FB2 books come out), in a chapter of notes, or under
//! the text of the same chapter. Then only the number tells which sign belongs to which words: it is looked for in these places, and what
//! is not found is no footnote.
use super::{accent, source::Texts, text::Source, *};
use orbit_core::books::Link;

/// What a sign leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct Footnote {
    pub place: Place,
    pub words: SharedString,
}

/// The sign that was asked about last, and what was found.
#[derive(Default)]
pub(super) struct Asked {
    sign: Option<Place>,
    found: Option<Footnote>,
    _looking: Option<Task<()>>,
}

/// More of a note is not shown beside its sign.
const LONGEST: usize = 600;
/// So many chapters may stand behind the notes: about the author, other books.
const BEHIND: usize = 6;
/// And so many paragraphs may one note under a chapter have.
const PARAGRAPHS: usize = 4;

/// What may stand before the number of a note: calibre writes the way back there, "[\u{2190}1]".
const BEFORE: [char; 5] = ['[', '{', '(', '\u{2190}', '\u{2191}'];

/// Paragraphs with the character where each begins.
fn paragraphs(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    text.split('\n').filter_map(move |line| {
        let from = at;
        at += line.chars().count() + 1;
        (!line.trim().is_empty()).then_some((from, line.trim()))
    })
}

/// The number at the beginning of a paragraph, "12." or "[12]" or alone, and what follows it.
fn numbered(paragraph: &str) -> Option<(&str, &str)> {
    let inner = paragraph.trim_start_matches(BEFORE);
    let end = inner.find(|c: char| !c.is_ascii_digit()).unwrap_or(inner.len());
    let (number, rest) = inner.split_at(end);
    let closed = rest.is_empty() || rest.starts_with([']', '}', ')', '.', ' ', '\u{a0}', ':']);
    let rest = rest.trim_start_matches([']', '}', ')', '.', ':', ' ', '\u{a0}', '\u{2013}', '\u{2014}']);
    (closed && (1..=4).contains(&number.len())).then_some((number, rest))
}

/// The words of a note that begins with this number somewhere in a text, up to the next one: its place there, and they.
fn listed(text: &str, from: usize, begins: impl Fn(&str) -> bool) -> Option<(usize, String)> {
    let mut lines = paragraphs(text).skip_while(|(at, line)| *at < from || !begins(line));
    let (at, first) = lines.next()?;
    let mut words = numbered(first).map_or(first, |(_, rest)| rest).to_owned();
    for (_, line) in lines.take_while(|(_, line)| numbered(line).is_none()) {
        if words.chars().count() >= LONGEST {
            break;
        }
        words += if words.is_empty() { "" } else { "\n" };
        words += line;
    }
    (!words.is_empty()).then_some((at, words))
}

/// The sign without its brackets, with ordinary figures: what the note begins with too.
fn label(sign: &str) -> String {
    let bare = sign.chars().filter(|c| !matches!(c, '[' | ']' | '{' | '}' | '(' | ')') && !c.is_whitespace());
    bare.map(|c| accent::figure(c).unwrap_or(c)).collect()
}

/// What follows the sign at the beginning of a note: "12. Words", "[12] Words", also "12Words" where the figures stand above the line.
fn after<'a>(line: &'a str, label: &str) -> Option<&'a str> {
    let rest = line.trim_start_matches(BEFORE).strip_prefix(label).filter(|_| !label.is_empty())?;
    let goes_on = |c: char| c.is_ascii_digit() || label.ends_with(c) || c.is_alphabetic() && label.ends_with(char::is_alphabetic);
    (!rest.starts_with(goes_on)).then(|| rest.trim_start_matches([']', '}', ')', '.', ':', ' ', '\u{a0}', '\u{2013}', '\u{2014}']))
}

/// The number at the very beginning of a paragraph, whatever follows.
fn leading(line: &str) -> Option<u32> {
    let inner = line.trim_start_matches(BEFORE);
    let end = inner.find(|c: char| !c.is_ascii_digit()).unwrap_or(inner.len());
    inner[..end].parse().ok().filter(|_| end <= 3)
}

/// A note under the text of its chapter: the last paragraphs of that, when their numbers follow each other. A list in the middle of the text
/// is none.
fn under(text: &str, from: usize, label: &str) -> Option<(usize, String)> {
    let wanted: u32 = label.parse().ok()?;
    let lines: Vec<(usize, &str)> = paragraphs(text).filter(|(at, _)| *at > from).collect();
    let (mut found, mut end, mut next, mut others) = (None, lines.len(), None, 0);
    for (n, (_, line)) in lines.iter().enumerate().rev() {
        match leading(line).filter(|number| next.is_none_or(|next: u32| next == *number + 1)) {
            Some(number) => {
                if number == wanted {
                    found = Some(n..end);
                }
                (next, end, others) = (Some(number), n, 0);
            }
            None => others += 1,
        }
        if others > PARAGRAPHS || found.is_some() {
            break;
        }
    }
    let note = &lines[found?];
    let first = after(note[0].1, label)?;
    let words = std::iter::once(first).chain(note[1..].iter().map(|(_, line)| *line)).filter(|line| !line.is_empty());
    let words = words.collect::<Vec<_>>().join("\n");
    (!words.is_empty()).then_some((note[0].0, words))
}

/// The words to which a link leads: its paragraph, and those behind it that still belong to the same note. `links` are those of the chapter
/// where the sign stands: where another one leads the next note begins.
fn led(source: &Source, link: &Link, links: &[Link], label: &str) -> Option<(usize, String)> {
    let next = links.iter().filter(|other| other.chapter == link.chapter && other.offset > link.offset).map(|other| other.offset).min();
    let lines: Vec<(usize, &str)> = paragraphs(&source.text).collect();
    let own = lines.partition_point(|(at, _)| *at <= link.offset).checked_sub(1)?;
    // In FB2 every note is a chapter that is called like its sign.
    let alone = numbered(source.title.trim()).is_some_and(|(_, rest)| rest.is_empty()) || source.title.trim() == label;
    let (at, line) = lines[own];
    let first = if alone { None } else { after(line, label).or_else(|| numbered(line).map(|(_, rest)| rest)) };
    let mut words = first.unwrap_or(line).to_owned();
    if alone || first.is_some() {
        let more = lines[own + 1..].iter().take_while(|(at, line)| alone || next.is_none_or(|next| *at < next) && numbered(line).is_none());
        for (_, line) in more {
            if words.chars().count() >= LONGEST {
                break;
            }
            words += if words.is_empty() { "" } else { "\n" };
            words += line;
        }
    }
    // Many notes end with a way back to their sign.
    let words = words.trim_end_matches(['\u{21a9}', '\u{2191}', '\u{fe0e}', '\u{fe0f}', '^', ' ', '\u{a0}']);
    (!words.is_empty()).then(|| (at, words.to_owned()))
}

/// Looks for the note behind a sign, "12" or "[12]" or "*", as it stands at a place.
fn find(texts: &Texts, sign: Place, words: &str) -> Option<Footnote> {
    let note = |chapter: usize, (offset, words): (usize, String)| {
        let short: String = words.chars().take(LONGEST).collect();
        let words = if short.len() < words.len() { short.trim_end().to_owned() + "\u{2026}" } else { words };
        Footnote { place: Place { chapter, offset }, words: words.into() }
    };
    let (own, label) = (texts.chapter(sign.chapter), label(words));
    let end = sign.offset + words.chars().count();
    if let Some(link) = own.links.iter().find(|link| link.from < end && link.to > sign.offset)
        && let Some(found) = led(&texts.chapter(link.chapter), link, &own.links, &label)
    {
        return Some(note(link.chapter, found));
    }
    // A sign in brackets has a note in brackets when that stands under its own chapter: "12." begins the item of any list. For a raised
    // figure it is one of the paragraphs that end the chapter.
    let bracket = |line: &str| line.starts_with(['[', '{']) && numbered(line).is_some_and(|(n, _)| n == label);
    let raised = !words.starts_with(['[', '{']);
    if let Some(found) = listed(&own.text, sign.offset + 1, bracket).or_else(|| under(&own.text, sign.offset, &label).filter(|_| raised)) {
        return Some(note(sign.chapter, found));
    }
    if !label.chars().all(|c| c.is_ascii_digit()) {
        // An asterisk has its note on the same page of the printed book: soon after it.
        let words = |line: &str| after(line, &label).is_some_and(|rest| rest.contains(char::is_alphabetic));
        let (at, line) = paragraphs(&own.text).find(|(at, line)| *at > sign.offset && words(line))?;
        return after(line, &label).map(|rest| note(sign.chapter, (at, rest.to_owned())));
    }
    let mut others = 0;
    for chapter in (sign.chapter + 1..texts.len()).rev() {
        let source = texts.chapter(chapter);
        let title = source.title.trim();
        let all = title.to_lowercase();
        if let Some((n, "")) = numbered(title) {
            if n == label {
                let words = listed(&source.text, 0, |_| true)?;
                return Some(note(chapter, words));
            }
        } else if words::lists().notes.begin(&all) {
            let found = listed(&source.text, 0, |line| numbered(line).is_some_and(|(n, _)| n == label));
            if let Some(found) = found.or_else(|| under(&source.text, 0, &label)) {
                return Some(note(chapter, found));
            }
        } else {
            others += 1;
            if others > BEHIND {
                break;
            }
        }
    }
    None
}

impl Reader {
    /// The note behind the sign at a place, `words` as they stand there. `None` as long as it is looked for, and when there is none: the
    /// reader is told about again when it was found.
    pub fn footnote(&mut self, sign: Place, words: &str, cx: &mut Context<Self>) -> Option<Footnote> {
        if self.asked.sign == Some(sign) {
            return self.asked.found.clone();
        }
        let texts = self.book.as_ref()?.texts.clone();
        let words = words.to_owned();
        let looking = cx.spawn(async move |this, cx| {
            let found = cx.background_spawn(async move { find(&texts, sign, &words) }).await;
            let _ = this.update(cx, |this, cx| {
                this.asked.found = found;
                cx.notify();
            });
        });
        self.asked = Asked { sign: Some(sign), found: None, _looking: Some(looking) };
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::rows;
    // gpui has a macro of the same name.
    use orbit_core::shelf::StoredChapter;
    use std::prelude::v1::test;

    /// A book of chapters with these titles and texts.
    fn book(chapters: &[(&str, &str)]) -> Texts {
        let chapter =
            |(title, text): &(&str, &str)| StoredChapter { title: (*title).to_owned(), text: (*text).to_owned(), ..Default::default() };
        let store = source::Memory { chapters: chapters.iter().map(chapter).collect(), ..Default::default() };
        Texts::new(Arc::new(store), chapters.len(), Arc::new([]))
    }

    #[test]
    fn a_note_is_found_where_books_keep_it() {
        let [title, other] = &rows::<String>("reader.notes")[..] else { panic!("two titles") };
        let note = |texts: &Texts, number: &str| {
            find(texts, (0, 9).into(), &format!("[{number}]")).map(|note| (note.place, note.words.to_string()))
        };
        let story = ("One", "Ship[2] and sea.\n\n2. No note, only a list.");
        // Chapters of their own, as in FB2, and something behind them.
        let texts = book(&[
            story,
            ("2", "Not this one: the last with this name is."),
            ("1", "First."),
            ("2", "Second.\n\nMore of it."),
            ("About", "Him."),
        ]);
        assert_eq!(note(&texts, "2"), Some(((3, 0).into(), "Second.\nMore of it.".into())));
        assert_eq!(note(&texts, "7"), None);
        // A list in a chapter of notes; the number may stand alone above its words.
        for list in
            ["1. First.\n\n2. Second.\n\n3. Third.", "[1] First.\n[2] Second.\n[3] Third.", "1\n\nFirst.\n\n2\n\nSecond.\n\n3\n\nThird."]
        {
            let texts = book(&[story, (title, list)]);
            let found = note(&texts, "2").unwrap();
            assert_eq!((found.0.chapter, found.1.as_str()), (1, "Second."), "{list}");
            assert!(list.chars().skip(found.0.offset).collect::<String>().trim_start_matches('[').starts_with('2'));
            assert_eq!(note(&texts, "12"), None);
        }
        // Under its own chapter, but not a chapter that only has other words.
        let texts = book(&[("One", "Ship[2] and sea.\n\n2. A list.\n\n[1] First.\n\n[2] Second."), (other, "2. Nothing.")]);
        assert_eq!(note(&texts, "2"), Some(((0, 42).into(), "Second.".into())));
        assert_eq!(note(&book(&[story, (other, "2. Nothing.")]), "2"), None);
    }

    #[test]
    fn a_link_knows_its_note_itself() {
        let link = |from: usize, chapter: usize, offset: usize| Link { from, to: from + 1, chapter, offset };
        let find = |notes: (&str, &str), links: Vec<Link>, sign: usize, words: &str| {
            let mut chapters = [("One", "Ship1 and2 sea."), notes].map(|(title, text)| StoredChapter {
                title: title.to_owned(),
                text: text.to_owned(),
                ..Default::default()
            });
            chapters[0].links = links;
            let store = source::Memory { chapters: chapters.into(), ..Default::default() };
            find(&Texts::new(Arc::new(store), 2, Arc::new([])), (0, sign).into(), words)
                .map(|note| (note.place.offset, note.words.to_string()))
        };
        // The number raised without a space behind it, two paragraphs, the way back; the next note belongs to another sign.
        let text = "Heading\n\n1First.\n\nMore of it. \u{21a9}\n\n2 Second.\n\nMore.\n\nThird without a number.\n\nFourth.";
        let at = |words: &str| text.find(words).map(|byte| text[..byte].chars().count()).unwrap();
        let links = vec![link(4, 1, at("1First")), link(9, 1, at("2 Second"))];
        assert_eq!(find(("Words", text), links.clone(), 4, "1"), Some((9, "First.\nMore of it.".into())));
        assert_eq!(find(("Words", text), links, 9, "2"), Some((at("2 Second"), "Second.\nMore.\nThird without a number.\nFourth.".into())));
        assert_eq!(find(("Words", text), vec![link(4, 1, at("without"))], 4, "a"), Some((at("Third"), "Third without a number.".into())));
        // A note of FB2 is a chapter of its own, with all its lines.
        assert_eq!(find(("1", "2 miles.\n\n3 miles."), vec![link(4, 1, 0)], 4, "1"), Some((0, "2 miles.\n3 miles.".into())));
        // It leads to nothing: then the number is looked for.
        assert_eq!(find(("Notes", "1. First."), vec![link(4, 9, 0)], 4, "1"), Some((0, "First.".into())));
    }

    #[test]
    fn a_raised_number_has_its_note_under_the_chapter() {
        let note = |text: &str, sign: &str| {
            find(&book(&[("One", text), ("Two", "1. Nothing.")]), (0, 4).into(), sign).map(|note| note.words.to_string())
        };
        let text =
            "Ship1 and sea.\n\n1. An item\n2. Another item\n\nIt was late.\n\nHe went.\n\n1 First.\n\n2Second.\n\nMore of it.\n\n3 Third.";
        assert_eq!(
            (note(text, "1"), note(text, "2"), note(text, "3"), note(text, "4")),
            (Some("First.".into()), Some("Second.\nMore of it.".into()), Some("Third.".into()), None)
        );
        assert_eq!(note(text, "\u{b2}"), note(text, "2"));
        // Only a list, and the story goes on behind it.
        let more = "Wind.\n\n".repeat(6);
        assert_eq!(note(&format!("Ship1 and sea.\n\n1. An item\n\n{more}"), "1"), None);
        // Asterisks.
        let text = "Ship* and sea**.\n\n* * *\n\n* Not a boat.\n\n** Not a lake.";
        assert_eq!((note(text, "*"), note(text, "**"), note(text, "***")), (Some("Not a boat.".into()), Some("Not a lake.".into()), None));
    }

    #[test]
    fn a_long_note_ends_with_dots() {
        let long = format!("1. {}", "word ".repeat(400));
        let found = find(&book(&[("One", "Ship[1]."), ("Notes", &long)]), (0, 5).into(), "1").unwrap();
        assert!(found.words.ends_with('\u{2026}') && found.words.chars().count() <= LONGEST + 1);
    }
}
