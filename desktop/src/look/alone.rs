//! The page alone. While somebody reads there is nothing on the screen but the page, not even the arrow of the mouse. When everything else
//! goes and what brings it back stands here; how it goes is the affair of the screen (`PageAlone::go`).
//!
//! | The bars go | They come back |
//! |---|---|
//! | after some seconds without the mouse | with the mouse going down to them, or up to the edge of the window |
//! | with the second page turned by key, wheel or margin | with Escape, and with everything that opens |
//! | with a press on the page | with a press on the page |
//! | a moment after the light of the automatic reading began | with the end of the book |
//!
//! A hand that lies on the mouse trembles and slips: that is nothing. A small movement only shows the arrow. How many seconds that are
//! stands in the settings; with none of them the bars go only with a press on the page.
use crate::{app::Kit, book::Place, play::has_mouse, prefs::prefs, ui::prelude::*};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

/// The bars go after this time without the mouse, if nobody has set another one. They stay longer under a mouse that rests on them, when
/// somebody asked for them, and after a jump: the way back stands there.
pub const REST: Duration = Duration::from_millis(3000);
pub const LONG: Duration = Duration::from_millis(6000);
/// Long enough to read a list of bookmarks, or to think of a word for the search.
const LISTS: Duration = Duration::from_millis(15000);
/// So soon after the light began somebody reads with it.
const LIGHT: Duration = Duration::from_millis(1200);
/// The arrow alone goes sooner.
const ARROW: Duration = Duration::from_millis(1500);
/// So many pages turned one after the other: somebody reads.
const READS: u32 = 2;
/// The second press of a double click means nothing of its own.
const TWICE: Duration = Duration::from_millis(350);
/// The sentence about the way back comes when the bars are gone, or as soon as somebody seems to look for them.
const GONE: Duration = Duration::from_millis(600);
const LOOKS: Duration = Duration::from_millis(300);
/// It is remembered under this name that somebody knows the way back.
const KNOWN: &str = "reader.alone";

/// Seconds that somebody has set; none: the bars never go by themselves.
fn patience_set(cx: &App) -> Option<f32> {
    Some(prefs(cx).reading.alone_after).filter(|seconds| *seconds > 0).map(|seconds| seconds as f32)
}

/// One of the times above for somebody who has set his own: all of them become longer or shorter.
fn as_set(time: Duration, cx: &App) -> Duration {
    patience_set(cx).map_or(time, |seconds| time.mul_f32(seconds / REST.as_secs_f32()))
}

/// What a movement of the mouse means.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Felt {
    /// The hand only lies there.
    Nothing,
    /// Somebody looks for the arrow.
    Arrow,
    /// It goes to where the bars are.
    Bars,
}

/// Where the bars are: below this height, and above that one.
#[derive(Clone, Copy)]
struct Edges {
    low: f32,
    high: f32,
}

impl Edges {
    /// The lower fifth of the window, but nothing of the text, and the height of the bar at its top.
    fn new(text_end: f32) -> Self {
        Self { low: (room().h * 0.8).max(text_end + 10.), high: 48. }
    }

    fn holds(self, y: f32) -> bool {
        y >= self.low || y <= self.high
    }
}

/// The mouse as somebody holds it who reads.
#[derive(Default)]
struct Mouse {
    /// Where it lay still, and how far up and down it was since then.
    lay: Option<(f32, f32)>,
    highest: f32,
    lowest: f32,
    last: Option<((f32, f32), Instant)>,
    /// Until then a finger is at work on the wheel or on the keys, and pushes the mouse.
    pushed: Option<Instant>,
}

impl Mouse {
    /// The mouse lies still after this time without a movement.
    const STILL: Duration = Duration::from_millis(250);
    /// A turned page may push it for so long.
    const PUSH: Duration = Duration::from_millis(350);
    /// Less than this far from where it lay is only the hand; the same while it is pushed; so far it is meant to go somewhere.
    const TREMBLE: f32 = 8.;
    const PUSHED: f32 = 24.;
    const MEANT: f32 = 28.;

