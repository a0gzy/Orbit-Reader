//! How one reads: the goal of the day as a sun on its way over the horizon, the speed of the automatic reading with a few lines that show
//! it, when only the page stays, and places from other devices.
use super::{
    parts::{gap, line, quiet},
    *,
};
use crate::{
    model::Today,
    reader::{FASTEST, SLOWEST, auto_words},
};

const ALONE: [(&str, u32); 4] =
    [("settings.alone.three", 3), ("settings.alone.six", 6), ("settings.alone.fifteen", 15), ("settings.alone.never", 0)];
/// Minutes at both ends of the way of the sun, as on the dial of the library, and the step between two goals.
const GOALS: (f32, f32) = (5., 180.);
const STEP: f32 = 5.;
/// Speeds of the slider. Whoever wants the light still quicker finds that in the reader.
const SPEEDS: (f32, f32) = (SLOWEST as f32, 600.);
/// The lines that are read in the light: their width, size and height.
const LIT: (f32, f32, f32) = (400., 18., 29.);

/// The way of the sun: its middle on the horizon, how high it goes.
#[derive(Clone, Copy, PartialEq)]
pub struct Way {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

impl Way {
    fn angle(minutes: f32) -> f32 {
        (minutes / GOALS.1).clamp(0., 1.) * 180. - 90.
    }

    /// The goal under the hand. Below the horizon it is the nearer end.
    fn minutes(self, x: f32, y: f32) -> u32 {
        let deg = polar(self.x, self.y, x, y).1;
        let turned = if deg > 180. { deg - 360. } else { deg };
        let minutes = (turned.clamp(-90., 90.) + 90.) / 180. * GOALS.1;
        ((minutes / STEP).round() * STEP).clamp(GOALS.0, GOALS.1) as u32
    }

    fn is_near(self, x: f32, y: f32) -> bool {
        (polar(self.x, self.y, x, y).0 - self.r).abs() < 26. && y < self.y + 12.
    }

    /// The way itself, what was read today, the goal.
    fn draw(self, today: f32, goal: f32, held: bool, c: &Night) -> Drawing {
        let Self { x, y, r } = self;
        let mut out = Drawing::new();
        out.line(&arc(x, y, r, -90., 90.), 1.3, c.line.opacity(0.45));
        let tick = |i: u32| {
            let deg = Self::angle(i as f32 * 15.);
            let ((a, b), (d, e)) = (pt(x, y, r + 7., deg), pt(x, y, r + if i.is_multiple_of(2) { 17. } else { 12. }, deg));
            format!("M{a} {b}L{d} {e}")
        };
        out.line(&(1..12).map(tick).collect::<String>(), 1., c.line.opacity(0.6));
        if today > 0. {
            out.round(&arc(x, y, r, -90., Self::angle(today).max(-89.)), 4., c.lamp);
        }
        let sun = pt(x, y, r, Self::angle(goal));
        out.dot(sun, if held { 21. } else { 18. }, c.title.opacity(0.18)).dot(sun, 9., c.title);
        out
    }
}

/// The lines of a text with the light on one of them.
pub struct Lit {
    words: SharedString,
    lines: Rc<[SharedString]>,
    /// The line in the light, None while it rests; the light on its way from one line to the next.
    now: Option<usize>,
    word: usize,
    at: Ease,
    seen: Ease,
    going: Option<Task<()>>,
}

impl Default for Lit {
    fn default() -> Self {
        Self {
            words: SharedString::default(),
            lines: Rc::new([]),
            now: None,
            word: 0,
            at: Ease::new(0.).time(Duration::from_millis(280)).curve(curve::both),
            seen: Ease::new(0.).time(Duration::from_millis(360)),
            going: None,
        }
    }
}

impl Moves for Lit {
    fn step(&mut self) -> bool {
        self.at.step() | self.seen.step()
    }
}

/// How long the light stands on a line at this speed.
fn stands(line: &str, speed: u32) -> Duration {
    let words = auto_words(line).len().max(1);
    Duration::from_secs_f32(words as f32 * 60. / speed.max(1) as f32)
}

impl Settings {
    fn set_goal(&self, minutes: u32, cx: &mut App) {
        self.kit.model.update(cx, |model, cx| {
            if model.today().goal != minutes {
                model.goal(minutes, cx);
            }
        });
    }

    /// More or less by so many steps, for the wheel and the keys.
    pub(super) fn step_goal(&self, steps: f32, cx: &mut App) {
        let goal = self.kit.model.read(cx).today().goal as f32 + STEP * steps;
        self.set_goal(goal.clamp(GOALS.0, GOALS.1) as u32, cx);
    }

    /// The sun on its way over the horizon, behind the ground at both ends.
    pub(super) fn sun(&mut self, way: Way, c: &Night, cx: &mut Context<Self>) -> Div {
        let today: Today = self.kit.model.read(cx).today();
        let held = self.held.is_some_and(|held| held.0 == "goal");
        if held {
            self.glides.set("goal", today.goal as f32);
        }
        let goal = self.glides.at("goal", (today.goal as f32, 0.)).0;
        let drawn = way.draw(today.minutes as f32, goal, held, c);
        div().absolute().inset_0().child(Rc::new(drawn).show())
    }

