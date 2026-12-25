//! What can be set, as things for the hand: words in a trough, switches, sliders. What changes in them glides, and nothing has to be
//! confirmed.
use super::*;
use std::collections::HashMap;

/// Height of a line with a name and something to set.
pub const LINE: f32 = 44.;
/// A word in a trough: its height, the room beside it, the edge of the trough around it.
const WORD: f32 = 32.;
const BESIDE: f32 = 14.;
const RIM: f32 = 3.;

/// Everything that glides on this page, by the name of the thing: the ground under a chosen word, the dot of a switch.
#[derive(Default)]
pub struct Glides(HashMap<&'static str, Ease<(f32, f32)>>);

impl Glides {
    /// Where something is now that belongs at `to`. What is seen for the first time is there at once.
    pub fn at(&mut self, id: &'static str, to: (f32, f32)) -> (f32, f32) {
        let ease = self.0.entry(id).or_insert_with(|| Ease::new(to).time(Duration::from_millis(240)));
        ease.to(to);
        ease.at
    }

    /// The hand has it.
    pub fn set(&mut self, id: &'static str, at: f32) {
        self.0.insert(id, Ease::new((at, 0.)).time(Duration::from_millis(240)));
    }

    /// Another group is shown: what it has comes as it is.
    pub fn forget(&mut self) {
        self.0.clear();
    }
}

impl Moves for Glides {
    fn step(&mut self) -> bool {
        self.0.values_mut().fold(false, |more, ease| ease.step() | more)
    }
}

/// A name and what stands at the other end of its line.
pub fn line(name: SharedString, right: impl IntoElement, c: &Night) -> Div {
    let name = say(600., 16., 20., name).whitespace_nowrap().text_color(c.text);
    div().h(px(LINE)).flex().items_center().justify_between().gap(px(16.)).child(name).child(right)
}

/// Words that explain something, under it or beside it.
pub fn quiet(words: impl Into<SharedString>, c: &Night) -> Div {
    say(500., 15., 21., words).text_color(c.quiet)
}

/// Between two groups of lines.
pub fn gap(c: &Night) -> Div {
    div().h(px(17.)).flex().items_center().child(div().w_full().h(px(1.)).bg(c.quiet.opacity(0.16)))
}

/// The width of each word in a trough.
fn wides<T>(all: &[(SharedString, T)], cx: &App) -> Vec<f32> {
    all.iter().map(|(words, _)| (Face::Sans.width(700., words, cx) * 15. + 2. * BESIDE).round()).collect()
}

/// The width of a trough with these words.
pub fn trough<T>(all: &[(SharedString, T)], cx: &App) -> f32 {
    wides(all, cx).iter().sum::<f32>() + 2. * RIM
}

impl Settings {
    /// One of several words, by their keys.
    pub fn choice<T: Copy + PartialEq + 'static>(
        &mut self,
        id: &'static str,
        now: T,
        all: &[(&'static str, T)],
        c: &Night,
        cx: &mut Context<Self>,
        set: impl Fn(&mut Self, T, &mut Context<Self>) + Clone + 'static,
    ) -> Div {
        let all: Vec<(SharedString, T)> = all.iter().map(|(key, value)| (t(key), *value)).collect();
        self.choice_of(id, now, &all, c, cx, set)
    }

    /// The same for words that are here already. The ground under the chosen one glides to the next.
    pub fn choice_of<T: Copy + PartialEq + 'static>(
        &mut self,
        id: &'static str,
        now: T,
        all: &[(SharedString, T)],
        c: &Night,
        cx: &mut Context<Self>,
        set: impl Fn(&mut Self, T, &mut Context<Self>) + Clone + 'static,
    ) -> Div {
        let wide = wides(all, cx);
        let chosen = all.iter().position(|(_, value)| *value == now);
        let place = chosen.map(|n| (RIM + wide[..n].iter().sum::<f32>(), wide[n]));
        let under = place.map(|place| {
            let (x, w) = self.glides.at(id, place);
            at(x, RIM).w(px(w)).h(px(WORD)).rounded(px(WORD / 2.)).bg(c.well)
        });
        let word = |(n, (words, value)): (usize, &(SharedString, T))| {
            let (value, set, text) = (*value, set.clone(), c.text);
            div()
                .id((id, n))
                .relative()
                .w(px(wide[n]))
                .h(px(WORD))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(if value == now { text } else { c.quiet })
                .hover(move |s| s.text_color(text))
                .child(steady(value == now, words.clone()))
                .on_click(cx.listener(move |this, _, _, cx| set(this, value, cx)))
        };
        let words: Vec<_> = all.iter().enumerate().map(word).collect();
        div()
            .relative()
            .flex_none()
            .p(px(RIM))
            .rounded(px(WORD / 2. + RIM))
            .bg(c.floor.opacity(0.55))
            .flex()
            .children(under)
            .children(words)
    }

    /// The sign of a switch.
    fn switch(&mut self, id: &'static str, on: bool, c: &Night) -> Div {
        let share = self.glides.at(id, (if on { 1. } else { 0. }, 0.)).0;
        let dot = at(4. + 20. * share, 4.).size(px(18.)).rounded(px(9.)).bg(c.quiet.mix(c.ink, share));
        div().relative().flex_none().w(px(46.)).h(px(26.)).rounded(px(13.)).bg(c.quiet.opacity(0.2).mix(c.lamp, share)).child(dot)
    }

    /// A line that is switched on and off by a press anywhere on it, with words that say what it does.
    pub fn toggle(
        &mut self,
        id: &'static str,
        (name, about): (&'static str, Option<&'static str>),
        on: bool,
        c: &Night,
        set: fn(&mut Prefs, bool),
    ) -> Stateful<Div> {
        let words = div()
            .flex_1()
            .min_w_0()
            .child(say(600., 16., 20., t(name)).text_color(c.text))
            .children(about.map(|about| quiet(t(about), c).mt(px(3.))));
        let high = if about.is_some() { 16. } else { 0. };
        div()
            .id(id)
            .min_h(px(LINE))
            .py(px(high / 2.))
            .flex()
            .items_center()
            .gap(px(20.))
            .cursor_pointer()
            .child(words)
            .child(self.switch(id, on, c))
            .on_click(move |_, _, cx| prefs::change(cx, |prefs| set(prefs, !on)))
    }

    /// A thin line with a dot that is pulled along it. `pulled` gets its place, 0 to 1, and the dot goes to the nearest value when it is
    /// let go.
    pub fn slider(
        &mut self,
        id: &'static str,
        share: f32,
        long: f32,
        c: &Night,
        cx: &mut Context<Self>,
        pulled: impl Fn(&mut Self, f32, &mut Context<Self>) + 'static,
    ) -> Div {
        const HIGH: f32 = 36.;
        let held = self.held.filter(|held| held.0 == id).map(|held| held.1);
        let now = match held {
            Some(at) => {
                self.glides.set(id, at);
                at
            }
            None => self.glides.at(id, (share, 0.)).0,
        };
        let (y, dot) = (HIGH / 2., now * long);
        let mut drawn = Drawing::new();
        drawn.line(&format!("M0 {y}H{long}"), 1.4, c.quiet.opacity(0.45)).round(&format!("M0 {y}H{}", dot.max(0.5)), 3., c.lamp);
        drawn.dot((dot, y), if held.is_some() { 14. } else { 12. }, c.lamp.opacity(0.2)).dot((dot, y), 6.5, c.lamp);
        let view = cx.entity();
        let pull = scrub(id, move |s, _, cx| {
            view.update(cx, |this, cx| {
                this.held = s.held().then_some((id, s.along()));
                if s.held() {
                    pulled(this, s.along(), cx);
                }
                if s.held() || s.phase == Phase::Up {
                    cx.notify();
                }
            });
        });
        div().relative().flex_none().w(px(long)).h(px(HIGH)).child(Rc::new(drawn).show()).child(pull.reach(8.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn a_thing_is_at_its_place_when_it_is_seen_first() {
        let mut glides = Glides::default();
        assert_eq!(glides.at("a", (30., 50.)), (30., 50.));
        assert!(!glides.step());
        // Another place: it goes there, and stands where it is until the next frame.
        assert_eq!(glides.at("a", (90., 40.)), (30., 50.));
        assert!(glides.step() && glides.at("a", (90., 40.)).0 > 30.);
        // Under the hand it is where the hand is, and after another group it is new.
        glides.set("a", 7.);
        assert_eq!(glides.at("a", (7., 0.)), (7., 0.));
        glides.forget();
        assert_eq!(glides.at("a", (1., 2.)), (1., 2.));
    }
}
