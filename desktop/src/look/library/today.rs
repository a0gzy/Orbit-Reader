//! The horizon is today: the hours from midnight to midnight, what was read as pieces of light in the colours of the books, a dot
//! for now. The ground under it carries the books and rises over the orbit when they need the room.
use super::*;
use crate::model::Today;

/// The horizon goes through both edges of the window at `low` and this much higher through its middle.
const RISE: f32 = 38.;

/// What the mouse can ask on the horizon.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Piece {
    /// A session of reading.
    Read(usize),
    Now,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Horizon {
    w: f32,
    low: f32,
    bow: Bow,
}

impl Horizon {
    /// `up`: how far the land has risen above its usual place.
    pub fn of(room: Room, up: f32) -> Self {
        let (w, low) = (room.w, LOW + room.high() * 0.55 - up);
        Self { w, low, bow: Bow::new(0., w, low, RISE) }
    }

    pub fn y(&self, x: f32) -> f32 {
        self.bow.at(x)
    }

    pub fn bow(&self) -> Bow {
        self.bow
    }

    /// The same day on another line: on the way from another screen the land has not come to its place yet.
    pub fn on(self, bow: Bow) -> Self {
        Self { bow, ..self }
    }

    pub fn x(&self, hour: f32) -> f32 {
        (hour * self.w / 24.).clamp(0., self.w)
    }

    /// A piece that was read, at least as wide as it is high: two minutes are seen too.
    fn piece(&self, from: f32, to: f32) -> (f32, f32) {
        let (a, b) = (self.x(from), self.x(to));
        let short = (4. - (b - a)).max(0.) / 2.;
        (a - short, b + short)
    }

    /// The place of now. The dot stays whole at midnight.
    fn now(&self, today: &Today) -> f32 {
        self.x(today.now).clamp(8., self.w - 8.)
    }

    /// What lies near this place of the horizon.
    pub fn piece_at(&self, today: &Today, x: f32) -> Option<Piece> {
        let far = |i: &usize| {
            let (a, b) = self.piece(today.sessions[*i].from, today.sessions[*i].to);
            (a - x).max(x - b)
        };
        if (x - self.now(today)).abs() < 13. {
            return Some(Piece::Now);
        }
        let nearest = (0..today.sessions.len()).min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.filter(|i| far(i) < 7.).map(Piece::Read)
    }

    /// The highest point.
    fn top(&self) -> f32 {
        self.low - RISE
    }

    /// Everything that can be asked: pieces and what lies near them.
    pub fn is_near(&self, today: &Today, x: f32, y: f32) -> bool {
        (y - self.y(x)).abs() < 13. && self.piece_at(today, x).is_some()
    }

    /// The ground itself.
    pub fn land(&self, height: f32, c: &Night) -> Drawing {
        let mut out = Drawing::new();
        out.fill(&format!("{}V{height}H0Z", self.bow.piece(0., self.w)), down(c.land[0], c.land[1]));
        out
    }

    /// The edge of the ground: it is brightest under the lamp, at `x`.
    pub fn edge(x: f32, c: &Night) -> Skyline {
        Skyline { x, bright: c.soft.opacity(0.8), dark: c.line.opacity(0.22) }
    }

    /// The day on the edge of the ground, and that itself, unless it is on its way from another screen. `lit`: the piece under the mouse and
    /// how far it is lit. `open`: the book that is the light. `seen`: how much is seen of the day.
    pub fn draw(&self, today: &Today, lit: Option<(Piece, f32)>, edge: Option<Skyline>, (open, seen): (usize, f32), c: &Night) -> Drawing {
        let mut out = Drawing::new();
        edge.into_iter().for_each(|edge| edge.draw(&self.bow, &mut out));
        if seen <= 0. {
            return out;
        }
        let hours: String = (1..24)
            .map(|h| (h, self.x(h as f32)))
            .map(|(h, x)| format!("M{x} {}V{}", self.y(x) + 1., self.y(x) + if h % 6 == 0 { 9. } else { 5. }))
            .collect();
        out.line(&hours, 1., c.line.opacity(0.6 * seen));
        let light = |piece: Piece| lit.filter(|lit| lit.0 == piece).map_or(0., |lit| lit.1);
        for (i, session) in today.sessions.iter().enumerate() {
            let (a, b) = self.piece(session.from, session.to);
            let light = light(Piece::Read(i));
            let colour = if session.book == open { c.lamp } else { palette::own(session.book).bar[0] };
            out.line(&self.bow.piece(a, b), 4. + 3. * light, colour.mix(c.title, light * 0.4).opacity(seen));
        }
        let x = self.now(today);
        let (now, near) = ((x, self.y(x)), light(Piece::Now));
        out.dot(now, 13. + 3. * near, c.lamp.opacity((0.2 + 0.1 * near) * seen)).dot(now, 6., c.lamp.opacity(seen));
        out
    }
}

