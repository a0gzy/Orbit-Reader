//! The pages of the open book under the hand: the wheel turns them, the mouse pulls them along, a press on them tells the screen what lies
//! there. And words are marked, without coming into the way of the hand that pulls: with a double press, or with a press that lies still for
//! a moment; from there on the mouse takes word after word. Beside the text it waits a moment, and the page turns under it.
use crate::{
    reader::{Page, PageSize, Reader, Wheel},
    ui::prelude::*,
};
use std::{
    cell::RefCell,
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

/// Where the pages of a spread stand in the window, in design units.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Stand {
    /// Corner of the text of the left page.
    pub left: f32,
    pub top: f32,
    /// From there to the text of the right page.
    pub step: f32,
}

/// What was pressed and let go again without being pulled, or what is marked.
#[derive(Clone, Debug, PartialEq)]
pub enum Touched {
    /// A picture of the book, by the name of its file: `Reader::picture` gives it larger.
    Picture(SharedString),
    /// A character of the chapter: `Reader::auto_from` moves the light there.
    Text(usize),
    /// The margin beside the pages, on the left or on the right: to turn them.
    Margin { right: bool },
    /// Paper without anything.
    Paper,
    /// Characters of the chapter from the first marked word to the last one; `done` when the button is released. `twice`: it began with
    /// the second press of two, and what the first one did was not meant.
    Marks { chars: Range<usize>, twice: bool, done: bool },
}

/// A way that is more than a click.
const PULLS: f32 = 6.;
/// Pixels of a touch pad that count as a line of the wheel.
const LINE: f32 = 20.;
/// Two presses in this time and this near to each other are one double press; one that lies still for so long marks.
const TWICE: Duration = Duration::from_millis(420);
const NEAR: f32 = 8.;
const LIES: Duration = Duration::from_millis(450);
/// So far beside the text, where the arrow stands, and so long somebody who marks words wants the next page, and then the one after it. The hand
/// that only goes a little past the end of a line does not.
const BESIDE: f32 = 48.;
const TURNS: [Duration; 2] = [Duration::from_millis(550), Duration::from_millis(900)];

/// The first word, which stays marked wherever the mouse goes, and what is marked now.
struct Marking {
    word: Range<usize>,
    chars: Range<usize>,
    twice: bool,
}

#[derive(Default)]
struct State {
    wheel: Wheel,
    /// Where the mouse was pressed, and whether it pulls the page since then.
    pressed: Option<(f32, f32)>,
    pulls: bool,
    /// When and where the press before was, and how many there were.
    last: Option<(Instant, (f32, f32))>,
    presses: u64,
    marking: Option<Marking>,
    /// Where the mouse is with them, and to which side of the text it waits for another page.
    at: (f32, f32),
    waits: Option<bool>,
    waited: u64,
}

impl State {
    fn is_second(&self, at: (f32, f32)) -> bool {
        self.last.is_some_and(|(then, there)| since(then) < TWICE && (there.0 - at.0).hypot(there.1 - at.1) < NEAR)
    }
}

/// Lives in the view of the reader, cheap to clone.
#[derive(Clone, Default)]
pub struct Hand(Rc<RefCell<State>>);

