//! The shelf as a library shows it: arranged by place, group, order and states, narrowed by a search, with one book chosen.
//! The arrangement is found again at the next start, the chosen book on every screen.
use crate::{
    app::Kit,
    model::{Counts, Model, Section, View},
};
use gpui::{App, Entity};
use std::{cell::Cell, rc::Rc};

pub struct Arranged {
    model: Entity<Model>,
    key: &'static str,
    view: View,
    /// The groups in the order of the shelf. A book with three tags stands in three of them.
    pub sections: Rc<[Section]>,
    /// All their books in one row, as indices of the shelf.
    pub row: Rc<[usize]>,
    /// How many books the filters would show.
    pub counts: Counts,
    chosen: usize,
    /// The same for all screens.
    shared: Rc<Cell<usize>>,
    /// Place of the chosen book in the row.
    at: usize,
}

impl Arranged {
    /// `key` is the name of the arrangement for `Model::remember`.
    pub fn new(key: &'static str, kit: &Kit, cx: &App) -> Self {
        let mut this = Self {
            key,
            view: kit.model.read(cx).recall(key).unwrap_or_default(),
            sections: Rc::new([]),
            row: Rc::new([]),
            counts: Counts::default(),
            chosen: kit.chosen.get(),
            shared: kit.chosen.clone(),
            at: 0,
            model: kit.model.clone(),
        };
        this.refresh(cx);
        this
    }

    /// Asks the model again, after it told of a change.
    pub fn refresh(&mut self, cx: &App) {
        let model = self.model.read(cx);
        (self.sections, self.counts) = (model.arrange(&self.view).into(), model.counts(&self.view));
        self.row = self.sections.iter().flat_map(|section| section.books.iter().copied()).collect();
        // The choice is not told again: another screen may have chosen, and this one has not followed yet.
        self.stand();
    }

    /// Finds the place of the chosen book: of several in the row the one nearest to where the last one was.
    fn stand(&mut self) {
        let places = self.row.iter().enumerate().filter(|(_, book)| **book == self.chosen).map(|(at, _)| at);
        self.at = places.min_by_key(|at| at.abs_diff(self.at)).unwrap_or(self.at.min(self.row.len().saturating_sub(1)));
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    /// Another place, group, order or state.
    pub fn change(&mut self, change: impl FnOnce(&mut View), cx: &mut App) {
        change(&mut self.view);
        let kept = View { query: String::new(), ..self.view.clone() };
        self.model.update(cx, |model, _| model.remember(self.key, &kept));
        self.refresh(cx);
    }

    /// Leaves only the books with these words; nothing shows all.
    pub fn search(&mut self, words: &str, cx: &App) {
        self.view.query = words.to_owned();
        self.refresh(cx);
    }

    /// Index of the chosen book. It stays chosen when the arrangement does not show it.
    pub fn chosen(&self) -> usize {
        self.chosen
    }

    /// Its place in the row, if it is shown.
    pub fn place(&self) -> Option<usize> {
        (self.row.get(self.at) == Some(&self.chosen)).then_some(self.at)
    }

    /// The book that stands where the chosen one would be: the next one when that has left the shelf.
    pub fn nearest(&self) -> Option<usize> {
        self.row.get(self.at).copied()
    }

    /// How many books have the words of the search and are hidden by something else: a place, a state, the favourites.
    pub fn hidden(&self, cx: &App) -> usize {
        if self.view.query.trim().is_empty() || !self.row.is_empty() {
            return 0;
        }
        let view = View { query: self.view.query.clone(), sort: self.view.sort, ..View::default() };
        self.model.read(cx).arrange(&view).iter().map(|section| section.books.len()).sum()
    }

    /// Everything that stands on the shelf without the words of the search, in the same order.
    pub fn whole(&self, cx: &App) -> Vec<usize> {
        if self.view.query.trim().is_empty() {
            return self.row.to_vec();
        }
        let view = View { query: String::new(), ..self.view.clone() };
        self.model.read(cx).arrange(&view).iter().flat_map(|section| section.books.iter().copied()).collect()
    }

    /// Takes over the book that was chosen on another screen or opened in the reader. True when it is another one: ask once per
    /// `render`.
    pub fn follow(&mut self) -> bool {
        let new = self.shared.get() != self.chosen;
        if new {
            self.choose(self.shared.get());
        }
        new
    }

    pub fn choose(&mut self, book: usize) {
        self.chosen = book;
        self.shared.set(book);
        self.stand();
    }
}
