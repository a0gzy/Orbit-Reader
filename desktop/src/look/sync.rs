//! Dropbox as a person sees it: the sign in the bar of the window with its layer, and the way to sign in, which the settings show too.
//! What it all means is known by `cloud::Cloud`; here it is said and asked for.
//!
//! Both are views of their own with their own layer and field. They take the light of the screen they stand on, once in a frame:
//!
//! ```ignore
//! sync: Entity<SyncSign>                                         // SyncSign::new(&kit, window, cx)
//! .child(SyncSign::lit(&self.sync, c, cx))                       // in the bar: `extra` of `page`, the last thing of it
//! self.sync.update(cx, |sync, cx| sync.open(window, cx));        // somebody wanted something of Dropbox
//! .child(SignIn::lit(&self.sign_in, c, cx))                      // on a page: three steps, or the way out for who is signed in
//! ```
use super::*;
use crate::{
    app::Topic,
    cloud::{Account, Line},
    model::clock,
    start,
};
use std::time::Duration;

/// One round of the lamp while something goes on.
const ROUND: Duration = Duration::from_millis(1300);

/// A lamp on its small orbit: it goes round as long as something is on its way, and draws no frame at rest.
struct Turning(Ease);

impl Turning {
    fn new() -> Self {
        Self(Ease::new(0.).time(ROUND).curve(curve::even))
    }

    /// Once in every `render`. A round that has begun is gone to its end: what takes only a tenth of a second is seen too, and the lamp
    /// never vanishes half-way.
    fn go(&mut self, on: bool, window: &Window) {
        if still() {
            // Without animations it stands on its orbit and says the same.
            return self.0.set(if on { 0.35 } else { 0. });
        }
        if on && !self.0.moving() {
            self.0.set(0.);
            self.0.to(1.);
        }
        step(window, &mut [&mut self.0]);
    }

    /// It is on its way, also for the rest of a round after the thing itself is over.
    fn goes(&self) -> bool {
        self.0.moving()
    }

    fn sign(&self, size: f32, c: &Colours) -> Div {
        let (middle, r, turned) = (size / 2., size * 0.38, self.0.at * 360.);
        let mut orbit = Drawing::new();
        orbit.line(&circle(middle, middle, r), size * 0.08, c.quiet.opacity(0.4));
        orbit.round(&arc(middle, middle, r, turned - 70., turned), size * 0.1, c.lamp).dot(
            pt(middle, middle, r, turned),
            size * 0.15,
            c.lamp,
        );
        div().relative().size(px(size)).flex_none().child(Rc::new(orbit).show())
    }
}

/// Everything that the sign says in the bar of the window, besides the time and the day of the last exchange.
const SAYS: [&str; 6] = ["cloud.out", "cloud.asked", "cloud.checking", "cloud.never", "sync.refused", "sync.trouble"];
/// The letters of these words; the sign before them, the air between the two and at both ends.
const LETTERS: (f32, f32) = (600., 14.);
const SIGN: f32 = 20.;
const APART: f32 = 7.;
const AIR: f32 = 12.;

/// The width that these words need when their figures are the widest ones: a minute later nothing beside them has moved.
fn width_of(words: &str, cx: &App) -> f32 {
    let wide: String = words.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    (Face::Sans.width(LETTERS.0, &wide, cx) * LETTERS.1).ceil()
}

/// The width of the whole sign in the bar: that of the longest thing it can say, so whatever stands left of it never moves.
fn room_of_sign(cx: &App) -> f32 {
    let days = (0..12).map(|month| fill("cloud.last.day", &[("day", &numbers::day_month(20260030 + (month + 1) * 100))]));
    let times = [fill("cloud.last.time", &[("time", "00:00")]), fill("cloud.last.year", &[("year", "2000")])];
    let all = SAYS.map(t).into_iter().chain(days).chain(times);
    all.map(|words| width_of(&words, cx)).fold(0., f32::max) + SIGN + APART + 2. * AIR
}

pub struct SyncSign {
    kit: Kit,
    c: Night,
    layer: Layer<()>,
    sign_in: Entity<SignIn>,
    turning: Turning,
    /// What somebody wanted who has to sign in for it.
    why: Option<SharedString>,
    /// Whether to sign out really.
    asks: bool,
    /// The width it has in the bar, whatever it says.
    room: f32,
    /// The old program is here too, and signs out with this one.
    old: bool,
}