impl Hand {
    /// An invisible area over the whole of its parent, which begins at the corner of the window. Put it under the pages, their
    /// text takes no mouse, and under everything that can be pressed.
    pub fn area<F>(&self, reader: &Entity<Reader>, stand: Stand, touch: F) -> impl IntoElement + use<F>
    where
        F: Fn(Touched, &mut Window, &mut App) + 'static,
    {
        let (wheel, hand, touch) = (self.0.clone(), self.0.clone(), Rc::new(touch));
        let (turned, reader) = (reader.clone(), reader.clone());
        div()
            .id("pages")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_scroll(move |event, _, cx| {
                if wheel.borrow().marking.is_some() {
                    return;
                }
                let (lines, precise) = match event.delta {
                    ScrollDelta::Lines(lines) => (lines.x + lines.y, false),
                    ScrollDelta::Pixels(way) => (f32::from(way.x + way.y) / LINE, true),
                };
                let way = wheel.borrow_mut().wheel.step(lines, precise, now());
                turned.update(cx, |reader, cx| match way {
                    0 => false,
                    1.. => reader.next(cx),
                    _ => reader.prev(cx),
                });
            })
            .child(
                scrub("hand", move |s, window, cx| {
                    let mut state = hand.borrow_mut();
                    // Nobody is called while the state is held: whoever is told may draw this area again.
                    let told = match s.phase {
                        Phase::Down => {
                            // The light of the automatic reading takes both presses for itself.
                            let twice = state.is_second((s.x, s.y)) && reader.read(cx).auto().is_none();
                            (state.pressed, state.pulls, state.marking) = (Some((s.x, s.y)), false, None);
                            (state.last, state.presses) = (Some((now(), (s.x, s.y))), state.presses + 1);
                            if twice {
                                begin(&mut state, reader.read(cx), stand, (s.x, s.y), true)
                            } else {
                                wait(&hand, &reader, stand, &touch, state.presses, window, cx);
                                None
                            }
                        }
                        Phase::Move if state.marking.is_some() => {
                            state.at = (s.x, s.y);
                            let waits = side(reader.read(cx).size(), stand, state.at);
                            if std::mem::replace(&mut state.waits, waits) != waits {
                                state.waited += 1;
                                if let Some(forward) = waits {
                                    turn_on(&hand, &reader, stand, &touch, (forward, state.waited), window, cx);
                                }
                            }
                            go_on(&mut state, reader.read(cx), stand, (s.x, s.y))
                        }
                        Phase::Move => {
                            let Some((x, _)) = state.pressed else { return };
                            state.pulls |= (s.x - x).abs() > PULLS;
                            if state.pulls {
                                reader.update(cx, |reader, cx| reader.pull((s.x - x) / stand.step.max(1.), cx));
                            }
                            None
                        }
                        Phase::Up => {
                            (state.pressed, state.waits) = (None, None);
                            if let Some(Marking { chars, twice, .. }) = state.marking.take() {
                                Some(Touched::Marks { chars, twice, done: true })
                            } else if state.pulls {
                                reader.update(cx, |reader, cx| reader.let_go(cx));
                                None
                            } else {
                                Some(lies_at(reader.read(cx), stand, s))
                            }
                        }
                        Phase::Hover | Phase::Leave => None,
                    };
                    drop(state);
                    told.into_iter().for_each(|told| touch(told, window, cx));
                })
                .cursor(CursorStyle::Arrow),
            )
    }
}

/// A press that lies still for a moment marks the word under it.
fn wait<F>(hand: &Rc<RefCell<State>>, reader: &Entity<Reader>, stand: Stand, touch: &Rc<F>, press: u64, window: &mut Window, cx: &mut App)
where
    F: Fn(Touched, &mut Window, &mut App) + 'static,
{
    let (hand, reader, touch) = (hand.clone(), reader.clone(), touch.clone());
    let waiting = window.spawn(cx, async move |cx| {
        rest(LIES, cx).await;
        let _ = cx.update(|window, cx| {
            let told = {
                let mut state = hand.borrow_mut();
                let Some(at) = state.pressed.filter(|_| state.presses == press && !state.pulls && state.marking.is_none()) else { return };
                begin(&mut state, reader.read(cx), stand, at, false)
            };
            told.into_iter().for_each(|told| touch(told, window, cx));
        });
    });
    waiting.detach();
}

/// To which side a mouse with marked words has left the text: behind its end, or before its beginning.
fn side(size: PageSize, stand: Stand, (x, y): (f32, f32)) -> Option<bool> {
    let right = stand.left + stand.step * (size.columns - 1) as f32 + size.width;
    let (last, first) = (x > right - size.width, x < stand.left + size.width);
    let forward = x > right + BESIDE || last && y > stand.top + size.height + BESIDE;
    let back = x < stand.left - BESIDE || first && y < stand.top - BESIDE;
    (forward || back).then_some(forward)
}

/// Somebody marks words and waits beside the text: the page turns, and the words go on to it. Only within a chapter.
fn turn_on<F>(
    hand: &Rc<RefCell<State>>,
    reader: &Entity<Reader>,
    stand: Stand,
    touch: &Rc<F>,
    (forward, waited): (bool, u64),
    window: &mut Window,
    cx: &mut App,
) where
    F: Fn(Touched, &mut Window, &mut App) + 'static,
{
    let (hand, reader, touch) = (hand.clone(), reader.clone(), touch.clone());
    let turning = window.spawn(cx, async move |cx| {
        let mut time = TURNS[0];
        loop {
            rest(time, cx).await;
            time = TURNS[1];
            let turned = cx.update(|window, cx| {
                let waits = |state: &State| state.marking.is_some() && state.waits == Some(forward) && state.waited == waited;
                if !waits(&hand.borrow()) || !reader.read(cx).goes_on(forward) {
                    return false;
                }
                reader.update(cx, |reader, cx| if forward { reader.next(cx) } else { reader.prev(cx) });
                let told = {
                    let mut state = hand.borrow_mut();
                    let at = state.at;
                    go_on(&mut state, reader.read(cx), stand, at)
                };
                told.into_iter().for_each(|told| touch(told, window, cx));
                true
            });
            if !turned.unwrap_or(false) {
                return;
            }
        }
    });
    turning.detach();
}

