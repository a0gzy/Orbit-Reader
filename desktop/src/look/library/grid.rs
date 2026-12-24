//! All books at once. The ground rises over the sky, and every book turns its cover to the front and flies from where it stands into a
//! grid over the whole window, the open one comes down from the sky. A press takes one of them: it becomes the light, and the others go
//! back to their places.
use super::*;

/// The covers are as large as the window allows, between these widths.
const LARGE: f32 = 232.;
const SMALL: f32 = 104.;
/// Over a cover stand the arc and the name of its group, under it the words; the first row begins under the bar.
const OVER: f32 = 44.;
const UNDER: f32 = 76.;
const TOP: f32 = 66.;
/// Below the grid is the line of tools.
const FOOT: f32 = 48.;
/// How far a cover rises under the mouse.
const LIFT: f32 = 6.;

/// Books under one arc: a group, or a piece of it in one row.
#[derive(Clone, PartialEq, Debug)]
struct Run {
    first: usize,
    last: usize,
    title: SharedString,
}

/// Where every book lies, from the left margin and the top of the first row.
#[derive(Default, Debug)]
struct Lying {
    keys: Vec<Key>,
    places: Vec<(f32, f32)>,
    runs: Vec<Run>,
    columns: usize,
    card: f32,
    height: f32,
}

fn row(card: f32) -> f32 {
    OVER + card * 1.5 + UNDER
}

/// Width of the covers, distance of two and how many stand in a row: all books are seen at once if that is possible.
fn fit(view: f32, high: f32, count: usize) -> (f32, f32, usize) {
    let mut card = LARGE;
    loop {
        let columns = (((view + card * 0.24) / (card * 1.24)) as usize).max(2);
        let rows = count.div_ceil(columns).max(1);
        if rows as f32 * row(card) <= high || card <= SMALL {
            // The last row shall not be nearly empty, and few books not stand too far from each other.
            let columns = match rows {
                1 => columns.min(count).max(2),
                _ if card > SMALL => count.div_ceil(rows).max(2),
                _ => columns,
            };
            // Where the covers come near to the margins they reach them.
            let whole = (view - card) / (columns - 1) as f32;
            let pitch = if whole < card * 1.75 { whole } else { card * 1.6 };
            return (card, pitch, columns);
        }
        card -= 2.;
    }
}

impl Lying {
    fn new(sections: &[crate::model::Section], rest: &SharedString, view: f32, high: f32) -> Self {
        let count: usize = sections.iter().map(|section| section.books.len()).sum();
        let (card, pitch, columns) = fit(view, high, count);
        let wide = (columns.min(count.max(1)) - 1) as f32 * pitch + card;
        let left = ((view - wide) / 2.).max(0.);
        // A few of them stand in the middle of the window, a little higher than half-way.
        let top = ((high - count.div_ceil(columns) as f32 * row(card)) * 0.42).max(0.);
        let mut seen = HashMap::<usize, usize>::new();
        let mut out = Self { card, columns, ..Self::default() };
        for section in sections {
            for (i, &book) in section.books.iter().enumerate() {
                let nth = seen.entry(book).or_default();
                let at = out.places.len();
                out.keys.push((book, *nth));
                *nth += 1;
                out.places.push((left + (at % columns) as f32 * pitch, top + (at / columns) as f32 * row(card)));
                let title = if section.rest { rest } else { &section.title };
                match out.runs.last_mut().filter(|_| i > 0 && !at.is_multiple_of(columns)) {
                    Some(run) => run.last = at,
                    None => out.runs.push(Run { first: at, last: at, title: title.clone() }),
                }
            }
        }
        out.height = out.places.last().map_or(0., |place| place.1 + row(card));
        out
    }
}

pub struct Grid {
    pub on: bool,
    /// 0 is the shelf, 1 the grid.
    pub open: Ease,
    lying: Rc<Lying>,
    pile: Scroll,
    /// Books on their way after the shelf was arranged anew: where they lay before.
    flow: Ease,
    before: HashMap<Key, (f32, f32)>,
    pub under: Option<Key>,
    lifts: HashMap<Key, Ease>,
}

