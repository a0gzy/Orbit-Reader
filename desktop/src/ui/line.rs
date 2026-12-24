//! One line of text while it is edited: letters, selection, undo. Knows nothing of windows, so it can be tested.
use std::{
    ops::Range,
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;

/// Typing without a longer pause is undone in one step.
const PAUSE: Duration = Duration::from_millis(1500);
const STEPS: usize = 200;

#[derive(Clone, Default, PartialEq, Debug)]
struct State {
    text: String,
    anchor: usize,
    caret: usize,
}

#[derive(Default)]
pub struct Line {
    now: State,
    /// Text of an input method that is not finished yet.
    pub marked: Option<Range<usize>>,
    past: Vec<State>,
    future: Vec<State>,
    /// End of the letters typed last, and when: the next one belongs to the same step.
    typed: Option<(usize, Instant)>,
    pub limit: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum To {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
    At(usize),
}

impl Line {
    /// An empty line for so many letters.
    pub fn new(limit: usize) -> Self {
        Self { limit, ..Self::default() }
    }

    pub fn text(&self) -> &str {
        &self.now.text
    }

    pub fn caret(&self) -> usize {
        self.now.caret
    }

    pub fn selection(&self) -> Range<usize> {
        self.now.anchor.min(self.now.caret)..self.now.anchor.max(self.now.caret)
    }

    pub fn reversed(&self) -> bool {
        self.now.caret < self.now.anchor
    }

    pub fn selected(&self) -> &str {
        &self.now.text[self.selection()]
    }

    /// The next place that is not inside of a letter: some letters are two characters, a sign and what stands above it.
    pub fn whole(&self, at: usize) -> usize {
        let text = &self.now.text;
        if at >= text.len() {
            return text.len();
        }
        text.grapheme_indices(true).map(|(i, _)| i).take_while(|&i| i <= at).last().unwrap_or(0)
    }

    fn left(&self, from: usize) -> usize {
        self.now.text[..from].grapheme_indices(true).next_back().map_or(0, |(i, _)| i)
    }

    fn right(&self, from: usize) -> usize {
        self.now.text[from..].graphemes(true).next().map_or(from, |g| from + g.len())
    }

    /// Start of the word before.
    fn word_left(&self, from: usize) -> usize {
        self.now.text[..from].split_word_bound_indices().rev().find(|(_, word)| !word.trim().is_empty()).map_or(0, |(i, _)| i)
    }

    /// Start of the word after, as fields of Windows do it.
    fn word_right(&self, from: usize) -> usize {
        let mut words = self.now.text[from..].split_word_bound_indices();
        words.next();
        words.find(|(_, word)| !word.trim().is_empty()).map_or(self.now.text.len(), |(i, _)| from + i)
    }

    fn place(&self, to: To) -> usize {
        match to {
            To::Left => self.left(self.now.caret),
            To::Right => self.right(self.now.caret),
            To::WordLeft => self.word_left(self.now.caret),
            To::WordRight => self.word_right(self.now.caret),
            To::Start => 0,
            To::End => self.now.text.len(),
            To::At(at) => self.whole(at),
        }
    }

    /// Moves the caret; `select` keeps the other end of the selection where it is.
    pub fn go(&mut self, to: To, select: bool) {
        let selection = self.selection();
        self.now.caret = match to {
            // Without "select" the arrows first leave the selection.
            To::Left if !select && !selection.is_empty() => selection.start,
            To::Right if !select && !selection.is_empty() => selection.end,
            _ => self.place(to),
        };
        if !select {
            self.now.anchor = self.now.caret;
        }
        self.typed = None;
    }

    pub fn select(&mut self, range: Range<usize>) {
        (self.now.anchor, self.now.caret) = (self.whole(range.start), self.whole(range.end));
        self.typed = None;
    }

    pub fn select_all(&mut self) {
        self.select(0..self.now.text.len());
    }

    /// The word or the gap under a place.
    pub fn word_at(&self, at: usize) -> Range<usize> {
        let text = &self.now.text;
        let words = text.split_word_bound_indices().map(|(i, word)| i..i + word.len());
        words.take_while(|word| word.start <= at).last().unwrap_or(0..0)
    }

    fn remember(&mut self) {
        self.past.push(self.now.clone());
        if self.past.len() > STEPS {
            self.past.remove(0);
        }
        self.future.clear();
    }

    /// Puts text in the place of a range or of the selection. True when something changed.
    pub fn insert(&mut self, range: Option<Range<usize>>, new: &str) -> bool {
        let range = range.map_or_else(|| self.selection(), |range| self.whole(range.start)..self.whole(range.end));
        // One line: breaks become spaces, other signs that nobody sees are left out.
        let clean: String = new
            .trim_end_matches(['\r', '\n'])
            .replace("\r\n", " ")
            .chars()
            .map(|c| if matches!(c, '\n' | '\r' | '\t') { ' ' } else { c })
            .filter(|c| !c.is_control())
            .collect();
        let room = self.limit.saturating_sub(self.now.text.chars().count() - self.now.text[range.clone()].chars().count());
        let clean: String = clean.chars().take(room).collect();
        if clean.is_empty() && range.is_empty() {
            return false;
        }
        let one = clean.chars().count() == 1 && range.is_empty();
        let joined = one && self.typed.is_some_and(|(end, when)| end == range.start && when.elapsed() < PAUSE);
        if !joined {
            self.remember();
        }
        self.now.text.replace_range(range.clone(), &clean);
        let end = range.start + clean.len();
        (self.now.anchor, self.now.caret) = (end, end);
        self.typed = one.then(|| (end, Instant::now()));
        self.marked = None;
        true
    }

    /// Text that an input method is still working on; it is not a step of its own.
    pub fn mark(&mut self, range: Range<usize>, new: &str, select: Option<Range<usize>>) {
        if self.marked.is_none() {
            self.remember();
        }
        self.now.text.replace_range(range.clone(), new);
        let end = range.start + new.len();
        self.marked = (!new.is_empty()).then_some(range.start..end);
        let select = select.unwrap_or(end..end);
        (self.now.anchor, self.now.caret) = (select.start, select.end);
        self.typed = None;
    }

    /// Deletes the selection, or from the caret to a place.
    pub fn delete(&mut self, to: To) -> bool {
        let range = if self.selection().is_empty() {
            let place = self.place(to);
            self.now.caret.min(place)..self.now.caret.max(place)
        } else {
            self.selection()
        };
        self.insert(Some(range), "")
    }

    pub fn undo(&mut self) -> bool {
        let Some(before) = self.past.pop() else { return false };
        self.future.push(std::mem::replace(&mut self.now, before));
        (self.typed, self.marked) = (None, None);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(after) = self.future.pop() else { return false };
        self.past.push(std::mem::replace(&mut self.now, after));
        (self.typed, self.marked) = (None, None);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Another text from outside: nothing to undo.
    pub fn set(&mut self, text: &str) {
        *self = Self::new(self.limit);
        self.now.text = text.chars().take(self.limit).collect();
        self.go(To::End, false);
    }

    /// The place that Windows means, which counts in units of UTF-16.
    pub fn at_utf16(&self, at: usize) -> usize {
        let mut units = 0;
        self.now
            .text
            .char_indices()
            .find(|(_, c)| {
                let here = units >= at;
                units += c.len_utf16();
                here
            })
            .map_or(self.now.text.len(), |(i, _)| i)
    }

    pub fn to_utf16(&self, at: usize) -> usize {
        self.now.text[..at.min(self.now.text.len())].encode_utf16().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Northern lighthouse, 12" and others in Cyrillic; written as escapes, because code is English only.
    const NORTH: &str = "\u{421}\u{435}\u{432}\u{435}\u{440}\u{43d}\u{44b}\u{439} \u{43c}\u{430}\u{44f}\u{43a}, 12";

    fn line(text: &str) -> Line {
        let mut line = Line::new(200);
        line.set(text);
        line
    }

    fn part(line: &Line) -> String {
        line.text()[line.caret()..].to_owned()
    }

    #[test]
    fn walks_by_letters_and_words() {
        let mut l = line(NORTH);
        l.go(To::Start, false);
        l.go(To::WordRight, false);
        assert_eq!(part(&l).chars().count(), 8);
        l.go(To::WordRight, false);
        assert_eq!(part(&l), ", 12");
        l.go(To::WordRight, false);
        assert_eq!(part(&l), "12");
        l.go(To::WordLeft, false);
        l.go(To::WordLeft, false);
        assert_eq!(part(&l).chars().count(), 8);
        l.go(To::Left, true);
        l.go(To::Left, true);
        assert_eq!(l.selected().chars().count(), 2);
        assert!(l.reversed());
        l.go(To::Left, false);
        assert!(l.selection().is_empty() && part(&l).chars().count() == 10);
    }

    #[test]
    fn a_letter_of_two_signs_is_one_letter() {
        // The letter "i" of Russian with a breve above it, as macOS and old files write the short one.
        let mut l = line("\u{438}\u{306}a");
        l.go(To::Start, false);
        l.go(To::Right, false);
        assert_eq!(part(&l), "a");
        l.delete(To::Left);
        assert_eq!(l.text(), "a");
        assert_eq!(line("\u{438}\u{306}").whole(2), 0);
    }

    #[test]
    fn typing_is_undone_together() {
        let mut l = line("");
        for c in ["\u{43c}", "\u{430}", "\u{44f}"] {
            assert!(l.insert(None, c));
        }
        l.go(To::Start, false);
        l.insert(None, "x");
        assert_eq!(l.text().chars().count(), 4);
        assert!(l.undo());
        assert_eq!(l.text().chars().count(), 3);
        assert!(l.undo() && l.text().is_empty() && !l.undo());
        assert!(l.redo() && l.redo() && !l.redo());
        assert_eq!(l.text().chars().count(), 4);
    }

    #[test]
    fn deletes_letters_words_and_selections() {
        let mut l = line(NORTH);
        l.delete(To::WordLeft);
        assert!(l.text().ends_with(", "));
        l.select_all();
        assert!(l.delete(To::Left) && l.text().is_empty());
        assert!(!l.delete(To::Left) && !l.delete(To::Right));
        l.undo();
        l.go(To::Start, false);
        l.delete(To::WordRight);
        assert_eq!(l.text().chars().count(), 6);
    }

    #[test]
    fn pasted_text_becomes_one_line_and_keeps_the_limit() {
        let mut l = line("");
        l.insert(None, "one\r\ntwo\tthree\u{7}\n");
        assert_eq!(l.text(), "one two three");
        l.limit = 15;
        l.insert(None, " and more");
        assert_eq!(l.text(), "one two three a");
        l.select(0..3);
        l.insert(None, "1234567");
        assert_eq!(l.text(), "123 two three a");
    }

    #[test]
    fn a_double_click_takes_a_word() {
        let l = line(NORTH);
        assert_eq!(&l.text()[l.word_at(3)].chars().count(), &8);
        assert_eq!(&l.text()[l.word_at(l.text().len())], "12");
        assert_eq!(line("").word_at(0), 0..0);
    }

    #[test]
    fn counts_as_windows_does() {
        let l = line("a\u{1f600}\u{439}b");
        assert_eq!(l.at_utf16(3), 5);
        assert_eq!(l.to_utf16(5), 3);
        assert_eq!(l.at_utf16(99), l.text().len());
        assert_eq!(l.to_utf16(l.text().len()), 5);
    }

    #[test]
    fn an_input_method_replaces_its_own_text() {
        let mut l = line("AZ");
        l.go(To::At(1), false);
        l.mark(1..1, "ka", None);
        l.mark(1..3, "\u{304b}", None);
        assert_eq!((l.text(), l.marked.clone()), ("A\u{304b}Z", Some(1..4)));
        l.insert(l.marked.clone(), "\u{304b}");
        assert_eq!((l.text(), l.marked.clone()), ("A\u{304b}Z", None));
        assert_eq!(l.caret(), 4);
    }
}
