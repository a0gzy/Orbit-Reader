//! Search in the text of a book. Letters are compared as `letters::fold_char` does it, so a word is found whatever the file wrote
//! and wherever a line ends.
use super::text::Source;
use crate::book::{Measure, Place, letters::fold_char};
use gpui::SharedString;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub chapter: usize,
    /// Characters of the chapter.
    pub chars: Range<usize>,
    /// Part of the book before it.
    pub share: f32,
    /// The line around it: what stands before, the words themselves, what follows.
    pub before: SharedString,
    pub found: SharedString,
    pub after: SharedString,
}

impl Hit {
    pub fn place(&self) -> Place {
        Place { chapter: self.chapter, offset: self.chars.start }
    }

    /// The last whole words before it, at most so many letters: in a short line the found words have to be seen.
    pub fn lead(&self, most: usize) -> &str {
        let from = self.before.char_indices().rev().take(most).last().map_or(0, |(at, _)| at);
        let whole = from == 0 || self.before[..from].ends_with(' ');
        let part = &self.before[from..];
        if whole { part } else { part.split_once(' ').map_or("", |(_, rest)| rest) }
    }
}

/// More are of no use to anybody.
pub const MOST: usize = 2000;

/// Text folded for comparing; `at` holds the character of the source for every character of it.
#[derive(Default)]
struct Folded {
    text: Vec<char>,
    at: Vec<u32>,
}

impl Folded {
    fn new(chars: impl Iterator<Item = char>) -> Self {
        let mut out = Self::default();
        for (n, c) in chars.enumerate() {
            match fold_char(c) {
                Some(' ') if out.text.last().is_none_or(|last| *last == ' ') => {}
                Some('\u{2026}') => {
                    for _ in 0..3 {
                        out.push('.', n);
                    }
                }
                Some(c) => out.push(c, n),
                None => {}
            }
        }
        out
    }

    fn push(&mut self, c: char, n: usize) {
        self.text.push(c);
        self.at.push(n as u32);
    }
}

pub struct Query(Vec<char>);

impl Query {
    /// `None` when there is nothing to look for.
    pub fn new(words: &str) -> Option<Self> {
        let mut text = Folded::new(words.trim().chars()).text;
        while text.last() == Some(&' ') {
            text.pop();
        }
        (!text.is_empty()).then_some(Self(text))
    }

    /// Ranges of characters of the text, at most `most`.
    pub fn find(&self, text: &str, most: usize) -> Vec<Range<usize>> {
        let (needle, hay) = (&self.0, Folded::new(text.chars()));
        let (first, rest) = (needle[0], &needle[1..]);
        let mut out = Vec::new();
        let mut n = 0;
        while out.len() < most && n + needle.len() <= hay.text.len() {
            let Some(next) = hay.text[n..=hay.text.len() - needle.len()].iter().position(|c| *c == first) else { break };
            n += next;
            if hay.text[n + 1..n + needle.len()] == *rest {
                out.push(hay.at[n] as usize..hay.at[n + needle.len() - 1] as usize + 1);
                n += needle.len();
            } else {
                n += 1;
            }
        }
        out
    }

    /// Everything in a chapter, with the words around.
    pub fn hits(&self, source: &Source, chapter: usize, measure: &Measure, most: usize) -> Vec<Hit> {
        let found = self.find(&source.text, most);
        if found.is_empty() {
            return Vec::new();
        }
        let chars: Vec<char> = source.text.chars().collect();
        found
            .into_iter()
            .map(|range| Hit {
                chapter,
                share: measure.share(Place { chapter, offset: range.start }),
                before: around(&chars, range.start.saturating_sub(60)..range.start, true),
                found: clean(&chars[range.clone()]).into(),
                after: around(&chars, range.end..(range.end + 90).min(chars.len()), false),
                chars: range,
            })
            .collect()
    }
}

fn clean(chars: &[char]) -> String {
    chars.iter().filter(|c| fold_char(**c).is_some()).map(|c| if c.is_whitespace() { ' ' } else { *c }).collect()
}

/// Whole words before or after the place, only from its own paragraph.
fn around(chars: &[char], range: Range<usize>, before: bool) -> SharedString {
    let part = &chars[range.clone()];
    let part = if before {
        let start = part.iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
        // The first word is cut, unless the text begins there.
        let whole = range.start == 0 || start > 0;
        let skip = if whole { 0 } else { part[start..].iter().position(|c| c.is_whitespace()).map_or(0, |i| i + 1) };
        &part[start + skip..]
    } else {
        let end = part.iter().position(|c| *c == '\n').unwrap_or(part.len());
        let whole = end < part.len() || range.end == chars.len();
        let end = if whole { end } else { part[..end].iter().rposition(|c| c.is_whitespace()).unwrap_or(end) };
        &part[..end]
    };
    clean(part).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{
        book::{Chapter, Heading},
        samples::{rows, text},
    };

    #[test]
    fn what_looks_the_same_is_the_same() {
        for (text, query, ranges) in rows::<(String, String, Vec<(usize, usize)>)>("reader.find") {
            let found = Query::new(&query).map_or(vec![], |query| query.find(&text, 100));
            assert_eq!(found, ranges.into_iter().map(|(from, to)| from..to).collect::<Vec<_>>(), "{query} in {text}");
        }
        assert_eq!(Query::new("a").unwrap().find("aaaaa", 2).len(), 2);
    }

    #[test]
    fn hits_show_the_words_around() {
        let words = rows::<String>("reader.hit_words");
        let source = Source { text: text("reader.hit"), ..Default::default() };
        let measure = Measure::new(&Chapter::list([500, source.text.chars().count()].map(|chars| (Heading::default(), chars, 90))));
        let hits = Query::new(&words[0]).unwrap().hits(&source, 1, &measure, 10);
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!(hit.found.as_ref(), words[1]);
        // Whole words on both sides.
        assert!(hit.before.ends_with(&words[2]) && words[2].starts_with(hit.before.split(' ').next().unwrap()), "{}", hit.before);
        assert!(hit.after.starts_with(&words[3]) && hit.after.ends_with(|c: char| c.is_alphabetic() || c == ','), "{}", hit.after);
        assert!(hit.share > 0.8 && hit.share < 0.9, "{}", hit.share);
        assert!(words[2].ends_with(hit.lead(12)) && hit.lead(12).chars().count() <= 12 && hit.lead(999) == hit.before.as_ref());
        // The title before is another paragraph.
        assert_eq!(Query::new(&words[4]).unwrap().hits(&source, 1, &measure, 1)[0].before.as_ref(), "");
    }
}
