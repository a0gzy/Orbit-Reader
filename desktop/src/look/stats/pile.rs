//! The books of a period lie on each other, as thick as the time they took: the spines of the shelf on their side.
use super::scene;
use crate::{
    look::{Night, STAR, palette, state_words},
    model::{Book, BookShare, Paper, Pictures, State},
    prefs::{Light, prefs},
    ui::{numbers, prelude::*},
};
use std::{rc::Rc, sync::Arc, time::Duration};

/// Thickness of a book: the least that has room for its title, the most in the room of a month, and the most of all. One book
/// alone has nothing to be compared with.
const THICK: (f32, f32) = (28., 190.);
const THICKEST: f32 = 250.;
const ROOM: f32 = 360.;
/// The same where nothing but the pile stands in the middle of the page.
const LONELY: f32 = 330.;
const ALONE: f32 = 149.;
/// From this thickness on the time stands under the title.
const TALL: f32 = 80.;
const GAP: f32 = 2.;
/// How far the books of a pile stand from its edges, all together: nobody lays them exactly over each other.
pub const LOOSE: f32 = 25.;
/// The end of a book in the colour of the charts.
const END: f32 = 10.;

/// One book on its way to its place.
pub struct Lying {
    pub book: usize,
    pub minutes: u32,
    /// Its part of the time of all books, from the day it was laid here: one that leaves keeps it.
    share: f32,
    top: Glide,
    high: Glide,
    /// Whether it is there, 0 to 1.
    there: Ease,
    /// How far it is pulled out: a little under the mouse, wholly when it is chosen.
    out: Ease,
    /// How dark it is: something else is told about, in which it was not read.
    dark: Ease,
    /// Its minutes in what is told about, instead of those of the whole period.
    pub told: Option<u32>,
    leaves: bool,
}

pub struct Pile {
    books: Vec<Lying>,
    pub scroll: Scroll,
    /// Height of all books.
    all: f32,
}

/// How thick every book is. Twice the time is twice the book: when the thickest one may not grow any more, the others stay thinner
/// too, and what is left of the room stays free. `lonely`: the pile has the page for itself.
fn thickness(seconds: &[f32], room: f32, lonely: bool) -> Vec<f32> {
    if seconds.len() == 1 {
        return vec![ALONE];
    }
    let most = (THICK.1 + (room - ROOM).max(0.) * if lonely { 0.5 } else { 0.25 }).min(if lonely { LONELY } else { THICKEST });
    let (all, longest) = (seconds.iter().sum::<f32>(), seconds.iter().copied().fold(1., f32::max));
    scene::share_out(seconds, room.min(all / longest * most), THICK.0, most)
}

impl Pile {
    pub fn new() -> Self {
        Self { books: Vec::new(), scroll: Scroll::new(), all: 0. }
    }

    /// Lays the books of a period, the one that was read least on top. Those that lay there before move to their new places.
    pub fn lay(&mut self, shares: &[BookShare], (room, lonely): (f32, bool), chosen: Option<usize>, at_once: bool) {
        let read: Vec<&BookShare> = shares.iter().filter(|share| share.minutes > 0).rev().collect();
        let weights: Vec<f32> = read.iter().map(|share| share.read.seconds as f32).collect();
        let gaps = GAP * read.len().saturating_sub(1) as f32;
        let thick = thickness(&weights, room - gaps, lonely);
        let all = weights.iter().sum::<f32>().max(1.);
        for lying in &mut self.books {
            lying.leaves = !read.iter().any(|share| share.book == lying.book);
            lying.there.to(if lying.leaves { 0. } else { 1. });
        }
        let mut top = 0.;
        for (share, high) in read.into_iter().zip(thick) {
            match self.books.iter_mut().find(|lying| lying.book == share.book) {
                Some(lying) => {
                    (lying.minutes, lying.share) = (share.minutes, share.read.seconds as f32 / all);
                    if at_once {
                        lying.top.set(top);
                        lying.high.set(high);
                    } else {
                        lying.top.to(top);
                        lying.high.to(high);
                    }
                }
                None => {
                    let mut there = Ease::new(if at_once { 1. } else { 0. }).time(Duration::from_millis(220));
                    there.to(1.);
                    let soft = Ease::new(0.).time(Duration::from_millis(160));
                    let (top, high) = (Glide::new(top, 12.), Glide::new(high, 12.));
                    let (out, dark) = (soft.clone(), soft);
                    let (book, minutes, share) = (share.book, share.minutes, share.read.seconds as f32 / all);
                    let new = Lying { book, minutes, share, top, high, there, out, dark, told: None, leaves: false };
                    self.books.push(new);
                }
            }
            top += high + GAP;
        }
        self.all = (top - GAP).max(0.);
        self.scroll.size(self.all, room);
        self.pull(chosen, None);
    }