impl SyncSign {
    pub fn new(kit: &Kit, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let sign_in = SignIn::new(kit, window, cx);
        cx.new(|cx| {
            cx.observe(&kit.cloud, |_, _, cx| cx.notify()).detach();
            let (room, old) = (room_of_sign(cx), start::has_old_program(kit.model.read(cx).data()));
            Self {
                kit: kit.clone(),
                c: night(0),
                layer: Layer::new(cx),
                sign_in,
                turning: Turning::new(),
                why: None,
                asks: false,
                room,
                old,
            }
        })
    }

    /// The sign in the light of this frame.
    pub fn lit(this: &Entity<Self>, c: &Night, cx: &mut App) -> Entity<Self> {
        this.update(cx, |this, _| this.c = *c);
        this.clone()
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.why, self.asks) = (None, false);
        self.layer.open((), Spot::Below, window, cx);
        cx.notify();
    }

    /// The same for somebody who wanted a thing that Dropbox gives only to those it knows: a sentence that says so.
    pub fn open_for(&mut self, why: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.open(window, cx);
        self.why = Some(why);
    }

    /// How it went, what can be done, the last lines of the journal; for somebody who is not signed in the way to that.
    fn sheet(&self, c: &Night, cx: &mut Context<Self>) -> Div {
        let (account, busy, sentence, trouble, journal) = {
            let cloud = self.kit.cloud.read(cx);
            (cloud.account(), cloud.busy(), cloud.sentence(), cloud.trouble(), cloud.journal())
        };
        let sheet = sheet(c).w(px(368.)).px(px(22.)).pt(px(18.)).pb(px(18.)).flex().flex_col();
        let head = figure(26., 28., t("sync.title")).text_color(c.title);
        let trouble = trouble.map(|trouble| say(600., 15., 21., trouble).mt(px(6.)).text_color(c.lamp));
        if account != Account::In {
            let about = match account {
                // What went wrong says enough: a code that was mistyped, for example.
                Account::Refused if trouble.is_some() => None,
                Account::Refused => Some(t("sync.why.again")),
                _ => Some(self.why.clone().unwrap_or_else(|| t("sync.why"))),
            };
            return sheet
                .child(head)
                .children(about.map(|about| say(500., 15., 21., about).mt(px(4.)).text_color(c.quiet)))
                .children(trouble)
                .child(div().mt(px(16.)).child(SignIn::lit(&self.sign_in, c, cx)));
        }
        let (cloud, kit) = (self.kit.cloud.clone(), self.kit.clone());
        // While a round goes on its button is as wide as before: the hand is still on it.
        let wide = Face::Sans.width(600., &t("sync.now"), cx) * 15. + 28.;
        let round = pill("round", t(if busy { "sync.busy" } else { "sync.now" }), c)
            .min_w(px(wide.ceil()))
            .justify_center()
            .when(!busy, |round| round.on_click(move |_, _, cx| cloud.update(cx, |cloud, cx| cloud.exchange(cx))))
            .when(busy, |round| round.cursor_default().child(self.turning.sign(20., c)));
        let lines: Vec<Div> = journal.iter().take(4).map(|line| told(line, c)).collect();
        let more = quiet_link("journal", t("sync.journal"), c).on_click(cx.listener(move |this, _, window, cx| {
            this.layer.close(window, cx);
            kit.settings(Topic::Dropbox, window, cx);
        }));
        let act = if self.asks {
            let no = cx.listener(|this, _: &ClickEvent, _, cx| {
                this.asks = false;
                cx.notify();
            });
            way_out(&self.kit, self.old, no, c)
        } else {
            let out = quiet_link("out", t("sync.out"), c).on_click(cx.listener(|this, _, _, cx| {
                this.asks = true;
                cx.notify();
            }));
            // Its words end where the line under them does.
            div().flex().items_center().justify_between().child(round).child(out.mr(px(-10.)))
        };
        sheet
            .child(head)
            .child(say(600., 15., 21., sentence).mt(px(4.)))
            .children(trouble)
            .child(act.mt(px(14.)))
            .child(div().mt(px(16.)).mb(px(12.)).h(px(1.)).bg(c.quiet.opacity(0.18)))
            .children(lines)
            .child(div().mt(px(8.)).ml(px(-10.)).flex().child(more))
    }
}