/// The word under a point, if there is text: from there on words are marked.
fn begin(state: &mut State, reader: &Reader, stand: Stand, (x, y): (f32, f32), twice: bool) -> Option<Touched> {
    let spread = reader.spread()?;
    let mut pages = spread.pages.iter().enumerate();
    let word = pages.find_map(|(n, page)| {
        let (x, y) = (x - stand.left - stand.step * n as f32, y - stand.top);
        let offset = page.hit(x, y).filter(|_| page.picture(x, y).is_none())?;
        Some(page.word_near(offset)).filter(|word| !word.is_empty())
    })?;
    state.marking = Some(Marking { word: word.clone(), chars: word.clone(), twice });
    Some(Touched::Marks { chars: word, twice, done: false })
}

/// The mouse has gone on with marked words: from the first one to that under it, forwards or backwards.
fn go_on(state: &mut State, reader: &Reader, stand: Stand, (x, y): (f32, f32)) -> Option<Touched> {
    let marking = state.marking.as_mut()?;
    let (page, x, y) = page_at(&reader.spread()?.pages, stand, reader.size().width, x, y)?;
    let chars = joined(&marking.word, page.word_near(page.nearest_to(x, y)));
    if chars == marking.chars {
        return None;
    }
    marking.chars = chars.clone();
    Some(Touched::Marks { chars, twice: marking.twice, done: false })
}

/// From the beginning of the first of two words to the end of the last one.
fn joined(a: &Range<usize>, b: Range<usize>) -> Range<usize> {
    a.start.min(b.start)..a.end.max(b.end)
}

/// The page that is nearest to a point, and the point from the corner of its text.
fn page_at(pages: &[Rc<Page>], stand: Stand, width: f32, x: f32, y: f32) -> Option<(Rc<Page>, f32, f32)> {
    let middle = stand.left + (stand.step + width) / 2.;
    let n = if pages.len() > 1 && x > middle { 1 } else { 0 };
    pages.get(n).map(|page| (page.clone(), x - stand.left - stand.step * n as f32, y - stand.top))
}

/// What lies on the pages at a point.
fn lies_at(reader: &Reader, stand: Stand, at: Scrub) -> Touched {
    let (spread, page) = (reader.spread(), reader.size());
    let pages = spread.iter().flat_map(|spread| spread.pages.iter().enumerate());
    let found = pages.map(|(n, page)| (page, at.x - stand.left - stand.step * n as f32, at.y - stand.top)).find_map(|(page, x, y)| {
        let picture = page.picture(x, y).map(|(file, _)| Touched::Picture(file.to_owned().into()));
        picture.or_else(|| page.hit(x, y).map(Touched::Text))
    });
    // The right page may be missing: its place is no margin.
    let right = stand.left + stand.step * (page.columns - 1) as f32 + page.width;
    let beside = (stand.top..stand.top + page.height).contains(&at.y) && !(stand.left..right).contains(&at.x);
    found.unwrap_or(if beside { Touched::Margin { right: at.x >= right } } else { Touched::Paper })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_press_is_soon_and_near() {
        let press = |ms: u64, at: (f32, f32)| State { last: Some((now() - Duration::from_millis(ms), at)), ..State::default() };
        assert!(press(200, (300., 300.)).is_second((303., 298.)) && !State::default().is_second((0., 0.)));
        assert!(!press(200, (300., 300.)).is_second((330., 300.)) && !press(900, (300., 300.)).is_second((300., 300.)));
    }

    #[test]
    fn marked_words_wait_for_a_page_beside_the_text() {
        let (stand, two) = (Stand { left: 160., top: 110., step: 620. }, PageSize { width: 502., height: 594., columns: 2 });
        let side = |x: f32, y: f32| side(two, stand, (x, y));
        // Between the pages, a little past the end of a line, under the left page: the words of these pages are meant.
        assert_eq!(
            [(300., 400.), (720., 400.), (1310., 400.), (130., 400.), (300., 780.), (900., 80.)].map(|(x, y)| side(x, y)),
            [None; 6]
        );
        // At the arrows, under the last page and above the first one.
        assert_eq!([(1340., 400.), (1000., 760.)].map(|(x, y)| side(x, y)), [Some(true); 2]);
        assert_eq!([(100., 400.), (300., 50.)].map(|(x, y)| side(x, y)), [Some(false); 2]);
        // One page is the first and the last.
        let one = |y: f32| super::side(PageSize { columns: 1, ..two }, stand, (300., y));
        assert_eq!((one(760.), one(50.), one(400.)), (Some(true), Some(false), None));
    }

    #[test]
    fn marked_words_go_both_ways_from_the_first() {
        assert_eq!((joined(&(20..26), 40..44), joined(&(20..26), 3..9), joined(&(20..26), 20..26)), (20..44, 3..26, 20..26));
    }
}