    fn moved(&mut self, to: (f32, f32), edges: Edges, now: Instant) -> Felt {
        // Windows and gpui tell the same place again after changes of the window.
        if self.last.is_some_and(|(at, _)| at == to) {
            return Felt::Nothing;
        }
        let still = self.last.is_none_or(|(_, then)| now.saturating_duration_since(then) > Self::STILL);
        let lay = match self.lay.filter(|_| !still) {
            Some(lay) => lay,
            None => {
                let lay = self.last.map_or(to, |(at, _)| at);
                (self.highest, self.lowest) = (lay.1, lay.1);
                lay
            }
        };
        (self.lay, self.last) = (Some(lay), Some((to, now)));
        (self.highest, self.lowest) = (self.highest.min(to.1), self.lowest.max(to.1));
        let (along, down) = ((to.0 - lay.0).abs(), to.1 - lay.1);
        let pushed = self.pushed.is_some_and(|until| now < until);
        if along.hypot(down) < if pushed { Self::PUSHED } else { Self::TREMBLE } {
            return Felt::Nothing;
        }
        // Down to the bars, or along them; not on the way from them up to the text. The same at the other edge.
        let comes = |towards: f32, away: f32| towards >= Self::MEANT || along >= Self::MEANT && away <= Self::TREMBLE;
        let to_low = to.1 >= edges.low && comes(to.1 - self.highest, -down);
        let to_high = to.1 <= edges.high && comes(self.lowest - to.1, down);
        if to_low || to_high { Felt::Bars } else { Felt::Arrow }
    }

    /// Here it begins anew.
    fn rest(&mut self, at: (f32, f32), now: Instant) {
        (self.lay, self.highest, self.lowest, self.last) = (Some(at), at.1, at.1, Some((at, now)));
    }

    /// A page was turned: what follows at once comes from the finger.
    fn push(&mut self, now: Instant) {
        self.pushed = Some(now + Self::PUSH);
        if let Some((at, then)) = self.last {
            self.rest(at, then);
        }
    }
}

/// Bars or the page alone, and what is waited for.
pub struct Alone {
    on: bool,
    /// When that changed last.
    since: Instant,
    /// This screen is the one before somebody's eyes.
    here: bool,
    mouse: Mouse,
    /// Pages turned since the bars came.
    turns: u32,
    /// Then the bars go, but not before `least`, or without them the arrow. One task waits for it, however often the mouse moves; it
    /// looks again at `looks`.
    until: Instant,
    least: Instant,
    looks: Instant,
    waiting: Option<Task<()>>,
    /// Where somebody jumped away from.
    back: Option<Place>,
    /// The light of the automatic reading went when it was seen last.
    ran: bool,
    /// The arrow is there although the bars are not.
    arrow: bool,
    /// It was taken away, and Windows shows it again with every movement.
    hidden: bool,
    teaching: Option<Task<()>>,
}

impl Default for Alone {
    fn default() -> Self {
        let now = now();
        Self {
            on: false,
            since: now,
            here: false,
            mouse: Mouse::default(),
            turns: 0,
            until: now,
            least: now,
            looks: now,
            waiting: None,
            back: None,
            ran: false,
            arrow: false,
            hidden: false,
            teaching: None,
        }
    }
}

impl Alone {
    /// Nothing but the page, also while the bars are still leaving.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Where the mouse was seen last.
    pub fn mouse(&self) -> Option<(f32, f32)> {
        self.mouse.last.map(|(at, _)| at)
    }
}

