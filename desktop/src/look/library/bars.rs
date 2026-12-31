//! The two lines of tools: the bar of the window with search, new books and the sign of the clouds; and at the foot groups, places,
//! states and the order.
use super::{shelf::hollow, *};

const GROUPS: [(&str, Group); 5] = [
    ("ui.books.all", Group::All),
    ("ui.group.series", Group::Series),
    ("ui.group.authors", Group::Author),
    ("ui.group.tags", Group::Tag),
    ("ui.group.favorites", Group::Favorites),
];

const SORTS: [(&str, Sort); 6] = [
    ("ui.sort.order", Sort::Order),
    ("ui.sort.recent", Sort::Recent),
    ("ui.sort.title", Sort::Title),
    ("ui.sort.author", Sort::Author),
    ("ui.sort.added", Sort::Added),
    ("ui.sort.progress", Sort::Progress),
];

fn states(view: &View) -> [bool; 3] {
    [view.unread, view.reading, view.finished]
}

/// The filters: from all states the first press leaves one; further ones are added and taken away; without any there are all.
fn only(view: &mut View, which: usize) {
    let now = states(view);
    let mut new = if now == [true; 3] { [false; 3] } else { now };
    new[which] ^= true;
    if new == [false; 3] {
        new = [true; 3];
    }
    [view.unread, view.reading, view.finished] = new;
}

