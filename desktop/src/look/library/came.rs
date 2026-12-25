//! Files that somebody has added. One book rises from the shelf and becomes the light. Of many the first one does, the others only take their
//! places, and one sentence tells of all of them when the last one is here.
use super::*;

/// What became of the files that came together.
#[derive(Default)]
pub struct Came {
    new: Vec<usize>,
    /// Those that stood on the shelf already.
    known: Vec<usize>,
    /// Sentences about files that are no books.
    refused: Vec<SharedString>,
}

/// What is said about a book that has come: also that it has not come whole.
pub fn added(book: &Book) -> SharedString {
    let title = ("title", book.short.as_ref());
    match book.missing {
        0 => fill("ui.added", &[title]),
        lost => plural_with("ui.added.missing", lost as u64, &[title, ("all", &(book.sections.len() + lost).to_string())]),
    }
}

impl Came {
    fn is_empty(&self) -> bool {
        self.new.is_empty() && self.known.is_empty() && self.refused.is_empty()
    }

    /// The sentence about them. When there is only one, `added` tells of a new book and `title` names a known one.
    fn told(&self, added: impl Fn(usize) -> SharedString, title: impl Fn(usize) -> SharedString) -> SharedString {
        let many = |key: &'static str, count: usize| (count > 0).then(|| plural(key, count as u64));
        match (&self.new[..], &self.known[..], &self.refused[..]) {
            ([book], [], []) => added(*book),
            ([], [book], []) => fill("library.known", &[("title", &title(*book))]),
            ([], [], [why]) => why.clone(),
            (new, known, refused) => {
                let known = many(if new.is_empty() { "library.known.many" } else { "library.known.besides" }, known.len());
                // A single one that is no book among others is named, so that somebody can look at it.
                let (one, more) = if let [why] = refused { (Some(why), 0) } else { (None, refused.len()) };
                let parts = [many("library.added.many", new.len()), known, many("library.refused.many", more)];
                let told = parts.into_iter().flatten().reduce(|told, part| listed(&told, &part)).unwrap_or_default();
                match one {
                    Some(why) => fill("library.refused.besides", &[("told", &told), ("why", why)]),
                    None => told,
                }
            }
        }
    }
}

impl Library {
    pub(super) fn on_model(&mut self, _: Entity<Model>, event: &Event, cx: &mut Context<Self>) {
        match event {
            Event::Added(book) | Event::Known(book) => {
                let first = self.came.new.is_empty() && self.came.known.is_empty();
                let list = if matches!(event, Event::Added(_)) { &mut self.came.new } else { &mut self.came.known };
                list.push(*book);
                if first {
                    self.rises(*book, cx);
                }
                self.tell_of_files(cx);
            }
            Event::Refused(why) => {
                self.came.refused.push(why.clone());
                self.tell_of_files(cx);
            }
            Event::Swapped => {
                self.coming.clear();
                self.came = Came::default();
            }
        }
    }

    /// A book that was added has to be seen: whatever hides it goes.
    fn rises(&mut self, book: usize, cx: &mut Context<Self>) {
        self.search.update(cx, |field, cx| field.clear(cx));
        self.shelf.search("", cx);
        if !self.shelf.row.contains(&book) {
            self.show_all(cx);
        }
        // The others make room for it in the movement in which it rises: a small shelf closes its covers then.
        self.arrange(Some(PULL), cx);
        // Files that came while somebody reads do not take his book out of the sky.
        if self.kit.is_shown(cx) {
            self.light_up(book, true, cx);
        }
    }

    /// Says what became of the files, when all of them are here.
    fn tell_of_files(&mut self, cx: &mut Context<Self>) {
        let model = self.kit.model.read(cx);
        if model.adding() > 0 || self.came.is_empty() {
            return;
        }
        let shelf = model.shelf();
        let of = |book: usize, say: fn(&Book) -> SharedString| shelf.books.get(book).map(say).unwrap_or_default();
        // Others have come before it since the first one rose: the place it left comes into view again.
        if self.came.new.len() > 1 {
            self.reveal_open();
        }
        let words = std::mem::take(&mut self.came).told(|book| of(book, added), |book| of(book, |book| book.short.clone()));
        self.say(words, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sentence_tells_of_all_files() {
        let told = |new: usize, known: usize, refused: usize| {
            let came = Came { new: (0..new).collect(), known: (0..known).collect(), refused: vec!["why".into(); refused] };
            came.told(|_| fill("ui.added", &[("title", "title")]), |_| "title".into()).to_string()
        };
        assert!(told(1, 0, 0).contains("title") && told(0, 1, 0).contains("title") && told(1, 0, 0) != told(0, 1, 0));
        assert_eq!(told(0, 0, 1), "why");
        let parts = |words: String| words.split(", ").map(|part| part.split(' ').next().unwrap_or_default().to_owned()).collect::<Vec<_>>();
        assert_eq!(parts(told(58, 2, 3)), ["58", "2", "3"]);
        assert_eq!(
            (parts(told(0, 4, 0)), parts(told(1, 1, 0)), parts(told(0, 0, 2))),
            (vec!["4".into()], vec!["1".into(); 2], vec!["2".into()])
        );
        assert!(told(5, 0, 1).starts_with('5') && told(5, 0, 1).ends_with(". why"));
        assert!(told(0, 4, 0) != told(1, 4, 0) && Came::default().is_empty());
    }
}