    /// The goal under it, and the hand on it.
    pub(super) fn goal(&mut self, way: Way, c: &Night, cx: &mut Context<Self>) -> Div {
        let today: Today = self.kit.model.read(cx).today();
        let view = cx.entity();
        let pull = scrub("sun", move |s, _, cx| {
            view.update(cx, |this, cx| {
                let is_held = s.held();
                if is_held {
                    this.set_goal(way.minutes(s.x, s.y), cx);
                }
                if is_held || s.phase == Phase::Up {
                    this.held = is_held.then_some(("goal", 0.));
                    cx.notify();
                }
            });
        })
        .within(move |x, y| way.is_near(x, y));
        let hour = |minutes: u32| {
            let (x, y) = pt(way.x, way.y, way.r + 36., Way::angle(minutes as f32));
            at(x - 60., y - 9.)
                .w(px(120.))
                .text_center()
                .child(say(600., 14., 18., numbers::span(minutes)))
                .text_color(c.quiet.opacity(0.85))
        };
        let left = today.goal.saturating_sub(today.minutes);
        let rest = match (today.minutes, left) {
            (0, _) => t("settings.goal.none"),
            (_, 0) => fill("settings.goal.done", &[("time", &numbers::span(today.minutes))]),
            (minutes, left) => fill("settings.goal.left", &[("time", &numbers::span(minutes)), ("left", &numbers::span(left))]),
        };
        let wheel = cx.listener(move |this, event: &ScrollEvent, _, cx| {
            let up = match event.delta {
                ScrollDelta::Lines(lines) => lines.y,
                ScrollDelta::Pixels(way) => way.y.into(),
            };
            if up != 0. {
                this.step_goal(up.signum(), cx);
            }
        });
        let words = at(way.x - 190., way.y - way.r * 0.62)
            .id("goal")
            .w(px(380.))
            .flex()
            .flex_col()
            .items_center()
            .on_scroll(wheel)
            .child(figure(92., 92., numbers::span(today.goal)).text_color(c.title))
            .child(say(600., 18., 24., t("settings.goal")).mt(px(2.)).text_color(c.text))
            .child(quiet(rest, c).mt(px(8.)));
        div().absolute().inset_0().children([30, 60, 90, 120, 150].map(hour)).child(pull).child(words)
    }

