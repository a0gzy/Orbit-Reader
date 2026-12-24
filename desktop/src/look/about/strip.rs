//! The whole book as the strip of its chapters, lying on a slight bow like the horizon of the reader: what is read shines from dark to
//! golden, the lamp stands at the place, flags at the bookmarks. Under the mouse the chapters rise and the line below names the one that is
//! meant; a press opens the book there, and the reader offers the way back.
use super::*;
use crate::book::{Chapter, Mark};
use gpui::{Path, PathBuilder, Pixels, canvas, point};
use std::cell::RefCell;

/// The strip in units of the sketch: as wide as the words over it, its middle a little higher than its ends.
const WIDE: f32 = 456.;
const BOW: f32 = 12.;
/// Room over the ends of the line for the chapter that is read, the lamp on it and the flags; the line of words under it.
const OVER: f32 = 42.;
const WORDS: f32 = 26.;
/// Heights of the chapters: as they lie there, under the mouse, the one that is read, which is lower when it has no number to show.
const LIES: f32 = 10.;
const RISES: f32 = 21.;
const STANDS: f32 = 26.;
const NAMELESS: f32 = 17.;
/// Chapters so near to the mouse rise with the one under it.
const WAVE: f32 = 46.;
/// So wide is the one that is read at least: its number has room.
const OPEN: f32 = 40.;
const LAMP: f32 = 6.;

/// What the drawing depends on: the book and its place, the bookmarks, the mouse with how far the chapters have risen, the colours.
type Key = (usize, f32, State, usize, Option<(f32, f32)>, Colours);

pub struct Strip {
    /// Where the mouse was last, and how much the chapters have risen under it.
    mouse: f32,
    rise: Ease,
    chapter: Option<usize>,
    drawn: RefCell<Option<(Key, Rc<Blocks>)>>,
}

/// Outlines that have one colour, or one light that goes through all of them.
type Pieces = (Vec<Vec<(f32, f32)>>, Background);
/// The same as paths, for a place in the window and its scale.
type Built = (Point<Pixels>, f32, Vec<(Path, Background)>);

/// The chapters with their flags, and where the lamp stands. There are hundreds of them, and as words of a `Drawing` they would be written
/// and read again with every step of the mouse.
struct Blocks {
    pieces: Vec<Pieces>,
    lamp: (f32, f32),
    built: RefCell<Option<Built>>,
}

impl Blocks {
    fn show(self: &Rc<Self>) -> impl IntoElement + use<> {
        let this = self.clone();
        canvas(|_, _, _| (), move |bounds, _, window, _| this.paint(bounds.origin, window)).absolute().top_0().left_0().size_full()
    }

    fn paint(&self, origin: Point<Pixels>, window: &mut Window) {
        let mut built = self.built.borrow_mut();
        if built.as_ref().is_none_or(|built| built.0 != origin || built.1 != crate::ui::scale()) {
            let path = |(pieces, paint): &Pieces| {
                let mut path = PathBuilder::fill();
                for piece in pieces {
                    let mut corners = piece.iter().map(|&(x, y)| origin + point(px(x), px(y)));
                    corners.next().into_iter().for_each(|corner| path.move_to(corner));
                    corners.for_each(|corner| path.line_to(corner));
                    path.close();
                }
                path.build().ok().map(|path| (path, *paint))
            };
            let paths = self.pieces.iter().filter(|(pieces, _)| !pieces.is_empty()).filter_map(path).collect();
            *built = Some((origin, crate::ui::scale(), paths));
        }
        for (path, paint) in built.iter().flat_map(|built| &built.2) {
            window.paint_path(path.clone(), *paint);
        }
    }
}

impl Default for Strip {
    fn default() -> Self {
        Self { mouse: 0., rise: Ease::new(0.).time(Duration::from_millis(160)), chapter: None, drawn: RefCell::default() }
    }
}

impl Strip {
    /// What was drawn stays as long as nothing in it changes.
    fn drawn(&self, book: &Book, key: Key) -> Rc<Blocks> {
        let mut kept = self.drawn.borrow_mut();
        if let Some((_, blocks)) = kept.as_ref().filter(|kept| kept.0 == key) {
            return blocks.clone();
        }
        let blocks = Rc::new(draw(book, &key));
        *kept = Some((key, blocks.clone()));
        blocks
    }
}

