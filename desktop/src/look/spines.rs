//! Sizes and titles of the spines on the shelf, for any book: the rules of the sketch (`rules.js`). All numbers are design units.
use super::palette::hash;
use crate::{
    disk,
    model::{Book, State},
    ui::{Face, numbers},
};
use gpui::App;
use std::{cell::RefCell, collections::HashMap, ops::Range, sync::Arc};

/// The faces of titles on spines. The narrow one comes first: it takes every title.
const FACES: [Face; 3] = [Face::Narrow, Face::Contrast, Face::Wide];
/// All of them have one heavy weight.
pub const HEAVY: f32 = 900.;

/// Lines of a title and the width of the widest at size 1.
struct Wrapped {
    lines: Vec<String>,
    em: f32,
}

/// A longer title is cut at a word: a spine has no room for more, and nobody reads it there.
const LETTERS: usize = 120;

/// The words of a title. Every way to break it is tried, so what is asked again and again is reckoned once.
struct Words<'a> {
    list: Vec<&'a str>,
    letters: Vec<usize>,
    /// Where each word begins in one long line at size 1, and where one after the last would begin.
    from: Vec<f32>,
    space: f32,
    /// There was more.
    cut: bool,
}

impl<'a> Words<'a> {
    fn of(title: &'a str, width: &dyn Fn(&str) -> f32) -> Self {
        let mut this = Self { list: Vec::new(), letters: Vec::new(), from: vec![0.], space: width(" "), cut: false };
        let mut all = 0;
        for word in title.split_whitespace() {
            let letters = word.chars().count();
            all += letters + 1;
            if all > LETTERS + 1 && !this.list.is_empty() {
                this.cut = true;
                break;
            }
            this.from.push(this.from[this.list.len()] + width(word) + this.space);
            this.list.push(word);
            this.letters.push(letters);
        }
        this
    }

    fn width(&self, line: &Range<usize>) -> f32 {
        self.from[line.end] - self.from[line.start] - self.space
    }

    /// Breaks the title into `count` lines, the widest as narrow as possible; ending a line with a short word costs.
    fn wrap(&self, count: usize) -> Option<Wrapped> {
        // Ways that differ by less than the rounding are the same: the first of them is taken.
        const SAME: f32 = 1e-4;
        let all = self.list.len();
        if count == 0 || all < count {
            return None;
        }
        let mut best: Option<(f32, f32, Vec<usize>)> = None;
        // Where the lines end. The last one always ends with the title.
        let mut ends: Vec<usize> = (1..count).chain([all]).collect();
        loop {
            let line = |i: usize| if i == 0 { 0 } else { ends[i - 1] }..ends[i];
            // A small word does not stand alone among others.
            let alone = count > 1 && (0..count).any(|i| line(i).len() == 1 && self.letters[line(i).start] <= 2);
            if !alone {
                let em = (0..count).map(|i| self.width(&line(i))).fold(0., f32::max);
                let cost = em * 1.12_f32.powi(ends[..count - 1].iter().filter(|&&end| self.letters[end - 1] <= 3).count() as i32);
                if best.as_ref().is_none_or(|(least, ..)| cost < least - SAME) {
                    best = Some((cost, em, ends.clone()));
                }
            }
            // The next way: the last end that can still go on does, and those after it follow it closely.
            let Some(i) = (0..count - 1).rev().find(|&i| ends[i] + count - 1 - i < all) else { break };
            ends[i] += 1;
            for k in i + 1..count - 1 {
                ends[k] = ends[k - 1] + 1;
            }
        }
        let (_, em, ends) = best?;
        let mut from = 0;
        let mut lines: Vec<String> = ends.into_iter().map(|end| self.list[std::mem::replace(&mut from, end)..end].join(" ")).collect();
        if let Some(last) = lines.last_mut().filter(|_| self.cut) {
            last.push('\u{2026}');
        }
        Some(Wrapped { lines, em })
    }
}

/// One spine as it stands on the shelf.
#[derive(Clone, Debug, PartialEq)]
pub struct Spine {
    pub face: Face,
    pub w: f32,
    pub h: f32,
    /// Height of the strip of the cover, and how much its lower edge rises; it goes down to the right when it `falls`.
    pub strip: f32,
    pub cut: f32,
    pub falls: bool,
    /// Where the turned title starts, its size, its lines with the places of their baselines.
    pub foot: f32,
    pub size: f32,
    pub lines: Vec<(String, f32)>,
    /// The number in the series and its size.
    pub number: Option<(String, f32)>,
}