    /// The light goes once over the lines, so that somebody sees what a speed means.
    fn light_up(&mut self, cx: &mut Context<Self>) {
        self.lit.at.set(0.);
        self.lit.now = Some(0);
        self.lit.word = 0;
        self.lit.seen.to(1.);
        self.lit.going = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(time) = this.update(cx, |this, cx| {
                    let speed = this.kit.reader.read(cx).auto_speed();
                    let single = prefs(cx).reading.highlight_word;
                    this.lit.now.and_then(|now| this.lit.lines.get(now)).map(|line| stands(if single { "" } else { line }, speed))
                }) else {
                    return;
                };
                let Some(time) = time else { return };
                rest(time, cx).await;
                let more = this.update(cx, |this, cx| {
                    if prefs(cx).reading.highlight_word
                        && this.lit.now.and_then(|n| this.lit.lines.get(n)).is_some_and(|line| this.lit.word + 1 < auto_words(line).len())
                    {
                        this.lit.word += 1;
                        cx.notify();
                        return true;
                    }
                    this.lit.word = 0;
                    let next = this.lit.now.map(|now| now + 1).filter(|next| *next < this.lit.lines.len());
                    this.lit.now = next;
                    match next {
                        Some(next) => this.lit.at.to(next as f32),
                        None => {
                            this.lit.seen.to(0.);
                            this.lit.at.to(0.);
                        }
                    }
                    cx.notify();
                    next.is_some()
                });
                if !more.unwrap_or(false) {
                    return;
                }
            }
        }));
        cx.notify();
    }

    fn lit_lines(&mut self, c: &Night, cx: &mut Context<Self>) -> Div {
        let (width, size, high) = LIT;
        let words = t("settings.speed.sample");
        if self.lit.words != words {
            self.lit.lines = Face::Serif.fit(400., &words, width - 26., &[(size, high, 9)], cx).lines.into();
            self.lit.words = words;
        }
        let (seen, now) = (self.lit.seen.at, self.lit.at.at);
        let single = prefs(cx).reading.highlight_word;
        let line = |(n, words): (usize, &SharedString)| {
            let far = (n as f32 - now).abs().min(1.);
            let marker = (single && Some(n) == self.lit.now)
                .then(|| {
                    let range = auto_words(words).get(self.lit.word)?.clone();
                    let start = range.start;
                    let word = &words[range];
                    let measure = |s: &str| Face::Serif.width(400., s, cx) * size;
                    Some(
                        at(measure(&words[..start]) - 2., 1.)
                            .w(px(measure(word) + 4.))
                            .h(px(high - 2.))
                            .rounded(px(3.))
                            .bg(c.lamp.opacity(0.38)),
                    )
                })
                .flatten();
            let color = if single { c.text } else { c.text.opacity(1. - 0.55 * far * seen) };
            div().relative().children(marker).child(title(size, high, words.clone()).whitespace_nowrap().text_color(color))
        };
        let lines: Vec<Div> = self.lit.lines.iter().enumerate().map(line).collect();
        let y = high * (now + 0.5);
        let mut lamp = Drawing::new();
        // While it rests it waits pale beside the first line, as the reader has it.
        lamp.dot((6., y), 9., c.lamp.opacity(0.2 * seen)).dot((6., y), 4., c.lamp.opacity(0.4.mix(1., seen)));
        div()
            .id("lit")
            .relative()
            .w(px(width))
            .pl(px(26.))
            .children(lines)
            .child(Rc::new(lamp).show())
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                if *over && this.lit.now.is_none() {
                    this.light_up(cx);
                }
            }))
            .into_plain()
    }

    pub(super) fn reading(&mut self, c: &Night, cx: &mut Context<Self>) -> Div {
        let set = prefs(cx).reading.clone();
        let alone = self.choice("alone", set.alone_after, &ALONE, c, cx, |_, seconds, cx| {
            prefs::change(cx, |prefs| prefs.reading.alone_after = seconds);
        });
        let about = t(if set.alone_after == 0 { "settings.alone.hand" } else { "settings.alone.about" });
        let ask = self.toggle(
            "ask",
            ("settings.ask", Some(if set.ask_places { "settings.ask.about" } else { "settings.ask.not" })),
            set.ask_places,
            c,
            |prefs, on| prefs.reading.ask_places = on,
        );
        let (speed, shelf) = (self.kit.reader.read(cx).auto_speed(), self.kit.model.read(cx).shelf());
        let own = shelf.books.get(self.kit.chosen.get()).map_or(shelf.words_per_minute, |book| book.words_per_minute);
        let slider = self.slider("speed", (speed as f32 - SPEEDS.0) / (SPEEDS.1 - SPEEDS.0), LIT.0, c, cx, |this, share, cx| {
            let speed = ((SPEEDS.0 + share * (SPEEDS.1 - SPEEDS.0)) / 10.).round() as u32 * 10;
            this.kit.reader.update(cx, |reader, cx| reader.set_speed(speed.clamp(SLOWEST, FASTEST), cx));
            this.light_up(cx);
        });
        let [before, number, after] = counted("ui.speed", speed as u64);
        let beside = |words: SharedString| (!words.is_empty()).then(|| quiet(words, c));
        let shown = div().flex().items_center().gap(px(7.)).children(beside(before));
        let shown = shown.child(figure(26., 28., number).text_color(c.title)).children(beside(after));
        let mine = (own > 0 && own != speed).then(|| {
            let words = fill("settings.speed.own", &[("n", &own.to_string())]);
            pill("own", words, c).on_click(cx.listener(move |this, _, _, cx| {
                this.kit.reader.update(cx, |reader, cx| reader.set_speed(own, cx));
                this.light_up(cx);
            }))
        });
        div()
            .child(line(t("settings.alone"), alone, c))
            .child(quiet(about, c))
            .child(gap(c))
            .child(ask)
            .child(self.toggle("today-speed", ("ui.show.speed", None), set.today_speed, c, |prefs, on| prefs.reading.today_speed = on))
            .child(self.toggle("time-left", ("ui.show.remaining", None), set.time_left, c, |prefs, on| prefs.reading.time_left = on))
            .child(self.toggle("book-line", ("reader.book.line", None), set.book_line, c, |prefs, on| prefs.reading.book_line = on))
            .child(gap(c))
            .child(self.toggle("highlight-word", ("settings.highlight.word", None), set.highlight_word, c, |prefs, on| {
                prefs.reading.highlight_word = on
            }))
            .child(line(t("settings.speed"), shown, c))
            .child(slider)
            .child(div().mt(px(10.)).child(self.lit_lines(c, cx)))
            .child(div().mt(px(14.)).flex().h(px(34.)).children(mine))
    }
}

/// An element with an id is another type.
trait IntoPlain {
    fn into_plain(self) -> Div;
}

impl IntoPlain for Stateful<Div> {
    fn into_plain(self) -> Div {
        div().child(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn the_sun_goes_in_steps_of_five_minutes() {
        let way = Way { x: 1044., y: 764., r: 300. };
        for minutes in (5..=180).step_by(5) {
            let (x, y) = pt(way.x, way.y, way.r, Way::angle(minutes as f32));
            assert_eq!(way.minutes(x, y), minutes);
            assert!(way.is_near(x, y));
        }
        // Under the horizon, left and right, and at its foot.
        assert_eq!((way.minutes(700., 900.), way.minutes(1400., 900.)), (5, 180));
        assert!(!way.is_near(1044., 700.));
    }

    #[test]
    fn a_line_stands_as_long_as_its_words_take() {
        assert_eq!(stands("one two three four", 240), Duration::from_secs(1));
        assert_eq!(stands("", 60), Duration::from_secs(1));
    }
}