/// Signing in again takes a browser and a code, so nobody signs out by a slip of the hand. `old`: the program that was here before keeps
/// its sign-in in the same place.
fn way_out(kit: &Kit, old: bool, no: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static, c: &Colours) -> Div {
    let cloud = kit.cloud.clone();
    let how = |key: &str| say(500., 15., 21., t(key)).text_color(c.quiet);
    let yes = pill("really", t("sync.out"), c).on_click(move |_, _, cx| cloud.update(cx, |cloud, cx| cloud.leave(cx)));
    let no = lamp_button("stay", 34., c).px(px(16.)).child(say(700., 15., 18., t("sync.stay"))).on_click(no);
    div()
        .child(say(600., 15., 21., t("sync.out.ask")))
        .child(how("sync.out.how"))
        .children(old.then(|| how("sync.out.old")))
        .child(div().mt(px(10.)).flex().gap(px(8.)).child(yes).child(no))
}

/// A line of the journal: the time of today, the date of another day.
fn told(line: &Line, c: &Night) -> Div {
    let then = clock::local(line.at);
    let when = if then.date == clock::now().date { then.time() } else { format!("{:02}.{:02}", then.date % 100, then.date / 100 % 100) };
    let when = say(600., 14., 20., when).w(px(46.)).flex_none().text_color(c.quiet);
    div().flex().py(px(2.)).child(when).child(say(500., 14., 20., line.text.clone()).flex_1().min_w_0())
}

/// Words that lead somewhere, less than a button.
fn quiet_link(id: &'static str, words: SharedString, c: &Colours) -> Stateful<Div> {
    let (ground, text) = (c.quiet, c.text);
    div()
        .id(id)
        .h(px(30.))
        .px(px(10.))
        .flex_none()
        .rounded(px(15.))
        .flex()
        .items_center()
        .cursor_pointer()
        .text_color(c.quiet)
        .hover(move |s| s.bg(ground.opacity(0.14)).text_color(text))
        .child(say(600., 14., 18., words).whitespace_nowrap())
}

impl SyncSign {
    /// Invented books are exchanged with nobody. In the place of Dropbox stands the way back to the own ones, on every screen the same.
    fn way_home(&self, c: &Night) -> Stateful<Div> {
        let kit = self.kit.clone();
        let button = pill("home", t("sync.example.close"), c).px(px(13.)).child(glyph(CROSS, 16.));
        button.on_click(move |_, window, cx| kit.show_shelf(false, window, cx))
    }
}

impl Render for SyncSign {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = self.c;
        let place = div().relative().flex_none().w(px(self.room)).flex().justify_end();
        let model = self.kit.model.read(cx);
        if model.moving_in().is_some() {
            // The sign-in of the old program comes with its books. Until then nobody knows whether there is one.
            return place;
        } else if model.is_visited() {
            return place.child(self.way_home(&c));
        }
        let (account, busy, trouble, standing) = {
            let cloud = self.kit.cloud.read(cx);
            (cloud.account(), cloud.busy(), cloud.trouble().is_some(), cloud.standing())
        };
        let on_its_way = busy || account == Account::Checking;
        self.turning.go(on_its_way, window);
        let layer = self.layer.show(window, cx).map(|((), frame)| {
            let close = cx.listener(|this, _: &Close, window, cx| {
                this.layer.close(window, cx);
                cx.notify();
            });
            popover(frame, close).edge(Edge::End).gap(6.).child(self.sheet(&c, cx))
        });
        let (quiet, text) = (c.quiet, c.text);
        // Something has to be done, or did not work: a small lamp at the cloud, and the words are no longer quiet.
        let calls = trouble || account == Account::Refused;
        let sign = match () {
            _ if on_its_way || self.turning.goes() => self.turning.sign(SIGN, &c).into_any_element(),
            _ if calls => {
                div().relative().child(glyph(CLOUD, SIGN)).child(at(14., 1.).size(px(8.)).rounded(px(4.)).bg(c.lamp)).into_any_element()
            }
            // The tick stands in the cloud only when everything is the same here and there.
            _ => glyph(if account == Account::In { SYNC } else { CLOUD }, SIGN).into_any_element(),
        };
        // While a round goes on the lamp says so, and the words stay what they were: a round comes with every start and every book that is
        // left, and nothing shall jump then.
        let words = match account {
            Account::Refused => t("sync.refused"),
            Account::In if trouble => t("sync.trouble"),
            _ => standing,
        };
        let wide = width_of(&words, cx);
        let sign = div()
            .id("sync")
            .h(px(34.))
            .px(px(AIR))
            .rounded(px(17.))
            .occlude()
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(APART))
            .text_color(if calls || self.layer.is_open() { text } else { quiet })
            .when(self.layer.is_open(), |sign| sign.bg(quiet.opacity(0.12)))
            .hover(move |s| s.bg(quiet.opacity(0.12)).text_color(text))
            .child(sign)
            .child(say(LETTERS.0, LETTERS.1, 18., words).whitespace_nowrap().min_w(px(wide)))
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.layer.is_open() {
                    (this.why, this.asks) = (None, false);
                }
                this.layer.toggle((), Spot::Below, window, cx);
                cx.notify();
            }));
        place.child(sign).children(layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{check, headless};
    use std::prelude::v1::test;

    /// Whatever the sign says has room in it, so nothing beside it ever moves; and it is not wider than it has to be.
    #[test]
    fn everything_that_the_sign_says_has_room() {
        headless(async |cx| {
            cx.update(|cx| {
                let free = room_of_sign(cx) - SIGN - APART - 2. * AIR;
                let mut said: Vec<SharedString> = SAYS.iter().map(|key| t(key)).collect();
                said.extend(["9:05", "20:14", "23:58"].map(|time| fill("cloud.last.time", &[("time", time)])));
                let days = [20260101, 20260228, 20260930, 20261111, 20261231];
                said.extend(days.map(|day| fill("cloud.last.day", &[("day", &numbers::day_month(day))])));
                said.push(fill("cloud.last.year", &[("year", "2025")]));
                let wide: Vec<f32> = said.iter().map(|words| width_of(words, cx)).collect();
                check!(wide.iter().all(|wide| *wide <= free), "{free} for {wide:?}");
                check!(wide.iter().any(|wide| *wide > free - 8.), "{free} is more than anybody needs: {wide:?}");
                // One minute later the words stand where they stood.
                check!(width_of("11:11", cx) == width_of("20:08", cx), "the figures move the sign");
                // The way back from the example stands in the same room: words of a button, its sign, the air at both ends.
                let home = Face::Sans.width(600., &t("sync.example.close"), cx) * 15. + 6. + 16. + 26.;
                check!(home <= room_of_sign(cx), "{home} for the way back");
                Ok(())
            })
        });
    }
}

