//! Places in the whole book: characters, shares of it, what is left to read.
use super::Heading;
use gpui::SharedString;
use std::rc::Rc;

/// A character of a chapter, as every device and the file of positions name it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub chapter: usize,
    pub offset: usize,
}

impl From<(usize, usize)> for Place {
    fn from((chapter, offset): (usize, usize)) -> Self {
        Self { chapter, offset }
    }
}

/// A bookmark.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub place: Place,
    /// Part of the book before it, 0 to 1.
    pub share: f32,
    /// First words of the text there.
    pub words: SharedString,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chapter {
    pub heading: Heading,
    /// Characters of its text.
    pub chars: usize,
    pub words: usize,
    /// Part of the book before it, 0 to 1.
    pub at: f32,
    /// Where it begins.
    pub place: Place,
}

impl Chapter {
    /// The chapters of a book: titles, characters, words.
    pub fn list(chapters: impl IntoIterator<Item = (Heading, usize, usize)>) -> Rc<[Self]> {
        let chapter = |(heading, chars, words): (Heading, usize, usize)| {
            let heading = if words == 0 { heading.of_a_picture() } else { heading };
            Self { heading, chars, words, ..Self::default() }
        };
        let mut list: Vec<Self> = chapters.into_iter().map(chapter).collect();
        let measure = Measure::new(&list);
        for (i, chapter) in list.iter_mut().enumerate() {
            chapter.place = Place { chapter: i, offset: 0 };
            chapter.at = measure.share(chapter.place);
        }
        list.into()
    }
}

/// Minutes for these words, as people round them: a page that is left is one minute, not none.
pub fn minutes(words: f32, words_per_minute: u32) -> u32 {
    if words < 1. { 0 } else { (words / words_per_minute.max(1) as f32).round().max(1.) as u32 }
}

/// Lengths of the chapters, added up. Shares count characters, like everywhere in the program and on the other devices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measure {
    /// Characters before every chapter, and all of them; the same for words.
    chars: Vec<usize>,
    words: Vec<usize>,
}

/// Running sums, from 0 to the sum of all.
pub fn sums(lengths: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut sum = 0;
    let mut out = vec![0];
    out.extend(lengths.map(|n| {
        sum += n;
        sum
    }));
    out
}

impl Measure {
    pub fn new(chapters: &[Chapter]) -> Self {
        Self { chars: sums(chapters.iter().map(|c| c.chars)), words: sums(chapters.iter().map(|c| c.words)) }
    }

    pub fn chapters(&self) -> usize {
        self.chars.len().saturating_sub(1)
    }

    /// Characters of a chapter.
    pub fn length(&self, chapter: usize) -> usize {
        self.chars.get(chapter + 1).map_or(0, |end| end - self.chars[chapter])
    }

    /// Words of the whole book.
    pub fn words(&self) -> usize {
        self.words.last().copied().unwrap_or(0)
    }

    /// Words before a place. Within a chapter they are guessed by the share of the characters.
    pub fn words_before(&self, place: Place) -> f32 {
        let before = self.words.get(place.chapter).copied().unwrap_or_else(|| self.words());
        let own = self.words.get(place.chapter + 1).map_or(0, |end| end - before);
        before as f32 + own as f32 * self.within(place)
    }

    /// Behind the last character.
    pub fn end(&self) -> Place {
        let last = self.chapters().saturating_sub(1);
        Place { chapter: last, offset: self.length(last) }
    }

    /// Part of the book before a place, 0 to 1.
    pub fn share(&self, place: Place) -> f32 {
        let all = self.chars.last().copied().unwrap_or(0);
        let before = self.chars.get(place.chapter).copied().unwrap_or(all) + place.offset.min(self.length(place.chapter));
        (before as f64 / all.max(1) as f64) as f32
    }

    /// Part of its chapter before a place, 0 to 1.
    pub fn within(&self, place: Place) -> f32 {
        let length = self.length(place.chapter).max(1);
        place.offset.min(length) as f32 / length as f32
    }