/// Hour and minute of an hour with a fraction: 19.84 is "19:50".
fn clock(hour: f32) -> String {
    let minutes = (hour * 60.).round().clamp(0., 1440.) as u32;
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// The dial of the goal: minutes along three quarters of a circle.
const MOST: f32 = 180.;
const LEAST: u32 = 5;
const DIAL: (f32, f32, f32) = (136., 116., 82.);
const TURN: f32 = 125.;

fn dial_angle(minutes: f32) -> f32 {
    (minutes / MOST).clamp(0., 1.) * 2. * TURN - TURN
}

/// Whole steps of five minutes; the gap below the dial belongs to its nearer end.
fn dial_minutes(degrees: f32) -> u32 {
    let turned = if degrees > 180. { degrees - 360. } else { degrees };
    let minutes = (turned + TURN) / (2. * TURN) * MOST;
    ((minutes / 5.).round() * 5.).clamp(LEAST as f32, MOST) as u32
}

impl Library {
    /// Words under the horizon, and what was read there under the mouse.
    pub(super) fn hours(&self, horizon: &Horizon, c: &Night) -> Vec<Div> {
        // A book that rises or is pulled out stands before the horizon: an hour behind it goes away as far as the book comes, and is not cut.
        let before = |slot: &Slot| {
            let (stand, spine) = (self.row.now(slot), self.spines.get(slot.key.0)?);
            let comes = stand.out.max(self.lift(slot.key));
            let left = MARGIN + stand.x - self.scroll.at();
            (comes > 0.).then(|| (left, left + stand.width(spine), floor() - spine.h - self.rise(slot.key, stand.out), comes))
        };
        let out: Vec<_> = self.row.slots.iter().filter_map(before).collect();
        let hour = |h: f32| {
            const HALF: f32 = 20.;
            let (x, high) = (horizon.x(h), 14.);
            let y = horizon.y(x).round() + 11.;
            let hides = |&&(left, right, top, _): &&(f32, f32, f32, f32)| x + HALF > left && x - HALF < right && y + high + 4. > top;
            let seen = 1. - out.iter().filter(hides).map(|book| book.3).fold(0., f32::max);
            at(x - 30., y).w(px(60.)).text_center().text_color(c.quiet.opacity(0.8 * seen)).child(say(
                600.,
                13.,
                high,
                fill("library.hour", &[("h", &h.to_string())]),
            ))
        };
        [6., 12., 18.].map(hour).into()
    }

    pub(super) fn pieces(&self, today: &Rc<Today>, horizon: Horizon, cx: &mut Context<Self>) -> ScrubArea {
        let (view, near, asked) = (cx.entity(), today.clone(), today.clone());
        let top = horizon.top() - 16.;
        scrub("pieces", move |s, window, cx| {
            let piece = match s.phase {
                Phase::Leave => None,
                _ => horizon.piece_at(&asked, s.x),
            };
            view.update(cx, |this, cx| {
                match (s.phase, piece) {
                    (Phase::Up, Some(Piece::Read(i))) => this.light_up(asked.sessions[i].book, true, cx),
                    (Phase::Up, Some(Piece::Now)) => this.layer.open(Open::Goal, Spot::Above, window, cx),
                    _ => {}
                }
                if piece != this.piece.0 {
                    if piece.is_some() {
                        this.piece = (piece, Ease::new(0.).time(Duration::from_millis(120)));
                        this.piece.1.to(1.);
                    } else {
                        this.piece.0 = None;
                    }
                    cx.notify();
                }
            })
        })
        .within(move |x, y| horizon.is_near(&near, x, y + top))
        .top(px(top))
        .h(px(RISE + 32.))
    }

    /// From when to when, how long, and what was read; or how much of the goal is left now.
    pub(super) fn piece_tag(&self, today: &Today, horizon: &Horizon, c: &Night) -> Option<Div> {
        let (x, when, title) = match self.piece.0? {
            Piece::Read(i) => {
                let session = today.sessions.get(i)?;
                let (from, to) = (clock(session.from), clock(session.to));
                let minutes = ((session.to - session.from) * 60.).round().max(1.) as u32;
                let when = fill("library.piece", &[("from", &from), ("to", &to), ("time", &numbers::span(minutes))]);
                let title = self.books.books.get(session.book).map(|book| book.short.clone()).unwrap_or_default();
                (horizon.x((session.from + session.to) / 2.), when, title)
            }
            Piece::Now => {
                let left = today.goal.saturating_sub(today.minutes);
                let rest = match left {
                    0 => t("library.goal.done"),
                    left => fill("library.goal.left", &[("time", &numbers::span(left))]),
                };
                (horizon.now(today), fill("library.now", &[("time", &clock(today.now))]), rest)
            }
        };
        const WIDTH: f32 = 230.;
        let left = (x - WIDTH / 2.).clamp(12., room().w - WIDTH - 12.);
        // The words of the goal stand over the evening.
        Some(
            at(left, horizon.y(x) - 70.).w(px(WIDTH)).flex().justify_center().opacity(self.piece.1.at).child(
                tag(c)
                    .flex_col()
                    .items_center()
                    .child(say(600., 14., 18., when).text_color(c.quiet))
                    .child(super::title(16., 21., title).truncate()),
            ),
        )
    }

    /// Minutes of today; pressed, the goal can be changed. The layer with it goes to the side `spot`.
    pub(super) fn today(&self, today: &Today, goal: Option<Frame>, spot: Spot, c: &Night, cx: &mut Context<Self>) -> Div {
        let is_open = goal.is_some();
        let layer = goal.map(|frame| self.popover(frame, cx).edge(Edge::End).gap(10.).child(self.dial(today, c, cx)));
        let key = if today.minutes >= today.goal { "library.today.done" } else { "library.today" };
        let words = fill(key, &[("goal", &numbers::span(today.goal))]);
        let ground = c.quiet;
        div()
            .relative()
            .flex_none()
            .child(
                div()
                    .id("today")
                    .h(px(32.))
                    .px(px(12.))
                    .mr(px(-12.))
                    .rounded(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(ground.opacity(0.14)))
                    .when(!is_open, |minutes| minutes.tooltip(hint(t("library.goal.change"), c)))
                    .child(say(600., 15., 20., t("ui.span.day")).mt(px(3.)).text_color(c.quiet))
                    .child(figure(29., 32., numbers::span(today.minutes)).text_color(c.title))
                    .child(say(600., 15., 20., words).mt(px(3.)).text_color(c.quiet))
                    .on_click(cx.listener(move |this, _, window, cx| this.layer.toggle(Open::Goal, spot, window, cx))),
            )
            .children(layer)
    }

    fn set_goal(&self, minutes: u32, cx: &mut App) {
        self.kit.model.update(cx, |model, cx| {
            if model.today().goal != minutes {
                model.goal(minutes, cx);
            }
        })
    }

    /// The goal as a dot on a dial, what was read today as its lit arc.
    fn dial(&self, today: &Today, c: &Night, cx: &mut Context<Self>) -> Div {
        let (x, y, r) = DIAL;
        let mut dial = Drawing::new();
        dial.line(&arc(x, y, r, -TURN, TURN), 1.2, c.quiet.opacity(0.45));
        let ticks: String = (0..=MOST as u32 / 15)
            .map(|i| {
                let deg = dial_angle(i as f32 * 15.);
                let ((a, b), (c, d)) = (pt(x, y, r + 7., deg), pt(x, y, r + if i % 4 == 0 { 14. } else { 10. }, deg));
                format!("M{a} {b}L{c} {d}")
            })
            .collect();
        dial.line(&ticks, 1., c.quiet.opacity(0.6));
        if today.minutes > 0 {
            dial.round(&arc(x, y, r, -TURN, dial_angle(today.minutes as f32).max(-TURN + 1.)), 4., c.lamp);
        }
        let dot = pt(x, y, r, dial_angle(today.goal as f32));
        dial.dot(dot, 14., c.title.opacity(0.2)).dot(dot, 7., c.title);
        let view = cx.entity();
        let area = scrub("dial", move |s, _, cx| {
            if s.held() {
                let minutes = dial_minutes(polar(x, y, s.x, s.y).1);
                view.update(cx, |this, cx| this.set_goal(minutes, cx));
            }
        })
        .within(move |a, b| (polar(x, y, a, b).0 - r).abs() < 18.);
        let goal = today.goal;
        let step = |id: &'static str, d: &'static str, minutes: u32| {
            round_button(id, d, 36., c).on_click(cx.listener(move |this, _, _, cx| this.set_goal(minutes, cx)))
        };
        let wheel = cx.listener(move |this, event: &ScrollEvent, _, cx| {
            let up = match event.delta {
                ScrollDelta::Lines(lines) => lines.y,
                ScrollDelta::Pixels(way) => way.y.into(),
            };
            if up != 0. {
                this.set_goal((goal as f32 + 5. * up.signum()).clamp(LEAST as f32, MOST) as u32, cx);
            }
        });
        sheet(c)
            .id("goal")
            .relative()
            .w(px(272.))
            .h(px(206.))
            .on_scroll(wheel)
            .child(Rc::new(dial).show())
            .child(area)
            .child(
                at(x - 75., y - 26.)
                    .w(px(150.))
                    .whitespace_nowrap()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(figure(38., 36., numbers::span(goal)).text_color(c.title))
                    .child(say(600., 14., 18., t("library.goal")).text_color(c.quiet)),
            )
            .child(at(x - 54., 154.).child(step("less", MINUS, goal.saturating_sub(5).max(LEAST))))
            .child(at(x + 18., 154.).child(step("more", PLUS, (goal + 5).min(MOST as u32))))
            .into_div()
    }
}

/// `panel` with an id is another type; the callers want a plain element.
trait IntoDiv {
    fn into_div(self) -> Div;
}

impl IntoDiv for Stateful<Div> {
    fn into_div(self) -> Div {
        div().child(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Device, Session};

    #[test]
    fn the_horizon_of_the_sketch() {
        let horizon = Horizon::of(Room { w: 1440., h: 900. }, 0.);
        let high = LOW - RISE;
        assert!((horizon.y(0.) - LOW).abs() < 0.01 && (horizon.y(720.) - high).abs() < 0.01 && (horizon.y(1440.) - LOW).abs() < 0.01);
        assert_eq!((horizon.x(6.), horizon.x(24.)), (360., 1440.));
        let risen = Horizon::of(Room { w: 1674., h: 900. }, 402.);
        assert!((risen.y(837.) - high + 402.).abs() < 0.01);
    }

    #[test]
    fn a_piece_is_found_near_it() {
        let session = |from, to| Session { from, to, book: 0, device: Device::Computer };
        let sessions = vec![session(8., 8.5), session(20., 20.01)];
        let today = Today { date: 20261222, now: 24., minutes: 31, words: 0, goal: 60, sessions, books: Vec::new() };
        let horizon = Horizon::of(Room { w: 1440., h: 900. }, 0.);
        let found = [400., 495., 516., 520., 1200., 1206., 1212., 1436.].map(|x| horizon.piece_at(&today, x));
        let [first, second] = [0, 1].map(|i| Some(Piece::Read(i)));
        assert_eq!(found, [None, first, first, None, second, second, None, Some(Piece::Now)]);
        assert!(horizon.is_near(&today, 1200., horizon.y(1200.) + 10.) && !horizon.is_near(&today, 1200., horizon.y(1200.) + 20.));
        assert_eq!((clock(19.84), clock(24.), clock(8.999)), ("19:50".into(), "24:00".into(), "9:00".into()));
    }

    #[test]
    fn the_dial_goes_in_steps_of_five_minutes() {
        for minutes in (5..=180).step_by(5) {
            assert_eq!(dial_minutes(dial_angle(minutes as f32).rem_euclid(360.)), minutes);
        }
        assert_eq!((dial_minutes(170.), dial_minutes(190.)), (180, 5));
    }
}