impl Moves for Strip {
    fn step(&mut self) -> bool {
        self.rise.step()
    }
}

/// The part of the book before a chapter. The few words before the first one, a title or a motto, belong to that.
fn begins(chapters: &[Chapter], i: usize) -> f32 {
    if i == 0 { 0. } else { chapters.get(i).map_or(1., |chapter| chapter.at) }
}

/// Left edges of the chapters and the end of the last one: each as wide as it is long, the one that is read (`now`) with room for its number.
fn edges(chapters: &[Chapter], now: Option<usize>, wide: f32) -> Vec<f32> {
    let long = |i: usize| begins(chapters, i + 1) - begins(chapters, i);
    let own = now.map_or(0., |now| long(now) * wide);
    let open = if now.is_some() { own.max(OPEN) } else { 0. };
    let share = (wide - open) / (wide - own).max(1.);
    let mut x = 0.;
    let mut edges = vec![0.];
    for i in 0..chapters.len() {
        x += if Some(i) == now { open } else { long(i) * wide * share };
        edges.push(x.min(wide));
    }
    edges
}

/// Between two chapters. Hundreds of them have no room for that: there every tenth step changes the tone.
fn gap(chapters: usize) -> f32 {
    match chapters {
        ..=70 => 1.5,
        71..=150 => 0.7,
        _ => 0.,
    }
}

/// The chapter whose number stands up: that of the place, as long as the book is being read.
fn standing(book: &Book) -> Option<usize> {
    (book.state == State::Reading).then(|| book.section_now())
}

/// Where a part of the book is seen.
fn seen_at(chapters: &[Chapter], edges: &[f32], share: f32) -> f32 {
    let i = chapters.partition_point(|chapter| chapter.at <= share).saturating_sub(1);
    let (from, to) = (begins(chapters, i), begins(chapters, i + 1));
    let within = if to > from { ((share - from) / (to - from)).clamp(0., 1.) } else { 0. };
    edges[i].mix(edges[i + 1], within)
}

fn draw(book: &Book, (_, _, _, _, mouse, c): &Key) -> Blocks {
    let (chapters, now) = (&book.sections, standing(book));
    let (edges, gap, line) = (edges(chapters, now, WIDE), gap(chapters.len()), Bow::new(0., WIDE, OVER + BOW, BOW));
    let lamp = seen_at(chapters, &edges, book.read() / 100.);
    // A short piece of so flat a bow is straight.
    let piece = |from: f32, to: f32, high: f32| -> Vec<(f32, f32)> {
        let steps = ((to - from) / 40.).ceil().max(1.) as usize;
        let at = |n: usize, high: f32| {
            let x = from.mix(to, n as f32 / steps as f32);
            (x, line.at(x) - high)
        };
        (0..=steps).map(|n| at(n, 0.)).chain((0..=steps).rev().map(|n| at(n, high))).collect()
    };
    let high = |i: usize| {
        let rises = mouse.map_or(0., |(x, rise)| {
            let far = (edges[i] - x).max(x - edges[i + 1]).max(0.) / WAVE;
            (1. - far).max(0.).powi(2) * rise
        });
        let stands = if chapters[i].heading.number.is_some() { STANDS } else { NAMELESS };
        LIES.mix(RISES, rises).max(if Some(i) == now { stands } else { 0. })
    };
    let (mut read, mut rest) = (Vec::new(), [Vec::new(), Vec::new()]);
    for i in 0..chapters.len() {
        let (from, to) = (edges[i], (edges[i + 1] - gap).max(edges[i] + 0.4));
        let tone = chapters[i].heading.number.map_or(i, |number| number as usize) / 10 % 2;
        let cut = lamp.clamp(from, to);
        if cut > from {
            read.push(piece(from, cut, high(i)));
        }
        if cut < to {
            rest[tone].push(piece(cut, to, high(i)));
        }
    }
    let mut pieces: Vec<Pieces> = rest.into_iter().zip([0.34, 0.24]).map(|(rest, light)| (rest, c.quiet.opacity(light).into())).collect();
    // One light over all that is read: the nearer to the lamp the stronger.
    pieces.push((read, linear_gradient(90., linear_color_stop(c.lamp.opacity(0.3), 0.), linear_color_stop(c.lamp, 1.))));
    // The one under the mouse shines. That of the place stands there with its number already.
    let at = |x: f32| edges.partition_point(|&edge| edge <= x).saturating_sub(1).min(chapters.len() - 1);
    if let Some((i, light)) = mouse.map(|(x, rise)| (at(x), rise)).filter(|(i, _)| Some(*i) != now) {
        pieces.push((vec![piece(edges[i], (edges[i + 1] - gap).max(edges[i] + 2.), high(i))], c.title.opacity(0.75 * light).into()));
    }
    let flag = |mark: &Mark| {
        let x = seen_at(chapters, &edges, mark.share);
        // One that would stand behind the lamp stands beside it.
        let x = if (x - lamp).abs() < 11. { lamp + 11_f32.copysign(x - lamp) } else { x };
        let y = line.at(x) - high(at(x));
        vec![(x - 3., y - 10.), (x + 3., y - 10.), (x + 3., y - 0.5), (x, y - 3.5), (x - 3., y - 0.5)]
    };
    pieces.push((book.marks.iter().map(flag).collect(), c.soft.into()));
    let stands = now.map_or(LIES, high);
    Blocks { pieces, lamp: (lamp, line.at(lamp) - stands - LAMP + 1.), built: RefCell::default() }
}