    /// The chosen book is pulled out, that under the mouse comes a little, and so do those that were read in what is told about,
    /// with their minutes in it. All others step back.
    pub fn pull(&mut self, chosen: Option<usize>, told: Option<&[(usize, u32)]>) {
        for lying in &mut self.books {
            let part = told.map(|told| told.iter().find(|part| part.0 == lying.book).map_or(0, |part| part.1));
            lying.told = part.filter(|minutes| *minutes > 0);
            let own = chosen == Some(lying.book);
            let there = part.is_none_or(|minutes| minutes > 0);
            lying.out.to(if own {
                1.
            } else if part.is_some() && there {
                0.3
            } else {
                0.
            });
            lying.dark.to(if there && (told.is_some() || own || chosen.is_none()) { 0. } else { 1. });
        }
    }

    /// Only this book is told about, with all its time: it comes a little, and the others step back.
    pub fn single(&mut self, chosen: Option<usize>, book: usize) {
        for lying in &mut self.books {
            let own = lying.book == book;
            lying.told = None;
            lying.out.to(if chosen == Some(lying.book) { 1. } else { 0.3 * own as u8 as f32 });
            lying.dark.to(!own as u8 as f32);
        }
    }

    pub fn moving(&mut self) -> impl Iterator<Item = &mut dyn Moves> {
        self.books.retain(|lying| !lying.leaves || lying.there.at > 0.);
        let books = self.books.iter_mut().flat_map(|lying| {
            let ways: [&mut dyn Moves; 5] = [&mut lying.top, &mut lying.high, &mut lying.there, &mut lying.out, &mut lying.dark];
            ways
        });
        books.chain([&mut self.scroll as &mut dyn Moves])
    }

    /// The height of all books on each other, as far as it is seen.
    pub fn high(&self, room: f32) -> f32 {
        self.all.min(room)
    }

    /// Upper and lower edge of a book in the pile.
    pub fn place(&self, book: usize) -> Option<(f32, f32)> {
        self.books.iter().find(|lying| lying.book == book).map(|lying| (lying.top.at, lying.top.at + lying.high.at))
    }

    pub fn books(&self) -> impl Iterator<Item = &Lying> {
        self.books.iter()
    }

    /// The book after or before this one, from the top down.
    pub fn next(&self, book: Option<usize>, down: bool) -> Option<usize> {
        let mut order: Vec<&Lying> = self.books.iter().filter(|lying| !lying.leaves).collect();
        order.sort_by(|a, b| a.top.target.total_cmp(&b.top.target));
        let last = order.len().checked_sub(1)?;
        let at = match book.and_then(|book| order.iter().position(|lying| lying.book == book)) {
            Some(at) if down => (at + 1).min(last),
            Some(at) => at.saturating_sub(1),
            None if down => 0,
            None => last,
        };
        Some(order[at].book)
    }

