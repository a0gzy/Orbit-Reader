//! Books on their way here, from Dropbox or from the books folder. The cloud tells how much of them has come; what is seen of it goes
//! softly: the lit arc grows around the orbit of the open book, a spine takes its colour from the ground upwards. When a book is here its
//! light swells for a moment; when it does not come after all, the colour sinks back.
use super::*;

struct Way {
    /// 0 to 1.
    share: Glide,
    /// It is here: what is left of the light of that moment, 1 to 0.
    glow: Option<Ease>,
}

#[derive(Default)]
pub struct Coming(HashMap<usize, Way>);

impl Coming {
    /// Asks the cloud again, after it or the shelf told of a change. Gives the books that have come since the last time.
    pub fn follow(&mut self, shelf: &Shelf, fetching: impl Fn(usize) -> Option<f32>) -> Vec<usize> {
        let mut came = Vec::new();
        for (index, book) in shelf.books.iter().enumerate() {
            match fetching(index) {
                Some(share) => {
                    let way = self.0.entry(index).or_insert_with(|| Way { share: Glide::new(0., 9.).grain(0.002), glow: None });
                    // It never goes back while it comes, and a little is seen of it at once.
                    way.share.to(share.clamp(0.015, 1.).max(way.share.target));
                }
                None => {
                    let Some(way) = self.0.get_mut(&index).filter(|way| way.glow.is_none()) else { continue };
                    if book.here() {
                        let mut glow = Ease::new(1.).time(Duration::from_millis(900)).curve(curve::both);
                        glow.to(0.);
                        way.glow = Some(glow);
                        came.push(index);
                    } else {
                        way.share.to(0.);
                    }
                }
            }
        }
        came
    }

    /// How much of a book has come, 0 to 1; None for one that nobody fetches.
    pub fn share(&self, book: usize) -> Option<f32> {
        self.0.get(&book).filter(|way| way.glow.is_none()).map(|way| way.share.at)
    }

    /// Whether a book is on its way here now.
    pub fn comes(&self, book: usize) -> bool {
        self.0.get(&book).is_some_and(|way| way.glow.is_none() && way.share.target > 0.)
    }

    /// The light of a book that has just come, 1 to 0.
    pub fn glow(&self, book: usize) -> f32 {
        self.0.get(&book).and_then(|way| way.glow.as_ref()).map_or(0., |glow| glow.at)
    }

    /// Another shelf: every index means another book.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

impl Moves for Coming {
    fn step(&mut self) -> bool {
        let moved = self.0.values_mut().fold(false, |moved, way| match &mut way.glow {
            Some(glow) => glow.step() | moved,
            None => way.share.step() | moved,
        });
        self.0.retain(|_, way| way.glow.as_ref().map_or(way.share.at > 0. || way.share.target > 0., Ease::moving));
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_comes_or_sinks_back() {
        let shelf = |state| Shelf { books: vec![Book { state, ..Book::default() }], ..Shelf::default() };
        let (away, here) = (shelf(State::Cloud), shelf(State::Unread));
        let mut coming = Coming::default();
        assert!(coming.follow(&away, |_| None).is_empty() && coming.share(0).is_none());
        coming.follow(&away, |_| Some(0.4));
        assert!(coming.step() && coming.comes(0) && coming.share(0).is_some_and(|share| share > 0. && share < 0.4));
        // The cloud begins anew after a break: what was seen stays.
        coming.follow(&away, |_| Some(0.1));
        assert!(coming.0[&0].share.target == 0.4);
        // Somebody stopped it.
        coming.follow(&away, |_| None);
        assert!(!coming.comes(0) && coming.share(0).is_some());
        coming.0.get_mut(&0).unwrap().share.set(0.);
        coming.step();
        assert!(coming.share(0).is_none() && coming.0.is_empty());
        // And now it comes.
        coming.follow(&away, |_| Some(0.9));
        assert_eq!((coming.follow(&here, |_| None), coming.follow(&here, |_| None)), (vec![0], vec![]));
        assert!(coming.share(0).is_none() && coming.glow(0) == 1. && coming.step() && coming.glow(0) < 1.);
        coming.0.get_mut(&0).unwrap().glow.as_mut().unwrap().set(0.);
        coming.step();
        assert!(coming.0.is_empty() && coming.glow(0) == 0.);
    }
}
