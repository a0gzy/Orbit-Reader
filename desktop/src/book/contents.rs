//! The contents of a book as its maker wrote them: which places have a name, and which of them lie in others. In most books every chapter is a
//! file of its own, and these lines are the chapters, with the names of the parts between them. In others one file holds many chapters, or
//! all of them; there the lines know where each begins. Places, shares and pages go on counting in files.
use super::{Chapter, Heading, Measure, Place, heading, letters::fold};
use crate::ui::t;
use orbit_core::books::TocEntry;
use std::rc::Rc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub heading: Heading,
    pub place: Place,
    /// How deep it lies, 0 for the outermost.
    pub level: u8,
    /// It only stands over the next lines, "Part one": nothing but its own name is to be read there.
    pub over: bool,
    /// Words from here to the next line.
    pub words: usize,
}

/// More words than this before the first heading are worth a line of their own.
const UNNAMED: f32 = 250.;

/// Whether two titles are the same, or one tells more than the other: "Chapter 1" and "Chapter 1. The sea".
fn alike(a: &str, b: &str) -> bool {
    let core = |text: &str| fold(text).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (a, b) = (core(a), core(b));
    !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a))
}

/// Only a number, or "Chapter 5" and "Part 6" without a name.
fn is_bare(heading: &Heading) -> bool {
    let words: Vec<&str> = heading.name.split_whitespace().collect();
    let number = |word: &&str| word.trim_end_matches('.').chars().all(|c| c.is_ascii_digit());
    heading.label.is_empty() && (1..=2).contains(&words.len()) && words.last().is_some_and(number)
}

/// The lines of a book, in the order of its text. A book without contents of its own has its chapters.
pub fn lines(chapters: &[Chapter], toc: &[TocEntry], measure: &Measure) -> Rc<[Line]> {
    let mut entries: Vec<&TocEntry> =
        toc.iter().filter(|entry| !entry.made && entry.chapter < chapters.len() && !entry.title.trim().is_empty()).collect();
    entries.sort_by_key(|entry| (entry.chapter, entry.offset));
    let line = |heading: Heading, place: Place, level: u8| Line { heading, place, level, ..Line::default() };
    let mut found: Vec<Line> = Vec::with_capacity(chapters.len() + entries.len());
    let mut silent = Vec::new();
    let mut at = 0;
    for (n, chapter) in chapters.iter().enumerate() {
        let own = at..at + entries[at..].iter().take_while(|entry| entry.chapter == n).count();
        at = own.end;
        let own = &entries[own];
        if own.is_empty() {
            silent.push(found.len());
            found.push(line(chapter.heading.clone(), (n, 0).into(), 0));
        }
        // The last of those at its beginning is the chapter itself, whose title may be printed there in more words.
        let first = own.iter().take_while(|entry| entry.offset == 0).count();
        for (k, entry) in own.iter().enumerate() {
            let place = Place { chapter: n, offset: entry.offset };
            let named = heading(&entry.title);
            let itself = k + 1 == first && (own.len() == 1 || alike(&chapter.heading.title(), &entry.title));
            // Unless only the contents have a name for it: "Notes" for the first one of them, which calls itself "1".
            let heading = if itself && (is_bare(&named) || !is_bare(&chapter.heading)) { chapter.heading.clone() } else { named };
            // Books that were added long ago may have everything twice.
            if !found.iter().rev().take_while(|line| line.place == place).any(|line| line.heading == heading) {
                found.push(line(heading, place, entry.level));
            }
        }
    }
    // Chapters that nobody has named are passed over: they belong to what stands before them, as the notes at the end of a book belong to
    // "Notes". A row of them that holds more than half of the book stays: that would be a book without a way through it.
    let mut away = vec![false; found.len()];
    for row in silent.chunk_by(|a, b| a + 1 == *b).filter(|_| !entries.is_empty()) {
        let words: usize = row.iter().map(|&n| chapters[found[n].place.chapter].words).sum();
        row.iter().for_each(|&n| away[n] = words * 2 <= measure.words());
    }
    let mut away = away.into_iter();
    found.retain(|_| away.next() != Some(true));
    if let Some(first) = found.first().filter(|first| measure.words_before(first.place) > UNNAMED) {
        let name = Heading { name: t("reader.beginning"), ..Heading::default() };
        found.insert(0, line(name, Place::default(), first.level));
    }
    let ends: Vec<Option<(Place, u8)>> = (1..=found.len()).map(|n| found.get(n).map(|next| (next.place, next.level))).collect();
    for (line, end) in found.iter_mut().zip(ends) {
        line.over = end.is_some_and(|(next, level)| {
            // Between "Part one" and "Chapter 1" stands nothing but these words.
            let room = line.heading.title().chars().count() + 12;
            let near = next.chapter == line.place.chapter && next.offset - line.place.offset <= room;
            next == line.place || near && level > line.level
        });
        // Each sum rounded for itself: all lines together have the words of the book.
        let before = |place: Place| measure.words_before(place).round() as usize;
        let words = before(end.map_or_else(|| measure.end(), |(next, _)| next)).saturating_sub(before(line.place));
        line.words = if line.over { 0 } else { words };
    }
    found.into()
}