    /// Brings a book into view when there are more of them than room.
    pub fn reveal(&self, book: usize) {
        if let Some(lying) = self.books.iter().find(|lying| lying.book == book) {
            self.scroll.reveal(lying.top.target, lying.top.target + lying.high.target, 8.);
        }
    }
}

/// How a book of the pile is seen in this frame.
pub struct Seen<'a> {
    pub c: &'a Night,
    /// The end of the book: its colour in the charts.
    pub tone: Hsla,
    /// The book that throws the light.
    pub open: bool,
    pub wide: f32,
    /// How far the books stand from the edges of the pile, at most `LOOSE`.
    pub loose: f32,
    /// How far the pile is scrolled.
    pub scrolled: f32,
    /// A piece of its cover, as large as `art_size` says.
    pub art: Option<Arc<RenderImage>>,
}

/// How far the cloth covers it along the slant.
const SLANT: f32 = 0.3;
/// The first line of a title keeps this distance from the slant.
const CLEAR: f32 = 13.;
/// From this width on a book has room for larger letters, and for its time in figures at the other end.
const BROAD: f32 = 440.;

/// Width of the strip on a book of this thickness: a thin one needs its room for the title, a broad one has enough of it, until it is so thick
/// that the picture would take the room of the letters.
fn strip_wide(high: f32, broad: bool) -> f32 {
    if broad { ((high - THICK.0) * 0.6 + 60.).min(168.) } else { (high - THICK.0) * 0.5 + 31. }
}

/// The piece of the cover on a book, as on the spines of the shelf. Some sizes for all: a book that grows shows more of it.
fn art_size(high: f32, broad: bool) -> (f32, f32) {
    let high = [TALL, THICK.1, THICKEST].into_iter().find(|size| high <= *size).unwrap_or(LONELY);
    (strip_wide(high, broad), high)
}

/// Lesser words in the colour of the others, as quiet as they can be: on both ends of the ground they are still read easily.
fn quieter(ink: Hsla, ground: [Hsla; 2]) -> Hsla {
    let read = |ink: &Hsla| ground.iter().all(|ground| palette::contrast(*ink, *ground) >= 4.6);
    [0.35, 0.28, 0.21, 0.14, 0.07].map(|share| ink.mix(ground[1], share)).into_iter().find(read).unwrap_or(ink)
}

/// The busiest part of the cover in the size of the strip; None while it is made and for a book without a cover.
pub fn art(pictures: &mut Pictures, lying: &Lying, wide: f32, window: &Window, cx: &mut Context<Pictures>) -> Option<Arc<RenderImage>> {
    let (file, crop) = (pictures.file(lying.book, cx)?, palette::measured(lying.book)?.crop);
    let size = art_size(lying.high.target, wide >= BROAD);
    let what = ("lying", file.clone(), crop.map(f32::to_bits));
    let make = move |paper: Paper| {
        let whole = open_picture(&file)?;
        let (w, h) = (whole.width() as f32, whole.height() as f32);
        let wide = (crop[2] * w).min(h * size.0 / size.1);
        // A strip that is much higher than the busiest part of the cover comes nearer: above and below that part many covers have only an edge.
        let wide = if size.1 > THICKEST { wide.min(crop[2] * w * 1.3 * size.0 / size.1) } else { wide };
        let high = wide * size.1 / size.0;
        let from = |middle: f32, size: f32, all: f32| (middle - size / 2.).clamp(0., all - size) as u32;
        let (x, y) = (from((crop[0] + crop[2] / 2.) * w, wide, w), from((crop[1] + crop[2] / 2.) * h, high, h));
        // On most covers the title stands below: pieces of its letters are no picture.
        let y = y.min((0.74 * h - high).max(0.) as u32);
        Ok(scaled(&whole.crop_imm(x, y, wide as u32, high as u32), paper.w, paper.h))
    };
    pictures.made(&what, size.0, size.1, make, window, cx)
}