/// Foil on the slanted edge, between the picture and the cloth.
pub const FOIL: f32 = 1.5;

impl Spine {
    /// Heights of the slanted edge at the left and at the right side.
    pub fn seam(&self) -> (f32, f32) {
        if self.falls { (self.strip - self.cut, self.strip) } else { (self.strip, self.strip - self.cut) }
    }

    /// Width of the cover that is pulled out with it.
    pub fn cover(&self) -> f32 {
        (self.h / 1.5).round()
    }
}

/// A thick book has a wide spine.
fn width_of(words: f32) -> f32 {
    (31. + 2.8 * (words / 1000.).sqrt()).clamp(52., 88.).round()
}

/// How much wider and higher than in the sketch the spines are, in a window that is larger.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Form {
    pub wide: f32,
    pub high: f32,
}

/// The width of a book of unknown length, when nothing is known of its series either.
const UNKNOWN: f32 = 64.;

fn height_of(book: &Book) -> f32 {
    304. + (hash(book.series.as_ref().unwrap_or(&book.title)) % 4 * 10 + hash(&book.title) % 3 * 8) as f32
}

/// A small number stands under the title, as in the sketch. In a long series the number is what one looks for: it is large there.
const SMALL: f32 = 28.;
const LARGE: f32 = 50.;
/// From so many volumes on a series is long.
const MANY: usize = 5;
/// The number stands this high over the floor.
pub const STAND: f32 = 14.;

/// Capital letters with a sign over them, short I and Yo, are this much higher than others.
const MARKED: [char; 2] = ['\u{419}', '\u{401}'];
const CROWN: f32 = 0.2;

/// Room over the capitals of a line, for a size of 1.
pub fn crown(line: Option<&str>) -> f32 {
    if line.is_some_and(|line| line.contains(MARKED)) { CROWN } else { 0. }
}

struct Room {
    w: f32,
    h: f32,
    number: Option<(String, f32)>,
}

/// No title is set smaller than this: one that would be is cut.
const LEAST: f32 = 8.;

fn fit(book: &Book, face: Face, room: &Room, share: f32, wrapped: &[Wrapped], cx: &App) -> Spine {
    let (w, h) = (room.w, room.h);
    let strip = (w * 1.5).min(h * share).round();
    // Over the number stays as much as under a small one.
    let foot = h - room.number.as_ref().map_or(16., |(_, size)| STAND + 11.5 + Face::Narrow.cap() * size);
    let length = foot - strip - 12.;
    let mut best: Option<(f32, &Wrapped)> = None;
    for (more, wrapped) in wrapped.iter().enumerate() {
        let high = face.cap() * 1.25 + crown(wrapped.lines.first().map(String::as_str)) + more as f32 * 0.94;
        let size = (length * 0.985 / wrapped.em).min((w - 13.) / high).min(56.);
        if best.as_ref().is_none_or(|(b, _)| size > b * 1.08) {
            best = Some((size, wrapped));
        }
    }
    let (size, mut lines) = best.map_or((22., Vec::new()), |(size, wrapped)| ((size * 2.).floor() / 2., wrapped.lines.clone()));
    if size < LEAST {
        lines.iter_mut().for_each(|line| *line = cut(line, length * 0.985 / LEAST, &|text| face.width(HEAVY, text, cx)));
    }
    let size = size.max(LEAST);
    let step = size * 0.94;
    let block = face.cap() * size + lines.len().saturating_sub(1) as f32 * step;
    let crown = crown(lines.first().map(String::as_str)) * size;
    let first = (w - block + crown) / 2. + face.cap() * size - size * 0.055;
    Spine {
        face,
        w,
        h,
        strip,
        cut: (w * 0.3).round(),
        falls: hash(book.series.as_ref().unwrap_or(&book.author)) % 2 == 1,
        foot,
        size,
        lines: lines.into_iter().enumerate().map(|(i, line)| (line, first + i as f32 * step)).collect(),
        number: room.number.clone(),
    }
}

/// A line that is not longer than this, with dots at its end when there was more.
fn cut(line: &str, most: f32, width: &dyn Fn(&str) -> f32) -> String {
    if width(line) <= most {
        return line.to_owned();
    }
    let mut cut = line.trim_end_matches('\u{2026}').to_owned();
    while cut.pop().is_some() && width(&cut) + width("\u{2026}") > most {}
    format!("{}\u{2026}", cut.trim_end())
}

