//! The clouds as a person sees them: the sign in the bar of the window with its layer, and the way to sign in, which the settings show too.
//! What it all means is known by `cloud::Cloud`; here it is said and asked for. In a program that knows only Dropbox there is nothing to choose,
//! and it is called by its name everywhere.
//!
//! Both are views of their own with their own layer and field. They take the light of the screen they stand on, once in a frame:
//!
//! ```ignore
//! sync: Entity<SyncSign>                                         // SyncSign::new(&kit, window, cx)
//! .child(SyncSign::lit(&self.sync, c, cx))                       // in the bar: `extra` of `page`, the last thing of it
//! self.sync.update(cx, |sync, cx| sync.open(window, cx));        // somebody wanted something of a cloud
//! .child(SignIn::choice(&self.sign_in, c, cx))                   // which cloud it is about, in a trough
//! .child(SignIn::lit(&self.sign_in, c, cx))                      // on a page: the steps, or the way out for who is signed in
//! ```
use super::*;
use crate::{
    app::Topic,
    cloud::{Account, CloudEvent, Kind, Line, Sign},
    model::clock,
    play, start,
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

/// Everything that the sign says in the bar of the window, besides the time and the day of the last exchange. Then what only a program says
/// that knows two clouds, and what names one of them.
const SAYS: [&str; 5] = ["cloud.asked", "cloud.checking", "cloud.never", "sync.refused", "sync.trouble"];
const SAYS_OF_TWO: [&str; 3] = ["cloud.none", "cloud.asked.answer", "cloud.checking.answer"];
const SAYS_OF_ONE: [&str; 2] = ["sync.refused.of", "sync.trouble.of"];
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

/// All of this, where these clouds can be signed in to.
fn says(offered: &[Kind]) -> Vec<SharedString> {
    let of = |key: &'static str| offered.iter().map(move |cloud| names::fill_of(*cloud, key, &[]));
    let more: Vec<SharedString> = match offered.len() {
        1 => of("cloud.out").collect(),
        _ => SAYS_OF_TWO.into_iter().map(t).chain(SAYS_OF_ONE.into_iter().flat_map(of)).collect(),
    };
    SAYS.into_iter().map(t).chain(more).collect()
}

/// The width of the whole sign in the bar: that of the longest thing it can say, so whatever stands left of it never moves.
fn room_of_sign(offered: &[Kind], cx: &App) -> f32 {
    let days = (0..12).map(|month| fill("cloud.last.day", &[("day", &numbers::day_month(20260030 + (month + 1) * 100))]));
    let times = [fill("cloud.last.time", &[("time", "00:00")]), fill("cloud.last.year", &[("year", "2000")])];
    let all = says(offered).into_iter().chain(days).chain(times);
    all.map(|words| width_of(&words, cx)).fold(0., f32::max) + SIGN + APART + 2. * AIR
}

/// What the layer under the sign shows.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Shown {
    /// How the exchange goes with everybody that somebody is signed in to.
    Exchange,
    /// The steps to one cloud. `chooses`: he may say here which one, because nobody has said it before. `more`: he is signed in to another one.
    Steps { chooses: bool, more: bool },
}

/// `stand`: all clouds that this program knows. `connected`: how many of them somebody has signed in to, also when one asks for that once more.
/// `adds`: he wants the steps of the chosen one, though he is signed in to another.
fn shown(stand: &[(Kind, Account)], connected: usize, chosen: Kind, adds: bool) -> Shown {
    let more = stand.iter().any(|(_, account)| *account == Account::In);
    let wants_steps = adds && !stand.contains(&(chosen, Account::In));
    if more && !wants_steps {
        return Shown::Exchange;
    }
    Shown::Steps { chooses: stand.len() > 1 && !more && connected != 1, more }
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
    /// Whoever is signed in to one cloud wants the other one too, or has to sign in there once more: its steps are seen.
    adds: bool,
    /// The width it has in the bar, whatever it says.
    room: f32,
    /// The old program is here too, and signs out with this one.
    old: bool,
}

impl SyncSign {
    pub(super) fn is_open(&self) -> bool {
        self.layer.is_open()
    }