impl Lying {
    /// The book as an element of the pile.
    pub fn show(&self, book: &Book, seen: Seen, cx: &App) -> Stateful<Div> {
        let Seen { c, tone, open, wide, loose: most, scrolled, art } = seen;
        let own = palette::own(self.book);
        // At night the open book lies in its own shadow, as on the shelf; by day it is a book like the others, with golden letters. So it is
        // in a light that does not come from it: a book keeps its colours in every theme.
        let shines = day() < 0.5 && prefs(cx).theme.light == Light::Book;
        let (ground, ink) = match open {
            true if shines => ([c.well, c.shelf.mix(c.well, 0.4)], c.title),
            true => (own.dim[palette::tone(book)], own.title),
            false => (own.dim[palette::tone(book)], own.name),
        };
        let shade = 0.55 * self.dark.at;
        let quiet = quieter(ink, ground).mix(c.room, shade * 0.8);
        let [top, foot] = ground.map(|colour| colour.mix(c.room, shade));
        let ink = ink.mix(c.room, shade * 0.8);
        let (high, out) = (self.high.at, self.out.at);
        // Where it lies by chance: always the same for the same book.
        let loose = (palette::hash(&book.id) % 6) as f32 * most / 5.;
        let width = wide - most * (1. - out);
        let (tall, broad) = (self.high.target >= TALL, wide >= BROAD);
        // The title keeps its size whatever time stands beside it.
        let usual = numbers::span(self.minutes);
        let time = numbers::span(self.told.unwrap_or(self.minutes));
        // Letters on cloth are light, by day too.
        let light = |colour: Hsla, share: f32| colour.mix(own.text, share).mix(c.room, shade);
        let time_ink = if self.told.is_some() { light(tone, 0.55) } else { ink };
        // Its share is that of the whole period: beside another time it would be a wrong one.
        let part = || self.told.is_none().then(|| words(Face::Sans, 600., 14., 18., numbers::share(self.share)).text_color(quiet));
        // On a broad book the time stands large at its other end, as far as it is thick enough.
        let size = if high >= 44. { 26. } else { 19. };
        let beside = match () {
            _ if broad => Face::Narrow.width(900., &usual, cx) * size + 82.,
            _ if tall => 12.,
            _ => 19. + Face::Sans.width(700., &usual, cx) * 14.,
        };
        let seen = strip_wide(high, broad);
        let has_art = art.is_some();
        // The cloth is laid over the strip of the cover along a slant, and light falls on its edge.
        let strip = art.map(|art| {
            let (right, left, size) = (seen, seen - SLANT * high, art_size(self.high.target, broad));
            let mut cloth = Drawing::new();
            cloth.fill(&format!("M{right} 0L{} 0L{} {high}L{left} {high}Z", right + 2., right + 2.), top);
            cloth.line(&format!("M{right} 0L{left} {high}"), 1.5, tone.mix(own.text, 0.2).opacity(0.75 - 0.45 * self.dark.at));
            let light = (0.68 + 0.32 * out).mix(1., 0.85 * day()).mix(0.25, self.dark.at);
            let picture =
                at((seen - size.0) / 2., (high - size.1) / 2.).w(px(size.0)).h(px(size.1)).child(img(art).size_full().opacity(light));
            at(END, 0.).w(px(seen)).h_full().overflow_hidden().child(picture).child(Rc::new(cloth).show())
        });
        // Under the title: the time of a book that has no room for it beside; on a broad one how far it is read.
        let under = match () {
            _ if broad && high >= 62. => Some(state(book, quiet)),
            // Without its share: a bare percent under a title is how far the book is read, and its thickness says the other thing.
            _ if tall && !broad => Some(words(Face::Sans, 700., 14., 18., time.clone()).text_color(time_ink)),
            _ => None,
        };
        let below = if under.is_some() { UNDER } else { 0. };
        // Where a block of lines of this height begins: beside the slant at the height of its first line.
        let begins = |block: f32| {
            let top = ((high - block - below) / 2.).max(0.);
            END + if has_art { seen - SLANT * top + CLEAR } else { 12. }
        };
        let rooms = |block: f32| width - begins(block) - beside;
        let (title, block) = title(book, rooms, high - below, broad, light(tone, 0.6), cx);
        let end = if broad {
            let number = words(Face::Narrow, 900., size, size + 4., time).text_color(time_ink);
            Some(div().flex().items_center().gap(px(12.)).child(number).child(div().w(px(38.)).text_right().children(part())))
        } else {
            (!tall).then(|| words(Face::Sans, 700., 14., 18., time).text_color(time_ink))
        };
        at(loose * (1. - out), self.top.at - scrolled)
            .id(("lying", self.book))
            .w(px(width))
            .h(px(high))
            .opacity(self.there.at)
            .cursor_pointer()
            .overflow_hidden()
            .bg(linear_gradient(90., linear_color_stop(top, 0.25), linear_color_stop(foot, 1.)))
            .rounded(px(2.))
            .child(at(0., 0.).w(px(END)).h_full().bg(tone.mix(c.room, shade)))
            .children(strip)
            .child(
                at(begins(block), 0.)
                    .w(px(rooms(block).max(0.)))
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .text_color(ink)
                    .child(title)
                    .children(under.map(|under| under.mt(px(UNDER - 18.)))),
            )
            .children(end.map(|end| {
                let right = if broad { 14. } else { 11. };
                div().absolute().right(px(right)).top_0().h_full().flex().items_center().whitespace_nowrap().child(end)
            }))
    }
}