impl Moves for Grid {
    fn step(&mut self) -> bool {
        let mut moving = self.open.step() | self.flow.step() | self.pile.step();
        self.lifts.values_mut().for_each(|lift| moving |= lift.step());
        self.lifts.retain(|_, lift| lift.moving() || lift.at > 0.);
        moving
    }
}

impl Grid {
    pub fn new(on: bool) -> Self {
        Self {
            on,
            open: Ease::new(if on { 1. } else { 0. }).time(TURN).curve(curve::both),
            lying: Rc::default(),
            pile: Scroll::new(),
            flow: Ease::new(1.).time(Duration::from_millis(280)).curve(curve::both),
            before: HashMap::new(),
            under: None,
            lifts: HashMap::new(),
        }
    }

    fn high() -> f32 {
        room().h - TOP - FOOT
    }

    /// Lays all books anew; `flows` when somebody shall see where they go.
    pub fn lay(&mut self, shelf: &Arranged, rest: &SharedString, flows: bool) {
        let new = Lying::new(&shelf.sections, rest, Library::view(), Self::high());
        if new.places == self.lying.places && new.keys == self.lying.keys {
            // The same books at the same places may stand under other names: those of the authors, or none.
            if new.runs != self.lying.runs {
                self.lying = Rc::new(new);
            }
            return;
        }
        let old = std::mem::replace(&mut self.lying, Rc::new(new));
        self.lifts.clear();
        if flows && self.open.at > 0. {
            self.before = old.keys.iter().copied().zip(old.places.iter().copied()).collect();
            self.flow.set(0.);
            self.flow.to(1.);
        }
        self.pile.size(self.lying.height, Self::high());
    }
}

impl Library {
    pub(super) fn open_grid(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(key) = self.grid.under.take() {
            self.touch_cover(key, false, cx);
        }
        self.grid.on = on;
        self.grid.open.to(if on { 1. } else { 0. });
        self.pulled = None;
        // What was said about the shelf means nothing here.
        self.note = Note::default();
        self.arrange(Some(PULL), cx);
        self.go_home(cx);
        cx.notify();
    }

    /// The arrow keys lead from cover to cover, up and down by a row.
    pub(super) fn walk_grid(&mut self, by: isize, rows: bool, cx: &mut Context<Self>) {
        let lying = self.grid.lying.clone();
        let Some(last) = lying.keys.len().checked_sub(1) else { return };
        let open = self.shelf.chosen();
        let is_here = |key: &Key| self.grid.under.map_or(key.0 == open, |under| under == *key);
        let here = lying.keys.iter().position(is_here).unwrap_or(0);
        let by = if rows { by * lying.columns as isize } else { by };
        let at = match here.checked_add_signed(by) {
            Some(new) if new <= last => new,
            _ if rows => here,
            _ if by > 0 => last,
            _ => 0,
        };
        if let Some(before) = self.grid.under {
            self.touch_cover(before, false, cx);
        }
        self.touch_cover(lying.keys[at], true, cx);
        let top = lying.places[at].1;
        self.grid.pile.reveal(top, top + row(lying.card), 0.);
    }

    /// A book of the grid is taken: everybody goes to his place, this one becomes the light.
    pub(super) fn take(&mut self, book: usize, cx: &mut Context<Self>) {
        self.open_grid(false, cx);
        self.light_up(book, false, cx);
        cx.notify();
    }

    pub(super) fn touch_cover(&mut self, key: Key, on: bool, cx: &mut Context<Self>) {
        if !on && self.has_menu(key.0) {
            self.menu_of = Some(Held::Cover(key));
            return;
        }
        self.grid.lifts.entry(key).or_insert_with(|| Ease::new(0.).time(Duration::from_millis(150))).to(if on { 1. } else { 0. });
        if on {
            self.grid.under = Some(key);
        } else if self.grid.under == Some(key) {
            self.grid.under = None;
        }
        cx.notify();
    }

    /// Where a book stands while it is not in the grid.
    fn stand_of(&self, key: Key) -> Option<Seat> {
        if key.0 == self.shelf.chosen() {
            return Some(self.in_the_sky());
        }
        self.row.find(key).map(|slot| self.on_shelf(slot))
    }