/// Signing in, in three steps under each other: open the browser, copy the code, paste it here. And the way out.
pub struct SignIn {
    kit: Kit,
    c: Night,
    code: Entity<Field>,
    turning: Turning,
    /// Whether to sign out really, and the old program with this one.
    asks: bool,
    old: bool,
    _heard: [Subscription; 2],
}

/// How a step stands.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Done,
    Now,
    Later,
}

impl SignIn {
    pub fn new(kit: &Kit, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let c = night(0);
        let code = cx.new(|cx| Field::new(t("sync.code"), field_look(&c), cx));
        cx.new(|cx| {
            let heard = [
                cx.observe(&kit.cloud, |_, _, cx| cx.notify()),
                cx.subscribe_in(&code, window, |this: &mut Self, _, event: &FieldEvent, window, cx| match event {
                    FieldEvent::Enter => this.give(window, cx),
                    // The steps follow what is written.
                    FieldEvent::Changed(_) => cx.notify(),
                    _ => {}
                }),
            ];
            let old = start::has_old_program(kit.model.read(cx).data());
            Self { kit: kit.clone(), c, code, turning: Turning::new(), asks: false, old, _heard: heard }
        })
    }

    /// Whether it asks just now if somebody wants to sign out really.
    pub fn asks_out(&self) -> bool {
        self.asks
    }

    /// The same in the light of this frame.
    pub fn lit(this: &Entity<Self>, c: &Night, cx: &mut App) -> Entity<Self> {
        this.update(cx, |this, cx| {
            if this.c != *c {
                this.c = *c;
                this.code.update(cx, |code, cx| code.set_look(field_look(c), cx));
            }
        });
        this.clone()
    }