impl Library {
    /// Search with the number of books it found, new books, the sign of the clouds.
    pub(super) fn head(&self, c: &Night, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let kit = self.kit.clone();
        let adding = self.kit.model.read(cx).adding() > 0;
        let asked = !self.shelf.view().query.trim().is_empty();
        let found = asked.then(|| {
            let mut found = self.shelf.row.to_vec();
            found.sort_unstable();
            found.dedup();
            let numbers = [("n", &found.len().to_string()), ("all", &self.shelf.counts.everywhere.to_string())];
            let words = fill("library.found", &numbers.map(|(name, n)| (name, n.as_str())));
            let clear = cx.listener(|this, _, _, cx| this.search.update(cx, |field, cx| field.clear(cx)));
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(2.))
                .child(say(600., 14., 18., words).text_color(c.quiet).whitespace_nowrap())
                .child(round_button("clear", CROSS, 24., c).mr(px(-7.)).on_click(clear))
        });
        // The sign of the clouds stands at the same place on every screen.
        let mut tools = vec![
            search_pill(self.search.clone(), 220., c).children(found).into_any_element(),
            pill("add", t(if adding { "ui.adding" } else { "ui.add" }), c)
                .occlude()
                .on_click(move |_, window, cx| kit.add(window, cx))
                .into_any_element(),
        ];
        let count = self.kit.cloud.read(cx).edition_offers().len();
        if count > 0 {
            let about = self.about.clone();
            tools.push(
                pill("book-updates", count.to_string(), c)
                    .child(glyph(FETCH, 17.))
                    .text_color(c.name)
                    .occlude()
                    .tooltip(hint(t("library.editions"), c))
                    .on_click(move |_, window, cx| about.update(cx, |about, cx| about.offer_editions(true, window, cx)))
                    .into_any_element(),
            );
        }
        tools.push(SyncSign::lit(&self.sync, c, cx).into_any_element());
        tools
    }

    /// Groups, books that are only elsewhere, states with their numbers, the order.
    pub(super) fn tools(&self, sort: Option<Frame>, c: &Night, cx: &mut Context<Self>) -> Div {
        let (view, counts) = (self.shelf.view().clone(), self.shelf.counts);
        let groups = GROUPS.map(|(key, group)| {
            let choose = move |view: &mut View| {
                view.group = group;
                // Whoever wants all books means those in both places.
                if group == Group::All {
                    view.place = Where::Everywhere;
                }
            };
            tab(key, t(key), view.group == group, c).on_click(cx.listener(move |this, _, _, cx| this.view_as(choose, cx)))
        });
        let cloud = view.place == Where::Cloud;
        let in_cloud = (counts.cloud > 0 || cloud).then(|| {
            let choose = move |view: &mut View| view.place = if cloud { Where::Everywhere } else { Where::Cloud };
            let sign = self.books.books.iter().find(|book| book.state == State::Cloud).map_or(CLOUD, fetch::place_sign);
            self.chip("cloud", self.away_words(cx), glyph(sign, 19.).into_any_element(), counts.cloud, cloud, c)
                .on_click(cx.listener(move |this, _, _, cx| this.view_as(choose, cx)))
        });
        let state = |key: &'static str, sign: AnyElement, count: usize, which: usize| {
            self.chip(key, t(key), sign, count, states(&view)[which], c)
                .on_click(cx.listener(move |this, _, _, cx| this.view_as(|view| only(view, which), cx)))
        };
        let tick = div().mx(px(-3.)).child(icon_on(24., CHECK, 17., 2.8, c.soft, false));
        let this = cx.entity();
        let sorts = sort.map(|frame| {
            let items = SORTS.map(|(key, sort)| {
                let this = this.clone();
                let item = Item::new(t(key), move |window, cx| {
                    this.update(cx, |this, cx| {
                        this.layer.close(window, cx);
                        this.view_as(|view| view.sort = sort, cx);
                    });
                });
                item.lamp((sort == view.sort).then_some(c.lamp))
            });
            self.popover(frame, cx).edge(Edge::End).gap(4.).child(menu(&menu_look(c), items.into()))
        });
        let name = SORTS.iter().find(|(_, sort)| *sort == view.sort).map_or("", |(key, _)| key);
        let text = c.text;
        let order = div()
            .id("sort")
            .h(px(34.))
            .pl(px(10.))
            .flex()
            .items_center()
            .gap(px(3.))
            .cursor_pointer()
            .text_color(c.quiet)
            .hover(move |s| s.text_color(text))
            .child(say(600., 15., 18., t(name)).whitespace_nowrap())
            .child(glyph(CHEVRON, 18.))
            .on_click(cx.listener(|this, _, window, cx| this.layer.toggle(Open::Sort, Spot::Above, window, cx)));
        let row = div()
            .size_full()
            .flex()
            .items_center()
            .children(groups)
            .children(in_cloud.map(|chip| chip.ml(px(14.))))
            .child(div().flex_1())
            .child(state("ui.states.unread", hollow(c).into_any_element(), counts.unread, 0))
            .child(state("ui.states.reading", figure(19., 20., "%").into_any_element(), counts.reading, 1))
            .child(state("ui.states.finished", tick.into_any_element(), counts.finished, 2))
            .child(div().relative().ml(px(8.)).child(order).children(sorts))
            .child(
                round_button(if self.grid.on { "shelf" } else { "grid" }, if self.grid.on { SHELF } else { GRID }, 34., c)
                    .ml(px(6.))
                    .mr(px(-7.))
                    .tooltip(hint(t(if self.grid.on { "library.shelf" } else { "library.grid" }), c))
                    .on_click(cx.listener(|this, _, _, cx| this.open_grid(!this.grid.on, cx))),
            );
        // It answers also while the list of the orders is open, or the layer of the clouds.
        at(MARGIN - 13., room().bottom(861.)).w(px(room().w - 2. * MARGIN + 13.)).h(px(34.)).child(awake(row))
    }

    /// A filter with its sign and the number of books behind it.
    fn chip(&self, id: &'static str, words: SharedString, sign: AnyElement, count: usize, on: bool, c: &Night) -> Stateful<Div> {
        let (well, quiet, text) = (c.well, c.quiet, c.text);
        div()
            .id(id)
            .h(px(34.))
            .px(px(12.))
            .ml(px(4.))
            .flex_none()
            .rounded(px(17.))
            .flex()
            .items_center()
            .gap(px(7.))
            .cursor_pointer()
            .map(|chip| match on {
                true => chip.bg(well.opacity(0.75)).text_color(text).hover(|s| s),
                false => chip.text_color(quiet).hover(move |s| s.bg(quiet.opacity(0.12)).text_color(text)),
            })
            .child(sign)
            .child(steady(on, words))
            .child(figure(19., 20., count.to_string()))
    }

    /// What the right button of the mouse shows on a book.
    pub(super) fn menu(&self, book: usize, c: &Night, cx: &mut Context<Self>) -> Div {
        let (this, empty) = (cx.entity(), Book::default());
        let known = self.books.books.get(book).unwrap_or(&empty);
        let from = again(known);
        let mut items = book_items(known, Vec::new(), move |doing, window, cx| {
            this.update(cx, |this, cx| {
                this.layer.close(window, cx);
                match doing {
                    Doing::Read => this.read(book, from, window, cx),
                    Doing::Contents => _ = this.kit.clone().read_contents(book, window, cx),
                    Doing::About => this.tell(book, window, cx),
                    Doing::Favorite => this.like(book, cx),
                }
            });
        });
        if known.state == State::Cloud {
            // The same words as everywhere on this screen: bring it here, or let it be.
            let (this, comes) = (cx.entity(), self.coming.comes(book));
            items[1] = Item::new(self.fetch_words(book, known), move |window, cx| {
                this.update(cx, |this, cx| {
                    this.layer.close(window, cx);
                    if comes { this.stop(book, cx) } else { this.fetch(book, false, window, cx) }
                });
            });
        }
        book_menu(&self.kit, book, items, c, cx)
    }

    fn like(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(book) = self.books.books.get(index).cloned() else { return };
        toggle_favorite(&self.kit, index, cx);
        // On the shelf itself nothing is seen of it.
        let words = if book.favorite { "library.liked.off" } else { "library.liked.on" };
        self.say(fill(words, &[("title", &book.short)]), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filter_leaves_one_state_and_comes_back_to_all() {
        let mut view = View::default();
        let mut press = |which: usize| {
            only(&mut view, which);
            states(&view)
        };
        assert_eq!(press(1), [false, true, false]);
        assert_eq!(press(0), [true, true, false]);
        assert_eq!(press(1), [true, false, false]);
        assert_eq!(press(0), [true; 3]);
        assert_eq!((press(0), press(1), press(2)), ([true, false, false], [true, true, false], [true; 3]));
    }
}