    pub fn new(kit: &Kit, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let sign_in = SignIn::new(kit, window, cx);
        cx.new(|cx| {
            cx.observe(&kit.cloud, |_, _, cx| cx.notify()).detach();
            cx.subscribe(&kit.cloud, |this: &mut Self, _, event: &CloudEvent, _| {
                if matches!(event, CloudEvent::SignedIn(_)) {
                    (this.why, this.adds) = (None, false);
                }
            })
            .detach();
            let room = room_of_sign(&kit.cloud.read(cx).offered(), cx);
            let old = start::has_old_program(kit.model.read(cx).data());
            Self {
                kit: kit.clone(),
                c: night(0),
                layer: Layer::new(cx),
                sign_in,
                turning: Turning::new(),
                why: None,
                asks: false,
                adds: false,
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
        self.begin(cx);
        self.layer.open((), Spot::Below, window, cx);
        cx.notify();
    }

    /// The same for somebody who wanted a thing that this cloud gives only to those it knows: a sentence that says so, and its steps.
    pub fn open_for(&mut self, cloud: Kind, why: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.open(window, cx);
        self.add(cloud, cx);
        self.why = Some(why);
    }

    /// What the layer shows first: how the exchange goes, or the steps of a cloud that waits for the browser just now.
    fn begin(&mut self, cx: &mut Context<Self>) {
        self.sign_in.update(cx, |sign_in, cx| sign_in.begin(None, cx));
        let account = self.kit.cloud.read(cx).account(self.sign_in.read(cx).cloud());
        (self.why, self.asks, self.adds) = (None, false, matches!(account, Account::Asked | Account::Checking));
    }

    /// The steps of this cloud.
    fn add(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        self.sign_in.update(cx, |sign_in, cx| sign_in.choose(cloud, cx));
        (self.why, self.asks, self.adds) = (None, false, true);
        cx.notify();
    }

    /// How it went, what can be done, the last lines of the journal; for somebody who is not signed in the way to that.
    fn sheet(&self, c: &Night, cx: &mut Context<Self>) -> Div {
        let sheet = sheet(c).w(px(368.)).px(px(22.)).pt(px(18.)).pb(px(18.)).flex().flex_col();
        let (clouds, chosen) = (self.kit.cloud.read(cx), self.sign_in.read(cx).cloud());
        let stand: Vec<(Kind, Account)> = clouds.offered().into_iter().map(|cloud| (cloud, clouds.account(cloud))).collect();
        match shown(&stand, clouds.connected().len(), chosen, self.adds) {
            Shown::Exchange => self.how_it_goes(sheet, c, cx),
            Shown::Steps { chooses, more } => self.way_in(chosen, chooses, more, sheet, c, cx),
        }
    }

    /// The steps to a cloud, and what they are good for.
    fn way_in(&self, cloud: Kind, chooses: bool, more: bool, sheet: Div, c: &Night, cx: &mut Context<Self>) -> Div {
        let clouds = self.kit.cloud.read(cx);
        let (account, trouble, connected) = (clouds.account(cloud), clouds.trouble(cloud), clouds.connected());
        let title = if chooses { t("sync.title") } else { names::name(cloud) };
        let about = match account {
            // What went wrong says enough: a code that was mistyped, for example.
            Account::Refused if trouble.is_some() => None,
            Account::Refused => Some(names::fill_of(cloud, "sync.why.again", &[])),
            _ => self.why.clone().or_else(|| (!more).then(|| t("sync.why"))),
        };
        // The places of one cloud go to the other with the first exchange, and nobody can take that back.
        let first = connected.into_iter().find(|other| *other != cloud && account != Account::Refused);
        let joins = first.map(|first| names::fill_of(first, "sync.join", &[]));
        let choice = chooses.then(|| div().mt(px(14.)).flex().child(SignIn::choice(&self.sign_in, c, cx)));
        let not_now = more.then(|| {
            quiet_link("not", t("sync.connect.not"), c).on_click(cx.listener(move |this, _, _, cx| {
                this.adds = false;
                this.kit.cloud.update(cx, |clouds, cx| clouds.call_off(cloud, cx));
                cx.notify();
            }))
        });
        sheet
            .child(figure(26., 28., title).text_color(c.title))
            .children(about.into_iter().chain(joins).map(|words| say(500., 15., 21., words).mt(px(4.)).text_color(c.quiet)))
            .children(trouble.map(|trouble| say(600., 15., 21., trouble).mt(px(6.)).text_color(c.lamp)))
            .children(choice)
            .child(div().mt(px(16.)).child(SignIn::lit(&self.sign_in, c, cx)))
            .children(not_now.map(|link| div().mt(px(12.)).ml(px(-10.)).mb(px(-4.)).flex().child(link)))
    }

    /// A cloud among several: its name, how it went there last, and what is wrong.
    fn line_of(&self, cloud: Kind, c: &Night, cx: &mut Context<Self>) -> Div {
        let clouds = self.kit.cloud.read(cx);
        let (account, trouble) = (clouds.account(cloud), clouds.trouble(cloud));
        let state = match account {
            Account::Refused => {
                let again = quiet_link("again", t("sync.again"), c).text_color(c.text).mr(px(-10.));
                again.on_click(cx.listener(move |this, _, _, cx| this.add(cloud, cx))).into_any_element()
            }
            _ => say(500., 15., 21., clouds.standing(cloud)).text_color(c.quiet).whitespace_nowrap().into_any_element(),
        };
        let name = say(700., 15., 21., names::name(cloud)).whitespace_nowrap();
        div()
            .mt(px(6.))
            .child(div().min_h(px(24.)).flex().items_center().justify_between().child(name).child(state))
            .children(trouble.map(|trouble| say(600., 14., 20., trouble).text_color(c.lamp)))
    }

    /// How the exchange goes with everybody that somebody is signed in to.
    fn how_it_goes(&self, sheet: Div, c: &Night, cx: &mut Context<Self>) -> Div {
        let clouds = self.kit.cloud.read(cx);
        let (connected, busy, journal) = (clouds.connected(), clouds.busy(), clouds.journal());
        let others: Vec<Kind> = clouds.offered().into_iter().filter(|cloud| !connected.contains(cloud)).collect();
        let only = match connected[..] {
            [only] => Some(only),
            _ => None,
        };
        let title = only.map_or_else(|| t("sync.title"), names::name);
        let state = match only {
            Some(cloud) => {
                let trouble = clouds.trouble(cloud).map(|trouble| say(600., 15., 21., trouble).mt(px(6.)).text_color(c.lamp));
                div().child(say(600., 15., 21., clouds.sentence(cloud)).mt(px(4.))).children(trouble)
            }
            None => div().mt(px(4.)).children(connected.into_iter().map(|cloud| self.line_of(cloud, c, cx)).collect::<Vec<_>>()),
        };
        let (cloud, kit) = (self.kit.cloud.clone(), self.kit.clone());
        // While a round goes on its button is as wide as before: the hand is still on it.
        let wide = Face::Sans.width(600., &t("sync.now"), cx) * 15. + 28.;
        let round = pill("round", t(if busy { "sync.busy" } else { "sync.now" }), c)
            .min_w(px(wide.ceil()))
            .justify_center()
            .when(!busy, |round| round.on_click(move |_, _, cx| cloud.update(cx, |cloud, cx| cloud.exchange(cx))))
            .when(busy, |round| round.cursor_default().child(self.turning.sign(20., c)));
        let last = &journal[..journal.len().min(4)];
        // The times stand in a column as wide as the widest of them.
        let wide = last.iter().map(|line| Face::Sans.width(600., &when(line), cx) * 14.).fold(38., f32::max) + 8.;
        let lines: Vec<Div> = last.iter().map(|line| told(line, wide, c)).collect();
        let more = quiet_link("journal", t("sync.journal"), c).on_click(cx.listener(move |this, _, window, cx| {
            this.layer.close(window, cx);
            kit.settings(Topic::Clouds, window, cx);
        }));
        // Every other cloud that this program knows.
        let add = others.into_iter().map(|cloud| {
            let words = names::fill_of(cloud, "sync.connect", &[]);
            quiet_link("connect", words, c).on_click(cx.listener(move |this, _, _, cx| this.add(cloud, cx)))
        });
        let links = div().mt(px(8.)).ml(px(-10.)).flex().flex_col().items_start().child(more).children(add.collect::<Vec<_>>());
        let act = match only {
            Some(cloud) if self.asks => {
                let no = cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.asks = false;
                    cx.notify();
                });
                way_out(&self.kit, cloud, self.old, no, c, cx)
            }
            // With several the settings know which one is meant.
            only => {
                let out = only.map(|_| {
                    // Its words end where the line under them does.
                    quiet_link("out", t("sync.out"), c).mr(px(-10.)).on_click(cx.listener(|this, _, _, cx| {
                        this.asks = true;
                        cx.notify();
                    }))
                });
                div().flex().items_center().justify_between().child(round).children(out)
            }
        };
        sheet
            .child(figure(26., 28., title).text_color(c.title))
            .child(state)
            .child(act.mt(px(14.)))
            .child(div().mt(px(16.)).mb(px(12.)).h(px(1.)).bg(c.quiet.opacity(0.18)))
            .children(lines)
            .child(links)
    }
}

/// Signing in again takes a browser and maybe a code, so nobody signs out by a slip of the hand. `old`: the program that was here before
/// keeps its sign-in to Dropbox in the same place.
fn way_out(kit: &Kit, cloud: Kind, old: bool, no: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static, c: &Colours, cx: &App) -> Div {
    let clouds = kit.cloud.clone();
    let stays = clouds.read(cx).connected().into_iter().find(|other| *other != cloud);
    let how = |words: SharedString| say(500., 15., 21., words).text_color(c.quiet);
    let yes = pill("really", t("sync.out"), c).on_click(move |_, _, cx| clouds.update(cx, |clouds, cx| clouds.leave(cloud, cx)));
    let no = lamp_button("stay", 34., c).px(px(16.)).child(say(700., 15., 18., t("sync.stay"))).on_click(no);
    div()
        .child(say(600., 15., 21., names::fill_of(cloud, "sync.out.ask", &[])))
        .child(how(stays.map_or_else(|| t("sync.out.how"), |other| names::fill_of(other, "sync.out.how.other", &[]))))
        .children((old && cloud == Kind::Dropbox).then(|| how(t("sync.out.old"))))
        .child(div().mt(px(10.)).flex().gap(px(8.)).child(yes).child(no))
}

/// When a line of the journal was written: the time of today, the date of another day.
fn when(line: &Line) -> SharedString {
    let then = clock::local(line.at);
    if then.date == clock::now().date { then.time().into() } else { numbers::day_month_short(then.date) }
}

fn told(line: &Line, wide: f32, c: &Night) -> Div {
    let when = say(600., 14., 20., when(line)).w(px(wide)).flex_none().whitespace_nowrap().text_color(c.quiet);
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
        // Something has to be done, or did not work: a small lamp at the cloud, and the words are no longer quiet. While a round goes on the
        // lamp says so, and the words stay what they were: a round comes with every start and every book that is left, and nothing shall jump
        // then.
        let Sign { words, busy, calls, tick } = self.kit.cloud.read(cx).sign();
        self.turning.go(busy, window);
        let layer = self.layer.show(window, cx).map(|((), frame)| {
            let close = cx.listener(|this, _: &Close, window, cx| {
                this.layer.close(window, cx);
                cx.notify();
            });
            popover(frame, close).edge(Edge::End).gap(6.).child(self.sheet(&c, cx))
        });
        let (quiet, text) = (c.quiet, c.text);
        let sign = match () {
            _ if busy || self.turning.goes() => self.turning.sign(SIGN, &c).into_any_element(),
            _ if calls => {
                div().relative().child(glyph(CLOUD, SIGN)).child(at(14., 1.).size(px(8.)).rounded(px(4.)).bg(c.lamp)).into_any_element()
            }
            // The tick stands in the cloud only when everything is the same here and there.
            _ => glyph(if tick { SYNC } else { CLOUD }, SIGN).into_any_element(),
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
                    this.begin(cx);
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

    #[test]
    fn the_layer_shows_the_exchange_or_the_steps_to_the_cloud_that_is_meant() {
        use Account::*;
        let (dropbox, drive) = (Kind::Dropbox, Kind::Drive);
        let of = |here: Account, there: Account| [(dropbox, here), (drive, there)];
        let steps = |chooses: bool, more: bool| Shown::Steps { chooses, more };
        // A program that knows only Dropbox has nothing to choose.
        for (account, connected) in [(Out, 0), (Asked, 0), (Checking, 0), (Refused, 1)] {
            assert_eq!(shown(&[(dropbox, account)], connected, dropbox, false), steps(false, false), "{account:?}");
        }
        assert_eq!(shown(&[(dropbox, In)], 1, dropbox, false), Shown::Exchange);
        // Nobody anywhere: he chooses, and goes on choosing while the browser is open.
        for (here, there) in [(Out, Out), (Asked, Out), (Out, Asked), (Out, Checking)] {
            assert_eq!(shown(&of(here, there), 0, drive, false), steps(true, false), "{here:?} {there:?}");
        }
        // One that asks for a new sign-in is meant, whatever is chosen; of two he says which.
        assert_eq!(shown(&of(Refused, Out), 1, dropbox, false), steps(false, false));
        assert_eq!(shown(&of(Asked, Out), 1, dropbox, false), steps(false, false));
        assert_eq!(shown(&of(Refused, Refused), 2, drive, false), steps(true, false));
        // In one of them: the exchange, until he wants the other one too or has to sign in there once more, and after that again.
        for there in [Out, Asked, Checking, Refused] {
            assert_eq!(shown(&of(In, there), 1, drive, false), Shown::Exchange, "{there:?}");
            assert_eq!(shown(&of(In, there), 1, drive, true), steps(false, true), "{there:?}");
        }
        assert_eq!((shown(&of(In, In), 2, drive, true), shown(&of(In, Out), 1, dropbox, true)), (Shown::Exchange, Shown::Exchange));
    }

    /// Whatever the sign says has room in it, so nothing beside it ever moves; and it is not wider than it has to be.
    #[test]
    fn everything_that_the_sign_says_has_room() {
        headless(async |cx| {
            cx.update(|cx| {
                for offered in [&[Kind::Dropbox][..], &Kind::ALL] {
                    let free = room_of_sign(offered, cx) - SIGN - APART - 2. * AIR;
                    let mut said = says(offered);
                    said.extend(["9:05", "20:14", "23:58"].map(|time| fill("cloud.last.time", &[("time", time)])));
                    let days = [20260101, 20260228, 20260930, 20261111, 20261231];
                    said.extend(days.map(|day| fill("cloud.last.day", &[("day", &numbers::day_month(day))])));
                    said.push(fill("cloud.last.year", &[("year", "2025")]));
                    let wide: Vec<f32> = said.iter().map(|words| width_of(words, cx)).collect();
                    check!(wide.iter().all(|wide| *wide <= free), "{free} for {wide:?}");
                    check!(wide.iter().any(|wide| *wide > free - 8.), "{free} is more than anybody needs: {wide:?}");
                    // The way back from the example stands in the same room: words of a button, its sign, the air at both ends.
                    let home = Face::Sans.width(600., &t("sync.example.close"), cx) * 15. + 6. + 16. + 26.;
                    check!(home <= room_of_sign(offered, cx), "{home} for the way back");
                }
                // One minute later the words stand where they stood.
                check!(width_of("11:11", cx) == width_of("20:08", cx), "the figures move the sign");
                Ok(())
            })
        });
    }
}

/// Signing in, in steps under each other: open the browser, allow it there. Dropbox shows a code then that is copied and pasted here, Google
/// sends its answer by itself. And the way out.
pub struct SignIn {
    kit: Kit,
    c: Night,
    /// The cloud it is about, and the ground under its name in the trough: its left edge and its width.
    cloud: Kind,
    under: Option<Ease<(f32, f32)>>,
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
            let (kit, turning) = (kit.clone(), Turning::new());
            Self { kit, c, cloud: Kind::Dropbox, under: None, code, turning, asks: false, old, _heard: heard }
        })
    }

    /// The cloud it is about.
    pub fn cloud(&self) -> Kind {
        self.cloud
    }

    pub fn choose(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        (self.cloud, self.asks) = (cloud, false);
        cx.notify();
    }

    /// The next one in the trough, or the one before.
    pub fn next(&mut self, forward: bool, cx: &mut Context<Self>) {
        let all = self.kit.cloud.read(cx).offered();
        let now = all.iter().position(|cloud| *cloud == self.cloud).unwrap_or(0);
        let to = if forward { now + 1 } else { now.wrapping_sub(1) };
        all.get(to).into_iter().for_each(|cloud| self.choose(*cloud, cx));
    }

    /// Which cloud it is about at first: the one that is wanted, or that waits for the browser just now, or that asks for a new sign-in, or
    /// that somebody is signed in to.
    pub fn begin(&mut self, wanted: Option<Kind>, cx: &mut Context<Self>) {
        const FIRST: [&[Account]; 3] = [&[Account::Asked, Account::Checking], &[Account::Refused], &[Account::In]];
        let clouds = self.kit.cloud.read(cx);
        let stands = |accounts: &[Account]| clouds.offered().into_iter().find(|cloud| accounts.contains(&clouds.account(*cloud)));
        let first = wanted.or_else(|| FIRST.into_iter().find_map(stands)).unwrap_or(self.cloud);
        // Whoever sees it first does not see it glide.
        self.under = None;
        self.choose(first, cx);
    }

    /// The clouds in a trough, where there are several: a press chooses the one it is about, and one that somebody is signed in to has a tick.
    pub fn choice(this: &Entity<Self>, c: &Night, cx: &mut App) -> Div {
        this.update(cx, |this, cx| this.trough(c, cx))
    }

    /// As high as those of the settings, see `settings::parts`.
    fn trough(&mut self, c: &Night, cx: &mut Context<Self>) -> Div {
        const WORD: f32 = 32.;
        const BESIDE: f32 = 14.;
        const RIM: f32 = 3.;
        /// The tick, and the room behind it.
        const TICK: (f32, f32) = (14., 6.);
        let clouds = self.kit.cloud.read(cx);
        let all: Vec<(Kind, SharedString, bool)> =
            clouds.offered().into_iter().map(|cloud| (cloud, names::name(cloud), clouds.account(cloud) == Account::In)).collect();
        let wide = |(_, name, is_in): &(Kind, SharedString, bool)| {
            let tick = if *is_in { TICK.0 + TICK.1 } else { 0. };
            (Face::Sans.width(700., name, cx) * 15. + 2. * BESIDE + tick).round()
        };
        let wide: Vec<f32> = all.iter().map(wide).collect();
        let now = all.iter().position(|(cloud, ..)| *cloud == self.cloud).unwrap_or(0);
        let place = (RIM + wide[..now].iter().sum::<f32>(), wide[now]);
        let under = self.under.get_or_insert_with(|| Ease::new(place).time(Duration::from_millis(240)));
        under.to(place);
        let (x, w) = under.at;
        let word = |(n, (cloud, name, is_in)): (usize, (Kind, SharedString, bool))| {
            let (on, text) = (n == now, c.text);
            div()
                .id(("cloud", n))
                .relative()
                .w(px(wide[n]))
                .h(px(WORD))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(TICK.1))
                .cursor_pointer()
                .text_color(if on { text } else { c.quiet })
                .hover(move |s| s.text_color(text))
                .children(is_in.then(|| icon_on(24., CHECK, TICK.0, 3., c.lamp, false)))
                .child(steady(on, name))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(cloud, cx)))
        };
        let words: Vec<_> = all.into_iter().enumerate().map(word).collect();
        let trough = div().relative().flex_none().p(px(RIM)).rounded(px(WORD / 2. + RIM)).bg(c.floor.opacity(0.55)).flex();
        trough.child(at(x, RIM).w(px(w)).h(px(WORD)).rounded(px(WORD / 2.)).bg(c.well)).children(words)
    }

    /// Somebody writes the code of Dropbox: the keys belong to it.
    pub fn is_typing(&self, window: &Window, cx: &App) -> bool {
        self.code.read(cx).is_focused(window)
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

    /// The browser shows the page of the cloud. For Dropbox the field here waits for the code.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cloud = self.cloud;
        self.kit.cloud.update(cx, |clouds, cx| clouds.sign_in(cloud, cx));
        if cloud == Kind::Dropbox {
            self.code.update(cx, |field, cx| {
                field.set_text("", cx);
                field.focus(window, cx);
            });
        }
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
    fn step(&self, (n, of): (usize, usize), stage: Stage, words: SharedString, more: Option<Div>, c: &Night) -> Div {
        const R: f32 = 13.;
        let disc = div().size(px(2. * R)).flex_none().rounded(px(R)).flex().items_center().justify_center();
        let disc = match stage {
            Stage::Done => disc.bg(c.well).text_color(c.lamp).child(sign_on(24., CHECK, 15., 3.)),
            Stage::Now => disc.bg(c.lamp).text_color(c.ink).child(figure(17., 18., n.to_string())),
            Stage::Later => disc.border_1().border_color(c.quiet.opacity(0.5)).text_color(c.quiet).child(figure(17., 18., n.to_string())),
        };
        let line = (n < of).then(|| div().w(px(1.)).flex_1().min_h(px(8.)).mt(px(4.)).mb(px(4.)).bg(c.quiet.opacity(0.3)));
        let ink = if stage == Stage::Now { c.text } else { c.quiet };
        div().flex().gap(px(12.)).child(div().flex().flex_col().items_center().child(disc).children(line)).child(
            div()
                .flex_1()
                .min_w_0()
                .pt(px(3.))
                .pb(px(if n < of { 20. } else { 0. }))
                .child(say(600., 15., 20., words).text_color(ink))
                .children(more),
        )
    }

    /// Under a step: the lamp goes round, and words say what for.
    fn waits(&self, words: SharedString, c: &Night) -> Div {
        let words = say(600., 15., 20., words).text_color(c.text);
        div().mt(px(8.)).h(px(24.)).flex().items_center().gap(px(9.)).child(self.turning.sign(22., c)).child(words)
    }

    /// Dropbox wants its code here.
    fn field(&self, written: bool, c: &Night, cx: &mut Context<Self>) -> Div {
        let field = div().flex_1().min_w_0().h(px(38.)).px(px(14.)).rounded(px(19.)).bg(c.floor).flex().items_center();
        let field = field.border_1().border_color(c.lamp.opacity(0.5)).cursor_text().child(self.code.clone());
        let inside = self.code.clone();
        let field = field.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            inside.update(cx, |field, cx| field.focus(window, cx));
            window.prevent_default();
        });
        let words = say(700., 15., 20., t("sync.done"));
        let done = if written {
            let done = lamp_button("done", 38., c).px(px(18.)).child(words);
            done.on_click(cx.listener(|this, _, window, cx| this.give(window, cx))).into_any_element()
        } else {
            // There is nothing to give yet.
            let done = div().h(px(38.)).px(px(18.)).flex_none().rounded(px(19.)).flex().items_center();
            done.bg(c.quiet.opacity(0.1)).text_color(c.quiet.opacity(0.7)).child(words).into_any_element()
        };
        div().mt(px(8.)).flex().items_center().gap(px(8.)).child(field).child(done)
    }
}