    /// The browser shows the page of Dropbox, and the field here waits for the code.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.kit.cloud.update(cx, |cloud, cx| cloud.ask_code(cx));
        self.code.update(cx, |field, cx| {
            field.set_text("", cx);
            field.focus(window, cx);
        });
    }

    fn give(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let code = self.code.read(cx).text();
        if code.trim().is_empty() {
            return;
        }
        // The field goes away now. It gives the keyboard back before, or the layer around it would think that somebody else has it, and close.
        self.code.update(cx, |field, cx| {
            field.leave(window, cx);
            field.set_text("", cx);
        });
        self.kit.cloud.update(cx, |cloud, cx| cloud.give_code(&code, cx));
    }

    /// A step: its number on a small disc, its words, and what belongs to it. The line leads on to the next one.
    fn step(&self, n: usize, stage: Stage, words: &str, more: Option<AnyElement>, c: &Night) -> Div {
        const R: f32 = 13.;
        let disc = div().size(px(2. * R)).flex_none().rounded(px(R)).flex().items_center().justify_center();
        let disc = match stage {
            Stage::Done => disc.bg(c.well).text_color(c.lamp).child(sign_on(24., CHECK, 15., 3.)),
            Stage::Now => disc.bg(c.lamp).text_color(c.ink).child(figure(17., 18., n.to_string())),
            Stage::Later => disc.border_1().border_color(c.quiet.opacity(0.5)).text_color(c.quiet).child(figure(17., 18., n.to_string())),
        };
        let line = (n < 3).then(|| div().w(px(1.)).flex_1().min_h(px(8.)).mt(px(4.)).mb(px(4.)).bg(c.quiet.opacity(0.3)));
        let ink = if stage == Stage::Now { c.text } else { c.quiet };
        div().flex().gap(px(12.)).child(div().flex().flex_col().items_center().child(disc).children(line)).child(
            div()
                .flex_1()
                .min_w_0()
                .pt(px(3.))
                .pb(px(if n < 3 { 20. } else { 0. }))
                .child(say(600., 15., 20., t(words)).text_color(ink))
                .children(more),
        )
    }
}

impl Render for SignIn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (c, account) = (self.c, self.kit.cloud.read(cx).account());
        self.turning.go(account == Account::Checking, window);
        if account == Account::In {
            let ask = |asks: bool| {
                cx.listener(move |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                    this.asks = asks;
                    cx.notify();
                })
            };
            return if self.asks {
                way_out(&self.kit, self.old, ask(false), &c)
            } else {
                div().flex().child(pill("out", t("sync.out"), &c).on_click(ask(true)))
            };
        }
        self.asks = false;
        let (asked, checks, written) =
            (account == Account::Asked, account == Account::Checking, !self.code.read(cx).text().trim().is_empty());
        let stages = match () {
            _ if checks => [Stage::Done, Stage::Done, Stage::Now],
            _ if asked && written => [Stage::Done, Stage::Done, Stage::Now],
            _ if asked => [Stage::Done, Stage::Now, Stage::Later],
            _ => [Stage::Now, Stage::Later, Stage::Later],
        };
        let open = {
            let ask = cx.listener(|this, _: &ClickEvent, window, cx| this.ask(window, cx));
            let row = div().mt(px(8.)).flex();
            match account {
                Account::Asked => Some(row.mt(px(2.)).ml(px(-10.)).child(quiet_link("in", t("sync.open.again"), &c).on_click(ask))),
                Account::Checking => None,
                _ => {
                    let words = t(if account == Account::Refused { "sync.again" } else { "sync.open" });
                    let button = lamp_button("in", 38., &c).px(px(18.)).child(say(700., 15., 20., words)).on_click(ask);
                    Some(row.child(button))
                }
            }
        };
        let code = match account {
            Account::Asked => {
                let field = div().flex_1().min_w_0().h(px(38.)).px(px(14.)).rounded(px(19.)).bg(c.floor).flex().items_center();
                let field = field.border_1().border_color(c.lamp.opacity(0.5)).cursor_text().child(self.code.clone());
                let inside = self.code.clone();
                let field = field.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    inside.update(cx, |field, cx| field.focus(window, cx));
                    window.prevent_default();
                });
                let words = say(700., 15., 20., t("sync.done"));
                let done = if written {
                    let done = lamp_button("done", 38., &c).px(px(18.)).child(words);
                    done.on_click(cx.listener(|this, _, window, cx| this.give(window, cx))).into_any_element()
                } else {
                    // There is nothing to give yet.
                    let done = div().h(px(38.)).px(px(18.)).flex_none().rounded(px(19.)).flex().items_center();
                    done.bg(c.quiet.opacity(0.1)).text_color(c.quiet.opacity(0.7)).child(words).into_any_element()
                };
                Some(div().mt(px(8.)).flex().items_center().gap(px(8.)).child(field).child(done))
            }
            Account::Checking => Some(
                div()
                    .mt(px(8.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .child(self.turning.sign(22., &c))
                    .child(say(600., 15., 20., t("sync.checking")).text_color(c.text)),
            ),
            _ => None,
        };
        div()
            .flex()
            .flex_col()
            .child(self.step(1, stages[0], "sync.step.open", open.map(IntoElement::into_any_element), &c))
            .child(self.step(2, stages[1], "sync.step.copy", None, &c))
            .child(self.step(3, stages[2], "sync.step.paste", code.map(IntoElement::into_any_element), &c))
    }
}