    /// The place at a part of the book. The end is the last character, not a chapter that does not exist.
    pub fn place(&self, share: f32) -> Place {
        let all = self.chars.last().copied().unwrap_or(0);
        if self.chapters() == 0 {
            return Place::default();
        }
        let at = ((share.clamp(0., 1.) as f64 * all as f64) as usize).min(all.saturating_sub(1));
        let chapter = (self.chars.partition_point(|&start| start <= at) - 1).min(self.chapters() - 1);
        Place { chapter, offset: at - self.chars[chapter] }
    }

    /// The same place, moved into the book if it lies outside.
    pub fn clamp(&self, place: Place) -> Place {
        let chapter = place.chapter.min(self.chapters().saturating_sub(1));
        let offset = if chapter == place.chapter { place.offset.min(self.length(chapter)) } else { 0 };
        Place { chapter, offset }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::t;

    fn measure(chapters: &[(usize, usize)]) -> Measure {
        Measure::new(&Chapter::list(chapters.iter().map(|&(chars, words)| (Heading::default(), chars, words))))
    }

    #[test]
    fn shares_and_places_go_there_and_back() {
        // A cover without words stands between: many files begin with one.
        let measure = measure(&[(1000, 200), (1, 0), (3000, 500), (6000, 1100)]);
        assert_eq!((measure.chapters(), measure.words()), (4, 1800));
        for share in [0., 0.05, 0.1, 0.10005, 0.25, 0.5, 0.99, 1.] {
            let place = measure.place(share);
            assert!(place.offset < measure.length(place.chapter));
            assert!((measure.share(place) - share).abs() < 0.0002, "{share}: {place:?}");
        }
        assert_eq!(measure.place(1.), Place { chapter: 3, offset: 5999 });
        assert_eq!((measure.share((3, 6000).into()), measure.share((9, 0).into())), (1., 1.));
        assert_eq!((measure.within((3, 1500).into()), measure.within((3, 9000).into())), (0.25, 1.));
        let before = [(0, 500), (1, 0), (2, 3000), (3, 3000), (9, 0)].map(|place| measure.words_before(place.into()));
        assert_eq!((before, measure.end()), ([100., 200., 700., 1250., 1800.], (3, 6000).into()));
        assert_eq!(measure.clamp((9, 5).into()), Place { chapter: 3, offset: 0 });
        assert_eq!(measure.clamp((0, 5000).into()), Place { chapter: 0, offset: 1000 });
    }

    #[test]
    fn a_book_without_chapters_has_only_a_beginning() {
        let empty = measure(&[]);
        assert_eq!((empty.place(0.5), empty.share(Place::default()), empty.chapters()), (Place::default(), 0., 0));
        assert_eq!((empty.clamp((3, 3).into()), empty.words_before((3, 3).into()), empty.end()), (Place::default(), 0., Place::default()));
        assert_eq!(Measure::default().place(0.5), Place::default());
    }

    #[test]
    fn chapters_know_where_they_begin() {
        let list = Chapter::list([(1000, 200), (3000, 500), (6000, 1100)].map(|(chars, words)| (Heading::default(), chars, words)));
        assert_eq!(list.iter().map(|chapter| chapter.at).collect::<Vec<_>>(), [0., 0.1, 0.4]);
    }

    #[test]
    fn a_cover_gets_a_name() {
        let named = |name: &'static str, words| {
            let heading = Heading { name: name.into(), ..Heading::default() };
            Chapter::list([(heading, 10, words)])[0].heading.name.clone()
        };
        assert_eq!(named("Cover", 0), t("titles.cover"));
        assert_eq!((named("Cover", 900).as_ref(), named("Notes", 0).as_ref()), ("Cover", "Notes"));
    }

    #[test]
    fn minutes_are_rounded_as_people_do_it() {
        assert_eq!((minutes(0., 200), minutes(3., 200), minutes(299., 200), minutes(10., 0)), (0, 1, 1, 10));
    }
}
