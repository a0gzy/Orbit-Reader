//! The page alone: the ground with the book on it sinks under the edge of the window and the lamp sets, what stands above the
//! page rises over it. The text itself never moves. When that happens stands in `look/alone.rs`.
use super::{horizon::soft, *};

/// How far the bar and the horizon sink, and how far the top rises, until nothing of them is left in the window.
const BAR_DOWN: f32 = 150.;
const ARC_DOWN: f32 = 186.;
const TOP_UP: f32 = 56.;

/// A little later than the others.
fn late(t: f32) -> f32 {
    ((t - 0.16) / 0.84).max(0.)
}

/// The state of all that is not the page. Four movements, each 1 with the bars and 0 with the page alone: what stands lowest goes
/// first and comes last, as if one thing pulled the next.
pub struct Calm {
    pub alone: Alone,
    bar: Ease,
    arc: Ease,
    top: Ease,
    /// Of what stays and gets pale: running heads, numbers, the glow of the sky.
    page: Ease,
    /// How far they are away from their places in this frame, in whole pixels of the screen: letters anywhere else would be drawn anew.
    pub bar_down: f32,
    pub arc_down: f32,
    pub top_up: f32,
}

impl Default for Calm {
    fn default() -> Self {
        let [bar, arc, top, page] = std::array::from_fn(|_| Ease::new(1.));
        Self { alone: Alone::default(), bar, arc, top, page, bar_down: 0., arc_down: 0., top_up: 0. }
    }
}

impl Calm {
    /// Nothing but the page, also while the bars are still leaving.
    pub fn is_alone(&self) -> bool {
        self.alone.is_on()
    }

    pub fn moving(&mut self) -> [&mut dyn Moves; 4] {
        [&mut self.bar, &mut self.arc, &mut self.top, &mut self.page]
    }

    /// Somebody comes to this screen: the land comes along from the one before, with the lamp on it (`Passage`), and the top of the window is
    /// the same on all of them. Only the bar has to come up, when there is land for it.
    fn rise(&mut self) {
        (self.arc, self.top, self.page) = (Ease::new(1.), Ease::new(1.), Ease::new(1.));
        self.bar = Ease::new(0.).time(Duration::from_millis(620)).curve(|t| curve::out(((t - 0.4) / 0.6).max(0.)));
        self.bar.to(1.);
    }

    fn go(&mut self, away: bool, at_once: bool) {
        let to = if away { 0. } else { 1. };
        let way = |ease: &mut Ease, ms: u64, curve: fn(f32) -> f32| {
            *ease = Ease::new(if at_once { to } else { ease.at }).time(Duration::from_millis(ms)).curve(curve);
            ease.to(to);
        };
        if away {
            way(&mut self.bar, 380, curve::both);
            way(&mut self.arc, 450, |t| curve::both(late(t)));
            way(&mut self.top, 380, curve::both);
            way(&mut self.page, 450, curve::both);
        } else {
            way(&mut self.arc, 380, curve::out);
            way(&mut self.bar, 430, |t| curve::out(late(t)));
            way(&mut self.top, 340, curve::out);
            way(&mut self.page, 340, curve::out);
        }
    }

    fn is_bare(&self) -> bool {
        [&self.bar, &self.arc, &self.top, &self.page].iter().all(|ease| ease.at <= 0.)
    }

    /// Once per frame, after everything has moved on.
    pub fn place(&mut self, window: &Window) {
        let whole = |way: f32, ease: &Ease| design(window.pixel_snap(px(way * (1. - ease.at))));
        (self.bar_down, self.arc_down) = (whole(BAR_DOWN, &self.bar), whole(ARC_DOWN, &self.arc));
        self.top_up = whole(TOP_UP, &self.top);
    }

    /// How much is seen of the bar, the arc and the top. They keep their light for the first half of the way: one shall see them sink.
    pub fn bar_seen(&self) -> f32 {
        soft(self.bar.at, 0., 0.75)
    }

    pub fn arc_seen(&self) -> f32 {
        soft(self.arc.at, 0., 0.75)
    }

    pub fn top_seen(&self) -> f32 {
        soft(self.top.at, 0., 0.9)
    }

    pub fn page_seen(&self) -> f32 {
        self.page.at
    }
}

impl PageAlone for Reading {
    fn kit(&self) -> &Kit {
        &self.kit
    }

    fn alone(&self) -> &Alone {
        &self.calm.alone
    }

    fn alone_mut(&mut self) -> &mut Alone {
        &mut self.calm.alone
    }

    fn note(&mut self) -> &mut Note {
        &mut self.note
    }

    fn go(&mut self, away: bool, at_once: bool) {
        if !away && at_once {
            self.calm.rise();
            self.arc.stand();
            // The colours of the book that was opened meanwhile are there at once.
            self.paper.set(self.paper.target());
        } else {
            self.calm.go(away, at_once);
        }
        if away {
            // Also when the mouse was left on it.
            self.arc.leave();
        }
    }

    fn is_bare(&self) -> bool {
        self.calm.is_bare()
    }

    fn is_busy(&self) -> bool {
        self.layer.is_open() || self.arc.is_held() || self.marking.is_some() || self.end.is_on()
    }

    fn text_end(&self, _: &Window) -> f32 {
        let shape = self.shape();
        shape.stand.top + shape.high
    }

    /// Beside the text a sign tells that a press turns the page.
    fn arrow_over(&mut self, (x, y): (f32, f32), pulls: bool, _: &Window, cx: &mut Context<Self>) {
        // A hand that pulls a page goes anywhere and means the page. With marked words it waits there for the next one.
        let side = self.side_at(x, y).filter(|_| !self.layer.is_open() && (!pulls || self.marking.is_some()));
        let on_note = self.follow_sign((!pulls).then_some((x, y)), cx);
        let (on_page, seen) = (on_note || self.answers(x, y, cx), if side.is_some() { 1. } else { 0. });
        if (self.on_page, self.sides.seen.target()) != (on_page, seen) {
            self.on_page = on_page;
            self.sides.seen.to(seen);
            cx.notify();
        }
        self.sides.right = side.unwrap_or(self.sides.right);
    }

    fn arrow_gone(&mut self, cx: &mut Context<Self>) {
        // Whoever reads a note does not move the mouse; only when that is out of the window the note goes.
        if !self.is_reading_note() || self.calm.alone.mouse().is_none() {
            self.follow_sign(None, cx);
        }
        if self.sides.seen.target() != 0. {
            self.sides.seen.to(0.);
            cx.notify();
        }
    }

    fn toggle_light(&mut self, cx: &mut Context<Self>) {
        self.kit.reader.update(cx, |reader, cx| {
            let held = reader.auto().is_some_and(|auto| auto.held);
            reader.hold_auto(!held, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn it_turns_round_on_its_way() {
        let mut calm = Calm::default();
        calm.go(true, false);
        // The first frame of a movement counts as one of sixty in a second.
        calm.moving().iter_mut().for_each(|ease| _ = ease.step());
        let (bar, arc) = (calm.bar.at, calm.arc.at);
        assert!(bar < 1. && bar > 0.9 && arc == 1. && !calm.is_bare());
        calm.go(false, false);
        assert_eq!((calm.bar.at, calm.bar.target(), calm.bar_seen()), (bar, 1., 1.));
        calm.go(true, true);
        assert!(calm.is_bare() && calm.bar_seen() == 0.);
    }
}