/// The strip takes 36 % of the height, 24 % when the title would be smaller than 24.
fn layout(book: &Book, face: Face, room: &Room, cx: &App) -> Spine {
    let words = Words::of(&book.short, &|text| face.width(HEAVY, text, cx));
    let wrapped: Vec<Wrapped> = (1..=3).map_while(|count| words.wrap(count)).collect();
    let wide = fit(book, face, room, 0.36, &wrapped, cx);
    if wide.size >= 24. { wide } else { fit(book, face, room, 0.24, &wrapped, cx) }
}

/// Spines by everything they depend on.
type Made = HashMap<u64, Arc<Spine>>;

thread_local! {
    /// Those of the last shelf: when one book changes the others are not laid out again.
    static MADE: RefCell<Made> = RefCell::default();
}

/// The spine of a book in this face, as it was made before or anew.
fn spine(book: &Book, face: Face, room: &Room, made: &mut Made, cx: &App) -> Arc<Spine> {
    let number = room.number.as_ref().map(|(text, size)| (text.as_str(), size.to_bits()));
    // Whether its edge falls hangs on the name of the series or of the author.
    let name = book.series.as_ref().unwrap_or(&book.author);
    let what = disk::name(&(book.short.as_ref(), face, name.as_ref(), room.w.to_bits(), room.h.to_bits(), number));
    let make = || MADE.with_borrow(|before| before.get(&what).cloned()).unwrap_or_else(|| Arc::new(layout(book, face, room, cx)));
    made.entry(what).or_insert_with(make).clone()
}

/// Width of every spine as in the sketch; 0 for a book that is on no shelf.
fn widths(books: &[Book]) -> Vec<f32> {
    let mut series: HashMap<&str, (f32, f32)> = HashMap::new();
    for book in books.iter().filter(|book| book.words > 0) {
        let sum = series.entry(book.series.as_ref().map_or("", |series| series)).or_default();
        *sum = (sum.0 + width_of(book.words as f32), sum.1 + 1.);
    }
    let width = |book: &Book| match book.state {
        State::Gone => 0.,
        _ if book.words > 0 => width_of(book.words as f32),
        // Nobody knows how long a book in Dropbox is: it takes the mean of its series.
        _ => book.series.as_ref().and_then(|name| series.get(name.as_ref())).map_or(UNKNOWN, |(sum, count)| (sum / count).round()),
    };
    books.iter().map(width).collect()
}

/// How wide the spines may be in a shelf of this width: the whole shelf shall fit, also with one book pulled out. One series alone
/// stands close together at the left; it fills more of a wide shelf, and gives way a little when a book is pulled out.
pub fn wide(books: &[Book], room: f32) -> f32 {
    const PULLED: f32 = 290.;
    let widths = widths(books);
    let (sum, count) = (widths.iter().sum::<f32>(), widths.iter().filter(|w| **w > 0.).count() as f32);
    let alone = books.first().is_some_and(|first| first.series.is_some() && books.iter().all(|book| book.series == first.series));
    let room = if alone { (room - PULLED).max(room * 0.87) } else { room - PULLED };
    let share = (room - 5. * count) / sum.max(1.);
    // In steps: not every pixel of the window makes new spines.
    ((share * 20.).floor() / 20.).clamp(1., if alone { 1.4 } else { 1.25 })
}