/// Height of a line under the title with the air over it.
const UNDER: f32 = 24.;

/// How far a book is read, and its stars.
fn state(book: &Book, ink: Hsla) -> Div {
    let stars = (book.stars > 0).then(|| {
        let star = icon_on(24., STAR, 13., 1.4, ink, true);
        div().flex().items_center().gap(px(3.)).child(words(Face::Sans, 700., 14., 18., book.stars.to_string())).child(star)
    });
    // A bare percent would look like the share of the time at the other end.
    let said = match book.state {
        State::Reading => fill("stats.finished.part", &[("percent", &state_words(book))]),
        _ => sentence(&state_words(book)),
    };
    let said = words(Face::Sans, 600., 14., 18., said).whitespace_nowrap();
    div().flex().gap(px(10.)).text_color(ink).child(said).children(stars)
}

/// Size, height of a line, number of lines.
type Step = (f32, f32, usize);

/// The lines of a title in so many parts, the longest one as short as possible; no line shall end with a short word.
fn broken(title: &str, lines: usize, cx: &App) -> Option<(Vec<String>, f32)> {
    let all: Vec<&str> = title.split_whitespace().collect();
    let wide = |line: &str| Face::Serif.width(500., line, cx);
    if lines == 1 {
        return Some((vec![all.join(" ")], wide(title)));
    }
    let halves = (1..all.len()).map(|cut| {
        let (first, second) = (all[..cut].join(" "), all[cut..].join(" "));
        let most = wide(&first).max(wide(&second));
        let ends_short = all[cut - 1].chars().count() <= 3;
        (most * if ends_short { 1.15 } else { 1. }, most, vec![first, second])
    });
    halves.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, most, lines)| (lines, most))
}

