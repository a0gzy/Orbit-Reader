//! Numbers of the pages in the whole book.
use crate::book::{Measure, sums};
use std::ops::Range;

/// Pages of every chapter for one style. Guessed from the lengths until the whole book was set once, a second later.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Numbers {
    /// Pages before every chapter, and all of them.
    before: Vec<usize>,
    pub exact: bool,
}

impl Numbers {
    pub fn exact(pages: &[u32]) -> Self {
        Self { before: sums(pages.iter().map(|&n| n.max(1) as usize)), exact: true }
    }

    /// `known`: chapters that are set already and their pages; `fits`: characters that a page holds about, `lost`: part of a
    /// page that the opening of a chapter takes.
    pub fn guess(measure: &Measure, known: &[(usize, usize)], fits: f32, lost: f32) -> Self {
        let pages = (0..measure.chapters()).map(|chapter| {
            let own = known.iter().find(|k| k.0 == chapter).map(|k| k.1);
            own.unwrap_or_else(|| (measure.length(chapter) as f32 / fits.max(1.) + lost).ceil().max(1.) as usize)
        });
        Self { before: sums(pages), exact: false }
    }

    pub fn all(&self) -> usize {
        self.before.last().copied().unwrap_or(0)
    }

    pub fn of(&self, chapter: usize) -> Range<usize> {
        match (self.before.get(chapter), self.before.get(chapter + 1)) {
            (Some(&from), Some(&to)) => from..to,
            _ => 0..0,
        }
    }

    /// Number of a page of a chapter, from 1.
    pub fn number(&self, chapter: usize, page: usize) -> usize {
        self.of(chapter).start + page + 1
    }

    /// About the page of a place in a chapter that is not set.
    pub fn about(&self, chapter: usize, share: f32) -> usize {
        let pages = self.of(chapter);
        let page = (share.clamp(0., 1.) * pages.len() as f32) as usize;
        pages.start + page.min(pages.len().saturating_sub(1)) + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Chapter, Heading};

    #[test]
    fn pages_are_numbered_through_the_book() {
        let numbers = Numbers::exact(&[4, 1, 7]);
        assert_eq!((numbers.all(), numbers.number(0, 0), numbers.number(1, 0), numbers.number(2, 6)), (12, 1, 5, 12));
        assert_eq!([numbers.about(2, 0.), numbers.about(2, 0.5), numbers.about(2, 1.)], [6, 9, 12]);
        let measure = Measure::new(&Chapter::list([3000, 100, 2600].map(|chars| (Heading::default(), chars, 0))));
        let guess = Numbers::guess(&measure, &[(2, 5)], 800., 0.3);
        assert_eq!((guess.of(0), guess.of(1), guess.of(2), guess.exact), (0..5, 5..6, 6..11, false));
        assert_eq!(Numbers::default().about(3, 0.5), 1);
    }
}
