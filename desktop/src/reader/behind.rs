//! What stands in a book behind its story: notes, sources of the pictures, a list of contents. Many files have such chapters at their end, and
//! nobody who has read the last sentence wants to leaf through them to reach the end of the book. The story ends before them, and whoever wants
//! to see them goes on from there.
use super::{words::lists, *};
use crate::book::Heading;

fn is_named(heading: &Heading) -> bool {
    let mut words = heading.name.split(|c: char| !c.is_alphabetic()).filter(|word| !word.is_empty());
    heading.number.is_none() && heading.label.is_empty() && words.any(|word| lists().behind.begin(&word.to_lowercase()))
}

/// The first chapter behind the story, if there is anything to read from there on. A book of nothing else is a story. The notes of many files
/// call themselves "1", "2", and only the line of the contents that all of them belong to says what they are.
pub fn behind(chapters: &[Chapter], lines: &[Entry]) -> Option<usize> {
    let line = |n: usize| contents::line_at(lines, (n, 0).into()).map(|at| &lines[at]).filter(|line| line.place <= (n, 0).into());
    let is_behind = |n: usize| {
        let chapter = &chapters[n];
        chapter.words == 0 || is_named(&chapter.heading) || line(n).is_some_and(|line| is_named(&line.heading))
    };
    let first = (0..chapters.len()).rposition(|n| !is_behind(n))? + 1;
    chapters[first..].iter().any(|chapter| chapter.words > 0).then_some(first)
}

impl Open {
    /// Behind the last character of all that the file has: who is there has read the book.
    pub(super) fn end(&self) -> Place {
        let last = self.chapters.len() - 1;
        Place { chapter: last, offset: self.measure.length(last) }
    }
}

impl Reader {
    /// Where a place is to be seen. Whoever has read the story to its end is at the end of the file, but he has not seen the notes there: he sees
    /// the last page of the story, in other letters too and when he opens the book again. Unless he is among the notes.
    pub(super) fn goal_of(&self, place: Place) -> Goal {
        let last = self.book.as_ref().filter(|book| place == book.end()).and_then(|book| book.behind);
        let there = |first: usize| self.seen.as_ref().is_some_and(|seen| seen.set.chapter >= first);
        last.filter(|&first| !there(first)).map_or(Goal::At(place), |first| Goal::EndOf(first - 1))
    }

    /// What stands behind the story of the open book: the name of the first chapter there, as the contents have it. None for somebody who is
    /// there already.
    pub fn behind(&self) -> Option<SharedString> {
        let (book, seen) = (self.book.as_ref()?, self.seen.as_ref()?);
        let first = book.behind.filter(|first| seen.set.chapter < *first)?;
        Some(self.heading_at((first, 0).into()).title())
    }

    /// From the end of the story on to what stands behind it.
    pub fn go_behind(&mut self, cx: &mut Context<Self>) {
        if let Some(chapter) = self.book.as_ref().and_then(|book| book.behind) {
            self.want(Goal::At((chapter, 0).into()), How::Turn { forward: true, from: 0. }, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::rows;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn a_story_ends_before_its_sources() {
        let numbered = |n: u32| Chapter { heading: Heading { number: Some(n), ..Heading::default() }, words: 900, ..Chapter::default() };
        let named = |name: &str| Chapter {
            heading: Heading { name: name.to_owned().into(), ..Heading::default() },
            words: 300,
            ..Chapter::default()
        };
        let picture = Chapter::default();
        let behind = |chapters: &[Chapter]| behind(chapters, &[]);
        for name in rows::<String>("reader.behind") {
            assert_eq!(behind(&[numbered(1), numbered(2), named(&name)]), Some(2), "{name}");
            // Several of them, and a picture between them; one in the middle of the book belongs to the story.
            assert_eq!(behind(&[numbered(1), named(&name), picture.clone(), named(&name)]), Some(1), "{name}");
            assert_eq!(behind(&[numbered(1), named(&name), numbered(2)]), None, "{name}");
            // It may be a chapter of a story after all: then it has a number.
            assert_eq!(
                behind(&[numbered(1), Chapter { heading: Heading { number: Some(2), ..named(&name).heading }, ..named(&name) }]),
                None
            );
        }
        for name in rows::<String>("reader.story") {
            assert_eq!(behind(&[numbered(1), named(&name)]), None, "{name}");
        }
        // Only a picture stands behind it, or there is nothing else than notes.
        let notes = rows::<String>("reader.behind");
        assert_eq!((behind(&[numbered(1), picture]), behind(&[named(&notes[0])]), behind(&[])), (None, None, None));
    }

    #[test]
    fn notes_that_are_only_numbers_are_known_by_their_line() {
        let numbered = |n: u32| Chapter { heading: Heading { number: Some(n), ..Heading::default() }, words: 900, ..Chapter::default() };
        let line = |name: &str, chapter: usize| Entry {
            heading: Heading { name: name.to_owned().into(), ..Heading::default() },
            place: (chapter, 0).into(),
            ..Entry::default()
        };
        let chapters = [numbered(1), numbered(2), numbered(1), numbered(2), numbered(3)];
        let notes = &rows::<String>("reader.behind")[0];
        assert_eq!(behind(&chapters, &[line("Sea", 0), line("Wind", 1), line(notes, 2)]), Some(2));
        // The line of the story, or none at all.
        assert_eq!((behind(&chapters, &[line("Sea", 0), line("Wind", 1), line("Rain", 2)]), behind(&chapters, &[])), (None, None));
        // What stands before the first line belongs to nobody.
        assert_eq!(behind(&chapters[..2], &[line(notes, 1)]), Some(1));
    }
}