/// The largest title that a book of this thickness has room for, with the number of the volume before it, and the height of its lines;
/// what is too long even in the smallest type ends with dots. `rooms`: how wide a block of this height may be.
fn title(book: &Book, rooms: impl Fn(f32) -> f32, high: f32, broad: bool, light: Hsla, cx: &App) -> (Div, f32) {
    const STEPS: [Step; 17] = [
        (44., 48., 1),
        (40., 43., 2),
        (36., 41., 1),
        (33., 36., 2),
        (32., 36., 1),
        (29., 32., 2),
        (28., 32., 1),
        (25., 28., 2),
        (24., 28., 1),
        (21., 23., 2),
        (20., 24., 1),
        (18., 20., 2),
        (17.5, 22., 1),
        (16., 17.5, 2),
        (15.5, 20., 1),
        (14.5, 16., 2),
        (14.5, 19., 1),
    ];
    // Letters of this size are for a book as broad as the page.
    const USUAL: f32 = 28.;
    let number = book.series.as_ref().and(book.number).map(numbers::decimal);
    let place = number.as_ref().map_or(0., |number| Face::Narrow.width(900., number, cx) * 1.25 + 0.42);
    let row = |size: f32, line: f32, words: Div| {
        let number = number.clone().map(|number| {
            let figure = div().typeface(Face::Narrow, 900., size * 1.25, line).child(number);
            figure.flex_none().mr(px(size * 0.42)).text_color(light)
        });
        div().flex().items_center().children(number).child(words)
    };
    let fits = |&&(size, line, lines): &&Step| (broad || size <= USUAL) && lines as f32 * line + if size > 24. { 14. } else { 4. } <= high;
    // On a broad book one line looks better than two, unless it gets much smaller.
    let worth = |&&(size, _, lines): &&Step| if broad && lines == 1 { size * 1.25 } else { size };
    let found = STEPS.iter().filter(fits).filter_map(|step| {
        let &(size, line, lines) = step;
        let (text, most) = broken(&book.short, lines, cx)?;
        ((most + place) * size <= rooms(lines as f32 * line)).then_some((step, text))
    });
    // Of two that are worth the same the first one.
    let found = found.reduce(|best, other| if worth(&other.0) > worth(&best.0) { other } else { best });
    if let Some((&(size, line, lines), text)) = found {
        let text = text.into_iter().map(|line| div().whitespace_nowrap().child(line));
        return (row(size, line, div().typeface(Face::Serif, 500., size, line).children(text)), lines as f32 * line);
    }
    let (size, line) = (15.5, 20.);
    (row(size, line, words(Face::Serif, 500., size, line, book.short.clone()).flex_1().min_w_0().truncate()), line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_is_as_thick_as_its_time() {
        // Three volumes in a large room: the longest one is as thick as a book can be, the others keep their proportion.
        let pile = thickness(&[8., 8., 18.].map(|hours| hours * 3600.), 640., false);
        assert!((pile[2] - THICKEST).abs() < 0.01 && (pile[0] - THICKEST * 8. / 18.).abs() < 0.01, "{pile:?}");
        // Many of them share all of the room, and the thinnest has room for its title.
        let pile = thickness(&[3.7, 10.3, 10.7, 14.3, 18.9, 20.7, 20.8, 21.3].map(|hours| hours * 3600.), 626., false);
        assert!((pile.iter().sum::<f32>() - 626.).abs() < 0.1 && pile[0] == THICK.0, "{pile:?}");
        assert_eq!((thickness(&[60.], 600., false), thickness(&[], 600., false).len()), (vec![ALONE], 0));
        // Alone on the page three books fill more of it.
        let lonely = thickness(&[0.8, 15., 23.].map(|hours| hours * 3600.), 640., true);
        assert!(lonely[2] > 300. && lonely[2] <= LONELY && lonely.iter().sum::<f32>() > 550., "{lonely:?}");
    }

    #[test]
    fn small_words_on_a_book_are_read_easily() {
        let (ink, dark): (Hsla, [u32; 2]) = (rgb(0xE8C9D6).into(), [0x6B2A4C, 0x471A33]);
        let ground = dark.map(|colour| Hsla::from(rgb(colour)));
        let quiet = quieter(ink, ground);
        assert!(quiet != ink && ground.iter().all(|ground| palette::contrast(quiet, *ground) >= 4.5));
        // Where even the ink is hardly enough nothing is taken from it.
        assert_eq!(quieter(ink, [ink.mix(ground[0], 0.5); 2]), ink);
    }
}