    /// Where a cover lies in the grid, in the window; None when the grid is closed.
    pub(super) fn seat_in_grid(&self, book: usize) -> Option<Seat> {
        let lying = self.grid.lying.clone();
        // A book with several tags lies there several times: the one under the mouse is meant.
        let key = self.grid.under.filter(|key| key.0 == book).unwrap_or((book, 0));
        let place = lying.keys.iter().position(|other| *other == key).filter(|_| self.grid.open.at == 1.)?;
        let (x, y) = lying.places[place];
        Some(self.lies(key, (x, y - self.grid.pile.at() + OVER)))
    }

    /// The seat of a cover whose card begins here.
    fn lies(&self, key: Key, (x, top): (f32, f32)) -> Seat {
        let card = self.grid.lying.card;
        Seat {
            x: MARGIN + x + card / 2.,
            y: TOP + top + card * 0.75,
            h: card * 1.5,
            back: 0.,
            front: card,
            flap: 0.,
            dim: 0.,
            light: self.cover_light(key),
        }
    }

    pub(super) fn grid(&self, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        let (lying, open, flow) = (self.grid.lying.clone(), self.grid.open.at, self.grid.flow.at);
        let (card, high) = (lying.card, Grid::high());
        let up = self.grid.pile.at();
        let flowing = self.grid.flow.moving();
        let mut books: Vec<AnyElement> = Vec::new();
        for (i, (&key, &(x, y))) in lying.keys.iter().zip(&lying.places).enumerate() {
            let old = self.grid.before.get(&key).copied().filter(|_| flowing);
            let (x, y) = old.map_or((x, y), |old| old.mix((x, y), flow));
            let seen = if flowing && old.is_none() { flow } else { 1. };
            let top = y - up + OVER;
            if top > high + 40. || top + card * 1.5 + UNDER < -40. {
                continue;
            }
            if open < 1. {
                // In the window: the way of the books begins on the ground.
                let Some(from) = self.stand_of(key) else { continue };
                let seat = flight::turned(from, self.lies(key, (x, top)), open);
                let w = seat.back + seat.front;
                let body = self.volume(key.0, seat, window, cx).shadow(vec![shadow(14., 34., 0.5 * open)]);
                books.push(at(seat.x - w / 2., seat.y - seat.h / 2. - TOP).opacity(seen).child(body).into_any_element());
            }
            let words = ((open - 0.6) / 0.4).max(0.) * seen;
            if words > 0. {
                books.push(self.card(i, key, (MARGIN + x, top), words, open == 1., c, window, cx).into_any_element());
            }
        }
        let light = ((open - 0.7) / 0.3).max(0.) * if flowing { (flow * 4. - 3.).max(0.) } else { 1. };
        let (arcs, names) = self.arcs(&lying, up, c, cx);
        let pile = strip("pile", &self.grid.pile, Axis::Vertical, row(card))
            .size_full()
            .child(div().absolute().size_full().opacity(light).child(Rc::new(arcs).show()).children(names))
            .children(books)
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.grid.pile.was_dragged() {
                    this.open_grid(false, cx);
                }
            }));
        let rail = at(0., 0.).w(px(room().w - 10.)).h_full();
        at(0., TOP)
            .w_full()
            .h(px(high))
            .child(pile)
            .when(open == 1., |grid| grid.child(rail.child(bar(&self.grid.pile, Axis::Vertical, scroll_look(c)))))
            .children(self.nothing(c, cx).filter(|_| open == 1.))
    }

    /// How much of a cover is seen in the grid: more under the mouse, less of one that is only in Dropbox.
    fn cover_light(&self, key: Key) -> f32 {
        let lift = self.grid.lifts.get(&key).map_or(0., |lift| lift.at);
        let away = self.books.books.get(key.0).is_some_and(|book| book.state == State::Cloud);
        palette::veil(key.0, false) * if away { 0.45.mix(0.8, lift) } else { 0.88.mix(1., lift) }
    }

    /// One book of the grid: its cover and its words. While the books are on their way the covers are drawn by `volume`.
    #[allow(clippy::too_many_arguments)]
    fn card(
        &self,
        place: usize,
        key: Key,
        (x, y): (f32, f32),
        seen: f32,
        rests: bool,
        c: &Night,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (index, w) = (key.0, self.grid.lying.card);
        let shelf = self.books.clone();
        let empty = Book::default();
        let book = shelf.books.get(index).unwrap_or(&empty);
        let lift = self.grid.lifts.get(&key).map_or(0., |lift| lift.at);
        let light = self.cover_light(key);
        let comes = self.coming.share(index);
        // Under a small cover the number of the volume goes before anything is cut: it stands on the cover, and in the order of the row.
        let wide = |text: &str| Face::Sans.width(600., text, cx) * 14.;
        let stars = if book.stars > 0 { 32. } else { 0. };
        let part = part(book).map(|part| sentence(&part)).filter(|part| wide(part) + 6. + wide(&state_words(book)) + stars <= w + 4.);
        let state = match (&part, book.state) {
            _ if self.coming.comes(index) => figure(18., 18., numbers::percent(comes.unwrap_or(0.) * 100.)).text_color(c.lamp),
            (Some(_), State::Reading) => figure(18., 18., state_words(book)).text_color(c.lamp),
            (Some(_), _) => say(600., 14., 18., state_words(book)),
            (None, State::Reading) => figure(18., 18., state_words(book)).text_color(c.lamp),
            (None, _) => say(600., 14., 18., sentence(&state_words(book))),
        };
        let stars = (book.stars > 0).then(|| {
            let star = icon_on(24., STAR, 13., 1.4, c.soft, true);
            div().flex().items_center().gap(px(2.)).child(figure(18., 18., book.stars.to_string()).text_color(c.soft)).child(star)
        });
        let line = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .whitespace_nowrap()
            .overflow_hidden()
            .text_color(c.quiet)
            .children(part.map(|part| say(600., 14., 18., part)))
            .child(state)
            .children(stars);
        let size = if w > 130. { (17., 20., 2) } else { (15., 18., 2) };
        let open = index == self.shelf.chosen();
        let cover = rests.then(|| {
            let sky = Sky::of(room());
            // The next press may let it fly: its picture for the sky shall be there.
            if lift > 0. {
                art::cover(&self.kit, index, sky.cover.0, sky.cover.1, window, cx);
            }
            at(0., -LIFT * lift)
                .rounded(px(3.))
                .shadow(vec![shadow(14. + 8. * lift, 34. + 16. * lift, 0.5)])
                .child(picture(&self.kit, index, (w, w * 1.5), (w, w * 1.5), light, window, cx))
                .children(comes.map(|share| {
                    // On its way here it comes out of the dark from below.
                    let (whole, high) = (palette::veil(index, false), w * 1.5 * share);
                    let bright = picture(&self.kit, index, (w, w * 1.5), (w, w * 1.5), whole, window, cx);
                    let part = at(0., w * 1.5 - high).w(px(w)).h(px(high)).overflow_hidden().child(bright.top(px(high - w * 1.5)));
                    div()
                        .absolute()
                        .size_full()
                        .top_0()
                        .left_0()
                        .child(part)
                        .child(at(0., w * 1.5 - high - 1.).w(px(w)).h(px(2.)).bg(c.lamp))
                }))
                .when(open || lift > 0., |cover| {
                    let colour = if open { c.lamp } else { c.title.opacity(0.8 * lift) };
                    cover.child(at(-4., -4.).w(px(w + 8.)).h(px(w * 1.5 + 8.)).rounded(px(6.)).border(px(1.5)).border_color(colour))
                })
        });
        at(x, y)
            .id(("card", place))
            .w(px(w))
            .h(px(w * 1.5 + UNDER))
            .cursor_pointer()
            .children(cover)
            .child(
                at(0., w * 1.5 + 8.)
                    .w(px(w + 12.))
                    .opacity(seen)
                    .child(line)
                    .child(broken(Face::Serif, 500., size, &book.short, w, cx).mt(px(1.)).text_color(if open { c.title } else { c.text })),
            )
            .on_hover(cx.listener(move |this, on: &bool, _, cx| this.touch_cover(key, *on, cx)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if this.grid.pile.was_dragged() {
                    return;
                }
                if event.click_count() == 2 {
                    let from = this.books.books.get(index).and_then(again);
                    this.read(index, from, window, cx)
                } else {
                    this.take(index, cx)
                }
            }))
            .on_mouse_down(MouseButton::Right, Self::opens_menu(index, cx))
    }

    /// Over every group its name and an arc, on which the read part of every book is lit.
    fn arcs(&self, lying: &Lying, up: f32, c: &Night, cx: &App) -> (Drawing, Vec<Div>) {
        let (mut arcs, mut names) = (Drawing::new(), Vec::new());
        let (mut dim, mut done, mut lit, mut dots) = (String::new(), String::new(), String::new(), Vec::new());
        let mut said = None;
        for run in &lying.runs {
            let (Some(&(from, y)), Some(&(to, _))) = (lying.places.get(run.first), lying.places.get(run.last)) else { continue };
            let (from, to, top) = (MARGIN + from, MARGIN + to + lying.card, y - up);
            if top + OVER < 0. || top > Grid::high() {
                continue;
            }
            let bow = Bow::new(from, to, top + OVER - 8., if run.first == run.last { 7. } else { 10. });
            dim += &bow.piece(from, to);
            // In the next row the same name says nothing new.
            let told = said.replace(run.title.clone()).is_some_and(|last| last == run.title);
            if !run.title.is_empty() && !told {
                let wide = (to - from).max(lying.card + 20.);
                let whole = Face::Narrow.width(900., &run.title, cx) * 20. <= wide;
                let name = figure(if whole { 20. } else { 17. }, 20., run.title.clone()).text_color(c.name).truncate();
                names.push(at(from, top + 1.).w(px(wide)).child(name));
            }
            for place in run.first..=run.last {
                let (Some(&(x, _)), Some(key)) = (lying.places.get(place), lying.keys.get(place)) else { continue };
                let (a, Some(book)) = (MARGIN + x, self.books.books.get(key.0)) else { continue };
                match book.state {
                    State::Finished => done += &bow.piece(a, a + lying.card),
                    State::Reading => {
                        let b = a + lying.card * (book.read() / 100.).clamp(0.01, 1.);
                        lit += &bow.piece(a, b);
                        dots.push((b, bow.at(b)));
                    }
                    _ => {}
                }
            }
        }
        arcs.line(&dim, 1.2, c.line.opacity(0.4)).round(&done, 2.4, c.soft.opacity(0.85)).round(&lit, 3., c.lamp);
        dots.into_iter().for_each(|dot| _ = arcs.dot(dot, 4., c.lamp));
        (arcs, names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Section;

    #[test]
    fn few_books_are_large_and_many_scroll() {
        for (view, high, count) in
            [(1328., 786., 10), (1328., 786., 11), (1562., 786., 11), (1328., 1086., 11), (1328., 786., 1), (1562., 786., 60)]
        {
            let (card, pitch, columns) = fit(view, high, count);
            assert!((SMALL..=LARGE).contains(&card) && pitch >= card * 1.1, "{count}: {card} {pitch}");
            assert!((columns - 1) as f32 * pitch + card <= view + 0.1, "{count}: {columns} times {pitch}");
            assert!(card <= SMALL || count.div_ceil(columns) as f32 * row(card) <= high, "{count}: {card}");
        }
        assert!(fit(1328., 786., 11).0 > 150.);
    }

    #[test]
    fn a_group_breaks_at_the_end_of_a_row() {
        let section =
            |title: &'static str, books: std::ops::Range<usize>| Section { title: title.into(), rest: false, books: books.collect() };
        let lying = Lying::new(&[section("One", 0..2), section("Two", 2..13)], &"rest".into(), 1328., 786.);
        let runs: Vec<_> = lying.runs.iter().map(|run| (run.first, run.last, run.title.to_string())).collect();
        let columns = lying.places.iter().filter(|place| place.1 == lying.places[0].1).count();
        assert_eq!(runs, [(0, 1, "One".into()), (2, columns - 1, "Two".into()), (columns, 12, "Two".into())]);
        assert!((lying.places[0].0 + lying.places[columns - 1].0 + lying.card - 1328.).abs() < 0.1, "in the middle");
    }
}