/// The line that a place belongs to: the last one that begins before it. Names over others have no places of their own: there it is the
/// first of those under them.
pub fn line_at(lines: &[Line], place: Place) -> Option<usize> {
    let before = lines.partition_point(|line| line.place <= place).saturating_sub(1);
    (before..lines.len()).find(|&n| !lines[n].over)
}

/// Where a line ends, for one that is not the last.
pub fn end_of(lines: &[Line], line: usize) -> Option<Place> {
    lines.get(line + 1).map(|next| next.place)
}

/// Words from a place to the end of its line, and to the end of the book: by the share of the letters. Library and page ask here, so both say
/// the same time.
pub fn words_left(lines: &[Line], measure: &Measure, place: Place) -> (f32, f32) {
    let end = line_at(lines, place).and_then(|n| end_of(lines, n)).unwrap_or(measure.end());
    let before = measure.words_before(place);
    ((measure.words_before(end) - before).max(0.), (measure.words() as f32 - before).max(0.))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Title, place, depth, whether it stands over others, words.
    type Told<T> = (T, (usize, usize), u8, bool, usize);

    fn book(chapters: &[(&str, usize)], toc: &[(&str, usize, usize, u8)]) -> Vec<Told<String>> {
        let chapters = Chapter::list(chapters.iter().map(|&(title, chars)| (heading(title), chars, chars / 5)));
        let entry = |&(title, chapter, offset, level): &(&str, usize, usize, u8)| TocEntry {
            title: title.into(),
            chapter,
            offset,
            level,
            ..TocEntry::default()
        };
        let toc: Vec<TocEntry> = toc.iter().map(entry).collect();
        let lines = lines(&chapters, &toc, &Measure::new(&chapters));
        let place = |line: &Line| (line.place.chapter, line.place.offset);
        lines.iter().map(|line| (line.heading.title().to_string(), place(line), line.level, line.over, line.words)).collect()
    }

    fn told(list: &[Told<&str>]) -> Vec<Told<String>> {
        list.iter().map(|&(title, place, level, over, words)| (title.to_owned(), place, level, over, words)).collect()
    }

    #[test]
    fn an_ordinary_book_has_its_chapters_and_the_parts_over_them() {
        let chapters = [("Map", 1), ("1", 1000), ("Chapter 2. The stairs", 2000), ("3", 500)];
        let plain = [
            ("Map", (0, 0), 0, false, 0),
            ("1", (1, 0), 0, false, 200),
            ("Chapter 2. The stairs", (2, 0), 0, false, 400),
            ("3", (3, 0), 0, false, 100),
        ];
        assert_eq!(book(&chapters, &[]), told(&plain));
        // What the chapter prints over itself is the better title.
        let own = [("Map", 0, 0, 0), ("Autumn", 1, 0, 0), ("1", 1, 0, 1), ("Chapter 2", 2, 0, 1), ("Winter", 3, 0, 0), ("3", 3, 0, 1)];
        assert_eq!(
            book(&chapters, &own),
            told(&[
                ("Map", (0, 0), 0, false, 0),
                ("Autumn", (1, 0), 0, true, 0),
                ("1", (1, 0), 1, false, 200),
                ("Chapter 2. The stairs", (2, 0), 1, false, 400),
                ("Winter", (3, 0), 0, true, 0),
                ("3", (3, 0), 1, false, 100),
            ])
        );
        // Only the contents know the name of a chapter.
        let more = [("Chapter 1. The sea", 0, 0, 0), ("2", 1, 0, 0), ("The end", 2, 0, 0), ("3", 3, 0, 0)];
        let more = book(&[("Chapter 1", 500), ("2", 500), ("Part 3", 500), ("Sunday", 500)], &more);
        assert_eq!(more.iter().map(|line| line.0.as_str()).collect::<Vec<_>>(), ["Chapter 1. The sea", "2", "The end", "Sunday"]);
        // Added by an older version: nobody knows how deep they lie, and some stand there twice.
        let old = [("Autumn", 1, 0, 0), ("1", 1, 0, 0), ("1", 1, 0, 0), ("Chapter 2", 2, 0, 0), ("3", 3, 0, 0), ("Map", 0, 0, 0)];
        let found: Vec<_> = book(&chapters, &old).into_iter().map(|line| (line.0, line.3)).collect();
        let wanted = [("Map", false), ("Autumn", true), ("1", false), ("Chapter 2. The stairs", false), ("3", false)];
        assert_eq!(found, wanted.map(|(title, over)| (title.to_owned(), over)));
    }

    #[test]
    fn one_file_may_hold_many_chapters() {
        let toc = [
            ("Part 1", 0, 0, 0),
            ("Section 1.1", 0, 8, 1),
            ("Chapter 1. The sea", 0, 21, 2),
            ("Chapter 2", 0, 5000, 2),
            ("Section 1.2", 0, 7000, 1),
            ("Chapter 3", 0, 7013, 2),
        ];
        assert_eq!(
            book(&[("Part 1", 10_000)], &toc),
            told(&[
                ("Part 1", (0, 0), 0, true, 0),
                ("Section 1.1", (0, 8), 1, true, 0),
                ("Chapter 1. The sea", (0, 21), 2, false, 996),
                ("Chapter 2", (0, 5000), 2, false, 400),
                ("Section 1.2", (0, 7000), 1, true, 0),
                ("Chapter 3", (0, 7013), 2, false, 597),
            ])
        );
        // A chapter with words of its own before its first section, and two short ones that follow each other.
        let toc = [("Chapter 1", 0, 0, 0), ("Section 1", 0, 900, 1), ("Section 2", 0, 920, 1)];
        assert_eq!(book(&[("Chapter 1", 1000)], &toc).iter().map(|line| line.3).collect::<Vec<_>>(), [false, false, false]);
    }

    #[test]
    fn what_has_no_name_belongs_to_what_stands_before_it() {
        let chapters = [("1", 1000), ("Part 2", 500), ("2", 1000)];
        let toc = [("1", 0, 0, 0), ("2", 2, 0, 0)];
        assert_eq!(book(&chapters, &toc), told(&[("1", (0, 0), 0, false, 300), ("2", (2, 0), 0, false, 200)]));
        // Most of the book has no name.
        assert_eq!(book(&chapters, &toc[..1]).len(), 3);
        // Notes: many short chapters under one line, and that is no chapter over others.
        let notes = [("1", 9000), ("2", 9000), ("1", 60), ("2", 90), ("3", 50), ("4", 100)];
        let toc = [("1", 0, 0, 0), ("2", 1, 0, 0), ("Notes", 2, 0, 0)];
        let found: Vec<_> = book(&notes, &toc).into_iter().map(|line| (line.0, line.3, line.4)).collect();
        assert_eq!(
            found,
            [("1", false, 1800), ("2", false, 1800), ("Notes", false, 60)].map(|(title, over, words)| (title.to_owned(), over, words))
        );
        // The story itself has no name there: it stays, and the notes are one line all the same.
        assert_eq!(book(&notes, &toc[2..]).into_iter().map(|line| line.0).collect::<Vec<_>>(), ["1", "2", "Notes"]);
        // A plain text with a long foreword.
        let long = book(&[("Text", 50_000)], &[("Chapter 1", 0, 9000, 0)]);
        assert_eq!((long.len(), long[0].1, long[1].1, long[0].4), (2, (0, 0), (0, 9000), 1800));
        assert_eq!(book(&[("Text", 50_000)], &[("Chapter 1", 0, 90, 0)]).len(), 1);
        assert!(book(&[], &toc).is_empty());
    }

    #[test]
    fn every_place_belongs_to_a_line() {
        let line = |chapter, offset, over| Line { place: Place { chapter, offset }, over, ..Line::default() };
        let lines = [line(0, 40, false), line(1, 0, true), line(1, 0, true), line(1, 9, false), line(1, 500, false), line(4, 0, false)];
        let at = |chapter, offset| line_at(&lines, Place { chapter, offset }).unwrap();
        assert_eq!(
            [at(0, 0), at(0, 40), at(0, 99), at(1, 0), at(1, 8), at(1, 499), at(1, 500), at(3, 7), at(9, 9)],
            [0, 0, 0, 3, 3, 3, 4, 4, 5]
        );
        assert_eq!((end_of(&lines, 0), end_of(&lines, 5), line_at(&[], Place::default())), (Some((1, 0).into()), None, None));
    }
}