/// A reader that leaves its page alone. The first methods are those of the screen, the others are the rule.
pub trait PageAlone: Sized + 'static {
    fn kit(&self) -> &Kit;
    fn alone(&self) -> &Alone;
    fn alone_mut(&mut self) -> &mut Alone;
    /// Where the sentence about the way back is said. It is drawn below the page.
    fn note(&mut self) -> &mut Note;
    /// Everything but the page begins to go, or to come back, also from the middle of the way; `at_once` it is there or gone.
    fn go(&mut self, away: bool, at_once: bool);
    /// Nothing of it is left in the window.
    fn is_bare(&self) -> bool;
    /// Something is open or held: nothing goes, and nothing comes behind it.
    fn is_busy(&self) -> bool;
    /// Where the text ends in the window.
    fn text_end(&self, window: &Window) -> f32;
    /// Somebody looks through a list beside the page, or types there.
    fn on_list(&self, _at: (f32, f32)) -> bool {
        false
    }
    /// The arrow is on its way there, perhaps with a pulled page: what is shown for it beside the text.
    fn arrow_over(&mut self, at: (f32, f32), pulls: bool, window: &Window, cx: &mut Context<Self>);
    /// There is no arrow any more.
    fn arrow_gone(&mut self, cx: &mut Context<Self>);
    /// The light of the automatic reading waits, or goes on.
    fn toggle_light(&mut self, cx: &mut Context<Self>);

    // ---- Coming and going --------------------------------------------------------------------------------------------------------

    /// Whoever comes from another screen finds the bars, and then has three seconds to look around.
    fn arrive(&mut self, cx: &mut Context<Self>) {
        let (here, now) = (self.kit().is_shown(cx), now());
        let alone = self.alone_mut();
        if std::mem::replace(&mut alone.here, here) != here && here {
            (alone.on, alone.since, alone.turns, alone.mouse) = (false, now, 0, Mouse::default());
            (alone.arrow, alone.hidden, alone.teaching) = (false, false, None);
            self.go(false, true);
            self.stay(as_set(REST, cx), cx);
        }
    }

    /// The bars, or the arrow without them, stay for this time from now on.
    fn stay(&mut self, time: Duration, cx: &mut Context<Self>) {
        let alone = self.alone_mut();
        alone.until = now() + time;
        if alone.waiting.is_none() || alone.until < alone.looks {
            alone.waiting = Some(cx.spawn(async move |this, cx| {
                while let Ok(Some(left)) = this.update(cx, |this, cx| this.look_again(cx)) {
                    rest(left, cx).await;
                }
            }));
        }
    }

    /// Nobody touched the mouse until now: something goes. Otherwise the time that is left.
    fn look_again(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let now = now();
        // While the light waits somebody will want its button.
        let waits = || self.kit().reader.read(cx).auto().is_some_and(|auto| auto.held);
        let busy = self.alone().here && (self.is_busy() || !self.alone().on && waits());
        let (rest, by_itself) = (as_set(REST, cx), patience_set(cx).is_some());
        let alone = self.alone_mut();
        if alone.until <= now && busy {
            alone.until = now + rest;
        }
        let left = if alone.on { alone.until } else { alone.until.max(alone.least) }.saturating_duration_since(now);
        if !left.is_zero() {
            alone.looks = now + left;
            return Some(left);
        }
        alone.waiting = None;
        if !alone.on {
            if by_itself {
                self.leave(cx);
            }
        } else if std::mem::take(&mut alone.arrow) {
            self.arrow_gone(cx);
            cx.notify();
        }
        None
    }

    /// To the other state. False when it is that already.
    fn change(&mut self, on: bool, cx: &mut Context<Self>) -> bool {
        let alone = self.alone_mut();
        if std::mem::replace(&mut alone.on, on) == on {
            return false;
        }
        (alone.since, alone.turns, alone.arrow, alone.hidden) = (now(), 0, false, false);
        // What was still to be waited for was meant for the other one.
        (alone.waiting, alone.teaching) = (None, None);
        self.go(on, false);
        cx.notify();
        true
    }

    /// Nothing but the page.
    fn leave(&mut self, cx: &mut Context<Self>) {
        let ready = self.alone().here && !self.is_busy() && self.kit().reader.read(cx).book().is_some();
        if ready && self.change(true, cx) {
            // What was said the last time is old.
            *self.note() = Note::default();
            self.arrow_gone(cx);
            self.teach(GONE, cx);
        }
    }

    /// The bars, for this time. `known`: somebody asked for them, who knows now how that goes.
    fn wake(&mut self, time: Duration, known: bool, cx: &mut Context<Self>) {
        if self.change(false, cx) && known && !self.knows(cx) {
            self.kit().model.clone().update(cx, |model, _| model.remember(KNOWN, &true));
        }
        self.stay(as_set(time, cx), cx);
    }

    /// Something was opened or closed that hangs on no bar: a large picture, the menu of a word. It leaves the page alone.
    fn beside_bars(&mut self, cx: &mut Context<Self>) {
        if self.alone().on { self.show_arrow(cx) } else { self.stay(as_set(REST, cx), cx) }
    }

    /// What a press did was not meant: the bars are again as they were before it.
    fn turn_back(&mut self, alone: bool, cx: &mut Context<Self>) {
        self.change(alone, cx);
        self.beside_bars(cx);
    }

    fn show_arrow(&mut self, cx: &mut Context<Self>) {
        let alone = self.alone_mut();
        (alone.arrow, alone.hidden) = (true, false);
        self.stay(ARROW, cx);
    }

    fn knows(&self, cx: &App) -> bool {
        self.kit().model.read(cx).recall(KNOWN).unwrap_or(false)
    }

    /// Whoever never brought the bars back is told how that goes.
    fn teach(&mut self, after: Duration, cx: &mut Context<Self>) {
        if self.knows(cx) || self.note().get().is_some() {
            return;
        }
        let teaching = cx.spawn(async move |this, cx| {
            rest(after, cx).await;
            let _ = this.update(cx, |this, cx| {
                if this.alone().on && this.alone().here {
                    this.note().say(t("ui.alone"), cx, |this| this.note());
                }
            });
        });
        self.alone_mut().teaching = Some(teaching);
    }

    /// The reader has changed. When the light of the automatic reading begins, or goes on, the bars have done their work; after a jump
    /// the way back stands beside them for a while.
    fn follow_reader(&mut self, cx: &mut Context<Self>) {
        let reader = self.kit().reader.read(cx);
        let (runs, back, now) = (reader.auto().is_some_and(|auto| !auto.held), reader.back().map(|back| back.place), now());
        let long = as_set(LONG, cx);
        let alone = self.alone_mut();
        if std::mem::replace(&mut alone.back, back) != back {
            alone.least = if back.is_some() { now + long } else { now };
        }
        if std::mem::replace(&mut alone.ran, runs) != runs && runs && !alone.on {
            self.stay(LIGHT, cx);
        }
    }

    // ---- The hand ----------------------------------------------------------------------------------------------------------------

    /// A page was turned by hand. After the second one nobody needs the bars.
    fn turned(&mut self, cx: &mut Context<Self>) {
        let alone = self.alone_mut();
        alone.mouse.push(now());
        alone.turns += 1;
        if alone.turns >= READS && patience_set(cx).is_some() {
            self.leave(cx);
        }
    }

    fn turn_page(&mut self, forward: bool, cx: &mut Context<Self>) {
        let reader = self.kit().reader.clone();
        if reader.update(cx, |reader, cx| if forward { reader.next(cx) } else { reader.prev(cx) }) {
            self.turned(cx);
        }
    }

    /// A press on the page, perhaps on this character: the bars come or go. For the light of the automatic reading it means "wait" and
    /// "go on from here", and the bars are there while it waits.
    fn pressed(&mut self, on: Option<usize>, window: &Window, cx: &mut Context<Self>) {
        if since(self.alone().since) < TWICE {
            return;
        }
        let edges = Edges::new(self.text_end(window));
        let reader = self.kit().reader.clone();
        let held = reader.read(cx).auto().map(|auto| auto.held);
        if !self.alone().on && on.is_none() && self.alone().mouse().is_some_and(|(_, y)| edges.holds(y)) {
            // Between the bars somebody only missed them.
            return self.stay(as_set(LONG, cx), cx);
        }
        if let Some(held) = held {
            if let Some(offset) = on.filter(|_| held) {
                reader.update(cx, |reader, cx| reader.auto_from(offset, cx));
            }
            self.toggle_light(cx);
        }
        if held.unwrap_or(!self.alone().on) { self.leave(cx) } else { self.wake(LONG, true, cx) }
    }

    /// How long the bars stay with the mouse at this place.
    fn patience(&self, at: (f32, f32), window: &Window, cx: &App) -> Duration {
        let time = if self.on_list(at) {
            LISTS
        } else if Edges::new(self.text_end(window)).holds(at.1) {
            LONG
        } else {
            REST
        };
        as_set(time, cx)
    }

    /// Every movement of the mouse in the window, also over the bars.
    fn mouse_moved(&mut self, event: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        // Drawn only to be ready, under another screen.
        if !self.alone().here {
            return;
        }
        let at = (design(event.position.x), design(event.position.y));
        if !(0. ..room().w).contains(&at.0) || !(0. ..room().h).contains(&at.1) {
            // Wherever it comes back, it begins there.
            self.alone_mut().mouse = Mouse::default();
            return self.arrow_gone(cx);
        }
        if event.pressed_button.is_some() {
            // Something is pulled: neither do bars come then, nor do they go.
            self.alone_mut().mouse.rest(at, now());
            self.arrow_over(at, true, window, cx);
            return self.beside_bars(cx);
        }
        let edges = Edges::new(self.text_end(window));
        let felt = self.alone_mut().mouse.moved(at, edges, now());
        let on = self.alone().on;
        match felt {
            Felt::Nothing => {
                if self.alone().hidden {
                    if has_mouse(window) {
                        win32::hide_arrow();
                    }
                } else if on && !self.alone().arrow && self.is_bare() {
                    // It has just come into the window.
                    self.show_arrow(cx);
                }
                return;
            }
            _ if !on => self.stay(self.patience(at, window, cx), cx),
            Felt::Bars if !self.is_busy() => self.wake(LONG, true, cx),
            Felt::Bars | Felt::Arrow => {
                self.show_arrow(cx);
                // Perhaps he looks for the bars.
                self.teach(LOOKS, cx);
            }
        }
        self.arrow_over(at, false, window, cx);
    }

    /// Hears the mouse wherever it is, before everybody else, and the wheel before and after everybody else. The first thing on the page.
    fn hears(&self, cx: &Context<Self>) -> Canvas<()> {
        let view = cx.entity();
        let listen = move |_: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
            // Buttons are pressed again and again without a movement, lists are moved with the wheel. But whoever presses something in a
            // list has done with it, and the second press of a double click in the library is none here.
            let busy = |view: &Entity<Self>, at: Point<Pixels>, press: bool, window: &Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    let alone = this.alone();
                    if alone.here && !alone.on && !(press && since(alone.since) < TWICE) {
                        let time = this.patience((design(at.x), design(at.y)), window, cx);
                        this.stay(if press { time.min(as_set(LONG, cx)) } else { time }, cx);
                    }
                });
            };
            let (moved, pressed) = (view.clone(), view.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    moved.update(cx, |this, cx| this.mouse_moved(event, window, cx));
                }
            });
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    busy(&pressed, event.position, true, window, cx);
                }
            });
            let before = Cell::new(None);
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                // Between the two phases the hand on the pages answers the wheel, if nothing lies over them.
                let place = view.read(cx).kit().reader.read(cx).left().place;
                if phase == DispatchPhase::Capture {
                    before.set(Some(place));
                    busy(&view, event.position, false, window, cx);
                } else if before.take().is_some_and(|before| before != place) {
                    view.update(cx, |this, cx| this.turned(cx));
                }
            });
        };
        canvas(|_, _, _| (), listen).absolute().size_0()
    }

    /// Nor does the arrow stay on the page of somebody who reads. Once per frame, after everything has moved on.
    fn hide_arrow(&mut self, window: &Window) {
        let bare = self.is_bare() && !self.is_busy();
        let alone = self.alone_mut();
        if bare && alone.here && alone.on && !alone.arrow && !alone.hidden && has_mouse(window) {
            alone.hidden = true;
            win32::hide_arrow();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES: Edges = Edges { low: 720., high: 48. };

    /// Goes through these places, 16 ms from one to the next, and tells what each of them meant.
    fn walk(mouse: &mut Mouse, start: Instant, places: &[(f32, f32)]) -> Vec<Felt> {
        places.iter().enumerate().map(|(n, at)| mouse.moved(*at, EDGES, after(start, 16 * n as u64))).collect()
    }

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_hand_that_lies_on_the_mouse_is_nothing() {
        let start = Instant::now();
        // On the text, where the bars were, and at the upper edge.
        for y in [400., 850., 20.] {
            let mut mouse = Mouse::default();
            assert_eq!(walk(&mut mouse, start, &[(700., y), (703., y + 2.), (698., y - 3.), (705., y)]), [Felt::Nothing; 4]);
            // It slips a little every second, all in one direction, for a minute.
            for n in 1..60 {
                assert_eq!(mouse.moved((700. + n as f32 * 5., y), EDGES, after(start, n * 1000)), Felt::Nothing, "{y}: {n}");
            }
        }
    }

    #[test]
    fn a_small_movement_shows_the_arrow_and_the_way_down_the_bars() {
        let start = Instant::now();
        let mut mouse = Mouse::default();
        assert_eq!(walk(&mut mouse, start, &[(700., 400.), (712., 404.), (740., 420.)]), [Felt::Nothing, Felt::Arrow, Felt::Arrow]);
        let down: Vec<(f32, f32)> = (0..6).map(|n| (740., 500. + n as f32 * 50.)).collect();
        let felt = walk(&mut mouse, after(start, 1000), &down);
        assert_eq!(felt, [Felt::Arrow, Felt::Arrow, Felt::Arrow, Felt::Arrow, Felt::Arrow, Felt::Bars]);
        // Up to the edge of the window.
        assert_eq!(walk(&mut mouse, after(start, 2000), &[(900., 300.), (1300., 30.)]), [Felt::Arrow, Felt::Bars]);
    }

    #[test]
    fn a_mouse_that_was_left_on_the_bars_brings_them_back_or_goes_away() {
        let start = Instant::now();
        let mut mouse = Mouse::default();
        mouse.moved((980., 844.), EDGES, start);
        // Along the bars: they are looked for.
        assert_eq!(walk(&mut mouse, after(start, 1000), &[(990., 846.), (1012., 842.)]), [Felt::Arrow, Felt::Bars]);
        // Up to the text: not. But turning round on the way is.
        let up = walk(&mut mouse, after(start, 2000), &[(1010., 800.), (1000., 740.), (990., 600.)]);
        assert_eq!(up, [Felt::Arrow; 3]);
        assert_eq!(mouse.moved((990., 730.), EDGES, after(start, 2100)), Felt::Bars);
    }

    #[test]
    fn a_finger_on_the_wheel_pushes_the_mouse() {
        let start = Instant::now();
        let mut mouse = Mouse::default();
        mouse.moved((700., 400.), EDGES, start);
        mouse.push(after(start, 500));
        assert_eq!(mouse.moved((712., 409.), EDGES, after(start, 520)), Felt::Nothing);
        // A real movement is still one, and the push does not last.
        assert_eq!(mouse.moved((740., 420.), EDGES, after(start, 560)), Felt::Arrow);
        let mut mouse = Mouse::default();
        mouse.moved((700., 400.), EDGES, start);
        mouse.push(after(start, 500));
        assert_eq!(mouse.moved((712., 409.), EDGES, after(start, 900)), Felt::Arrow);
    }
}