/// The spines of a shelf. One face for a series (or an author) by its name; a face that sets a title too small gives way, the
/// narrow one never does.
pub fn all(books: &[Book], form: Form, cx: &App) -> Vec<Arc<Spine>> {
    let widths = widths(books);
    let key = |book: &Book| book.series.clone().unwrap_or_else(|| book.author.clone());
    let mut groups: HashMap<_, Vec<usize>> = HashMap::new();
    for (i, book) in books.iter().enumerate().filter(|(_, book)| book.state != State::Gone) {
        groups.entry(key(book)).or_default().push(i);
    }
    let (mut out, mut made) = (Vec::with_capacity(books.len()), Made::new());
    let mut rooms: Vec<Option<(Face, Room)>> = books.iter().map(|_| None).collect();
    for (name, list) in groups {
        let long = list.iter().filter(|&&i| books[i].number.is_some() && books[i].series.is_some()).count() >= MANY;
        let room = |i: usize| {
            let book = &books[i];
            let w = (widths[i] * form.wide).round();
            let number = book.series.as_ref().and(book.number).map(|number| {
                let text = numbers::decimal(number).to_string();
                let most = (w - 14.) / Face::Narrow.width(HEAVY, &text, cx).max(0.1);
                (text, if long { LARGE.min(most) } else { SMALL.min(most) })
            });
            Room { w, h: (height_of(book) * form.high).round(), number }
        };
        let first = hash(&name) % 3;
        let mut fits =
            |&face: &usize| face == 0 || list.iter().all(|&i| spine(&books[i], FACES[face], &room(i), &mut made, cx).size >= 22.);
        let face = [first, (first + 1) % 3, (first + 2) % 3].into_iter().find(&mut fits).unwrap_or(0);
        list.iter().for_each(|&i| rooms[i] = Some((FACES[face], room(i))));
    }
    for (book, room) in books.iter().zip(rooms) {
        let (face, room) = room.unwrap_or((Face::Narrow, Room { w: UNKNOWN, h: height_of(book), number: None }));
        out.push(spine(book, face, &room, &mut made, cx));
    }
    MADE.set(made);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    fn wrap(title: &str, count: usize) -> Option<Wrapped> {
        Words::of(title, &|text| text.chars().count() as f32).wrap(count)
    }

    #[test]
    fn titles_break_where_they_are_narrowest() {
        let lines = |title: &str, count: usize| wrap(title, count).map(|wrapped| wrapped.lines).unwrap_or_default();
        assert_eq!(lines("aaa bbb ccc ddd", 2), ["aaa bbb", "ccc ddd"]);
        assert_eq!(lines("aaa bbb ccc ddd eee fff", 3), ["aaa bbb", "ccc ddd", "eee fff"]);
        assert_eq!(lines("aaa bbbbbbbb ccc", 3), ["aaa", "bbbbbbbb", "ccc"]);
        // A line does not end with a short word when there is another way.
        assert_eq!(lines("letters on a table", 2), ["letters", "on a table"]);
        assert!(wrap("one", 2).is_none() && wrap("", 1).is_none() && wrap("a b", 2).is_none());
        assert_eq!((wrap("one two", 1).unwrap().em, wrap("one two", 2).unwrap().em), (7., 3.));
    }

    #[test]
    fn endless_titles_are_cut() {
        let long = "letters ".repeat(40);
        let lines = wrap(&long, 3).unwrap().lines;
        assert!(lines[2].ends_with('\u{2026}') && lines.iter().map(|line| line.chars().count()).sum::<usize>() <= LETTERS + 1, "{lines:?}");
        assert!(!wrap(&"letters ".repeat(15), 3).unwrap().lines[2].ends_with('\u{2026}'));
        // One word as long as a line of a letter: there is no place to break it.
        let width = |text: &str| text.chars().count() as f32;
        assert_eq!(
            (cut("letters_on_a_table", 9., &width), cut("letters", 7., &width)),
            ("letters_\u{2026}".to_owned(), "letters".to_owned())
        );
    }

    /// Every page that is turned in a new book asks for all spines: also a thousand long titles may not hold the window.
    #[test]
    fn a_thousand_long_titles_take_no_time() {
        crate::samples::headless(async |cx| {
            cx.update(|cx| {
                let title = |n: usize| format!("{n} {}", "word another longer ".repeat(13));
                let mut books: Vec<Book> =
                    (0..1000).map(|n| Book { short: title(n).into(), words: 50_000, state: State::Unread, ..Book::default() }).collect();
                let form = Form { wide: 1., high: 1. };
                let begun = std::time::Instant::now();
                let first = all(&books, form, cx);
                let whole = begun.elapsed();
                books[7].short = "Another".into();
                let begun = std::time::Instant::now();
                let second = all(&books, form, cx);
                let again = begun.elapsed();
                let kept = first.iter().zip(&second).filter(|(a, b)| Arc::ptr_eq(a, b)).count();
                crate::samples::check!(kept == 999 && second[7].lines[0].0 == "Another", "{kept} are the same");
                // A long way over what it takes: other helpers build at the same time.
                crate::samples::check!(whole.as_millis() < 1000 && again.as_millis() < 300, "{whole:?}, then {again:?}");
                println!("a thousand titles of 40 words: {whole:?}, one of them changed: {again:?}");
                Ok(())
            })
        });
    }

    #[test]
    fn long_books_are_thick() {
        assert_eq!((width_of(0.), width_of(58_000.), width_of(150_000.), width_of(3e6)), (52., 52., 65., 88.));
    }
}