/// The lamp of the strip: it burns where the book is, and is out before anybody has begun it.
fn lamp(book: &Book, (x, y): (f32, f32), c: &Colours) -> Div {
    let disc = |r: f32| at(x - r, y - r).size(px(2. * r)).rounded(px(r));
    match book.state {
        State::Unread => div().child(disc(LAMP - 0.5).left(px(x)).border(px(1.6)).border_color(c.quiet)),
        _ => div().child(disc(11.).bg(c.lamp.opacity(0.22))).child(disc(LAMP).bg(c.lamp)),
    }
}

impl About {
    /// The strip with its line of words. Nothing for a book that is all one piece.
    pub(super) fn strip(&self, index: usize, book: &Book, c: &Colours, cx: &mut Context<Self>) -> Option<Div> {
        if book.sections.len() < 2 {
            return None;
        }
        let strip = &self.strip;
        let mouse = (strip.rise.at > 0.).then_some((strip.mouse, strip.rise.at));
        let key = (index, book.read(), book.state, book.marks.len(), mouse, *c);
        let blocks = strip.drawn(book, key);
        let now = standing(book);
        let edges = Rc::new(edges(&book.sections, now, WIDE));
        let number = now.and_then(|now| Some((now, book.sections[now].heading.number?.to_string()))).and_then(|(now, number)| {
            // On the larger part of the block, that what is read of the chapter or that what is left.
            let (from, to, cut) = (edges[now], edges[now + 1], seen_at(&book.sections, &edges, book.read() / 100.));
            let lit = cut > (from + to) / 2.;
            let (from, to) = if lit { (from, cut) } else { (cut, to) };
            let size = [20., 18., 16., 14., 12.].into_iter().find(|size| Face::Narrow.width(900., &number, cx) * size <= to - from - 3.)?;
            let high = Bow::new(0., WIDE, OVER + BOW, BOW).at((from + to) / 2.) - STANDS / 2.;
            let words = figure(size, size, number).text_color(if lit { c.ink } else { c.text });
            Some(at(from, high - size / 2.).w(px(to - from)).flex().justify_center().child(words))
        });
        let view = cx.entity();
        let area = scrub("strip", {
            let edges = edges.clone();
            move |s, window, cx| {
                let x = s.x.clamp(0., WIDE - 0.01);
                let chapter = edges.partition_point(|&edge| edge <= x).saturating_sub(1).min(edges.len() - 2);
                view.update(cx, |this, cx| this.on_strip(index, s.phase, x, chapter, window, cx));
            }
        });
        // The chapter under the mouse, otherwise that of the place; at the end of the book a word about what can be done here.
        let told = strip.chapter.filter(|_| strip.rise.target() > 0.).or(match book.state {
            State::Finished => None,
            _ => Some(book.section_now()),
        });
        let words = match told.and_then(|i| Some((i, book.sections.get(i)?))) {
            Some((i, chapter)) => {
                let time = numbers::span(book.section_minutes(i));
                let time = if strip.rise.target() == 0. && book.state == State::Reading {
                    fill("ui.more", &[("time", &numbers::span(book.chapter_minutes_left))])
                } else {
                    time
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(title(17., 22., chapter.heading.title()).text_color(c.text).truncate())
                    .child(say(600., 14., 20., time).flex_none().text_color(c.quiet).whitespace_nowrap())
            }
            None => div().child(say(500., 14., 20., t("about.strip.how")).text_color(c.quiet)),
        };
        let bow = at(0., 0.)
            .w(px(WIDE))
            .h(px(OVER + BOW + 4.))
            .child(blocks.show())
            .child(lamp(book, blocks.lamp, c))
            .children(number)
            .child(area);
        let words = at(0., OVER + BOW + 6.).w(px(WIDE)).h(px(WORDS - 4.)).child(words);
        Some(div().relative().flex_none().mt(px(10.)).w(px(WIDE)).h(px(OVER + BOW + 2. + WORDS)).child(bow).child(words))
    }

    fn on_strip(&mut self, book: usize, phase: Phase, x: f32, chapter: usize, window: &mut Window, cx: &mut Context<Self>) {
        match phase {
            Phase::Leave => self.strip.rise.to(0.),
            Phase::Up => {
                self.close(window, cx);
                let place = self.kit.model.read(cx).shelf().books.get(book).and_then(|book| Some(book.sections.get(chapter)?.place));
                self.kit.clone().read(book, place, window, cx);
                self.strip.rise.to(0.);
            }
            Phase::Hover | Phase::Down | Phase::Move => {
                (self.strip.mouse, self.strip.chapter) = (x, Some(chapter));
                self.strip.rise.to(1.);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{Heading, Measure};
    use std::prelude::v1::test;

    fn book(count: usize, state: State, percent: f32) -> Book {
        let heading = |i: usize| Heading { number: Some(i as u32 + 1), ..Heading::default() };
        let chapters = Chapter::list((0..count).map(|i| (heading(i), 5000 + i % 7 * 900, 1000 + i % 5 * 300)));
        let measure = Rc::new(Measure::new(&chapters));
        let place = measure.place(percent / 100.);
        Book { sections: chapters.clone(), chapters, measure, state, percent, place, ..Book::default() }
    }

    #[test]
    fn the_whole_book_has_room_and_the_number_too() {
        for count in [2, 34, 97, 257, 1200] {
            let book = book(count, State::Reading, 40.);
            let now = standing(&book).unwrap();
            let edges = edges(&book.sections, Some(now), WIDE);
            assert_eq!(edges.len(), count + 1);
            assert!((edges[count] - WIDE).abs() < 0.05 && edges.windows(2).all(|pair| pair[1] >= pair[0]), "{count}");
            assert!(edges[now + 1] - edges[now] >= OPEN - 0.01, "{count}: {}", edges[now + 1] - edges[now]);
            // The lamp stands in the chapter of the place, and the ends of the book at the ends of the strip.
            let lamp = seen_at(&book.sections, &edges, 0.4);
            assert!((edges[now]..=edges[now + 1]).contains(&lamp), "{count}: {lamp}");
            assert!(seen_at(&book.sections, &edges, 0.) == 0. && (seen_at(&book.sections, &edges, 1.) - WIDE).abs() < 0.05);
        }
        assert_eq!((standing(&book(9, State::Finished, 100.)), standing(&book(9, State::Unread, 0.))), (None, None));
    }

    #[test]
    fn every_state_is_drawn() {
        for (state, percent) in [(State::Unread, 0.), (State::Reading, 0.4), (State::Reading, 99.), (State::Finished, 100.)] {
            for count in [2, 257] {
                let key = (0, percent, state, 0, Some((200., 1.)), palette::own(0));
                let _ = draw(&book(count, state, percent), &key);
            }
        }
    }
}