impl Render for SignIn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (c, cloud) = (self.c, self.cloud);
        let account = self.kit.cloud.read(cx).account(cloud);
        // The browser sends its answer by itself: until then the lamp goes round, but not behind his back while he is over there.
        let here = window.is_window_active() || play::playing();
        let listens = here && cloud == Kind::Drive && account == Account::Asked;
        self.turning.go(account == Account::Checking || listens, window);
        if let Some(under) = &mut self.under {
            step(window, &mut [under]);
        }
        if account == Account::In {
            let ask = |asks: bool| {
                cx.listener(move |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                    this.asks = asks;
                    cx.notify();
                })
            };
            return if self.asks {
                way_out(&self.kit, cloud, self.old, ask(false), &c, cx)
            } else {
                div().flex().child(pill("out", t("sync.out"), &c).on_click(ask(true)))
            };
        }
        self.asks = false;
        let (asked, checks, written) =
            (account == Account::Asked, account == Account::Checking, !self.code.read(cx).text().trim().is_empty());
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
        let begun = asked || checks;
        let first = (if begun { Stage::Done } else { Stage::Now }, names::fill_of(cloud, "sync.step.open", &[]), open);
        let steps = match cloud {
            Kind::Dropbox => {
                let (copy, paste) = match begun {
                    true if checks || written => (Stage::Done, Stage::Now),
                    true => (Stage::Now, Stage::Later),
                    false => (Stage::Later, Stage::Later),
                };
                let code = match account {
                    Account::Asked => Some(self.field(written, &c, cx)),
                    Account::Checking => Some(self.waits(t("sync.checking"), &c)),
                    _ => None,
                };
                vec![first, (copy, t("sync.step.copy"), None), (paste, t("sync.step.paste"), code)]
            }
            Kind::Drive => {
                let answer = begun.then(|| self.waits(t(if checks { "cloud.checking.answer" } else { "cloud.asked.answer" }), &c));
                vec![first, (if begun { Stage::Now } else { Stage::Later }, t("sync.step.allow"), answer)]
            }
        };
        let count = steps.len();
        let steps = steps.into_iter().enumerate().map(|(n, (stage, words, more))| self.step((n + 1, count), stage, words, more, &c));
        div().flex().flex_col().children(steps.collect::<Vec<_>>())
    }
}
