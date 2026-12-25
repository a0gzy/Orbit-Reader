//! The clouds: how it stands with the one that is chosen, a round now, signing in, what is exchanged, and what happened.
use super::{
    parts::{gap, line, quiet},
    *,
};
use crate::{
    cloud::{Account, Kind},
    model::clock,
};

/// Height of a line of the journal.
const ROW: f32 = 32.;
/// The orbit of the devices: how far its middle is under the top of the column, and how large it is. A device on it.
const ORBIT: (f32, f32) = (132., 104.);
const DEVICE: f32 = 58.;
/// Phone, tablet and computer, in the order of the words in `ui.devices`: the place on the orbit in degrees, and the sign.
const DEVICES: [(f32, &str); 3] = [
    (130., "M8 3.5H16A1.5 1.5 0 0 1 17.5 5V19A1.5 1.5 0 0 1 16 20.5H8A1.5 1.5 0 0 1 6.5 19V5A1.5 1.5 0 0 1 8 3.5ZM11 17.5H13"),
    (10., "M5.5 3.5H18.5A1.5 1.5 0 0 1 20 5V19A1.5 1.5 0 0 1 18.5 20.5H5.5A1.5 1.5 0 0 1 4 19V5A1.5 1.5 0 0 1 5.5 3.5ZM10.5 17.5H13.5"),
    (250., "M5 5H19A1 1 0 0 1 20 6V15.5H4V6A1 1 0 0 1 5 5ZM2.5 18.8H21.5"),
];

impl Settings {
    fn own_field(&self, field: &Entity<Field>, wide: f32, c: &Night) -> Div {
        let (inside, floor, quiet) = (field.clone(), c.floor, c.quiet);
        let area = div()
            .id(("field", field.entity_id()))
            .w(px(wide))
            .h(px(36.))
            .px(px(14.))
            .rounded(px(18.))
            .bg(floor.opacity(0.7))
            .border_1()
            .border_color(quiet.opacity(0.2))
            .hover(move |s| s.border_color(quiet.opacity(0.45)))
            .cursor_text()
            .flex()
            .items_center()
            .child(div().flex_1().min_w_0().child(field.clone()))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                inside.update(cx, |field, cx| field.focus(window, cx));
                window.prevent_default();
            });
        div().flex_none().child(area)
    }

    /// What belongs to every cloud stands at the same place whichever is chosen: nothing moves when another one is.
    pub(super) fn clouds(&mut self, c: &Night, cx: &mut Context<Self>) -> Div {
        let chosen = self.sign_in.read(cx).cloud();
        let dropbox = chosen == Kind::Dropbox;
        let (account, busy, sentence, trouble, other_key, several, first) = {
            let clouds = self.kit.cloud.read(cx);
            let first = clouds.connected().into_iter().find(|other| *other != chosen);
            let other_key = dropbox && clouds.knows_another_key();
            let several = clouds.offered().len() > 1;
            (clouds.account(chosen), clouds.busy(), clouds.sentence(chosen), clouds.trouble(chosen), other_key, several, first)
        };
        if self.kit.model.read(cx).moving_in().is_some() {
            // The sign-in of the old program comes with its books: until then there is nothing to say and nothing to press.
            return div()
                .child(title(26., 36., t("library.moving")).text_color(c.text))
                .child(quiet(t("settings.clouds.moving"), c).mt(px(4.)));
        }
        let set = prefs(cx).cloud.clone();
        let cloud = self.kit.cloud.clone();
        // The question whether to sign out really has the whole width: nobody exchanges in the middle of it.
        let round = (account == Account::In && !self.sign_in.read(cx).asks_out()).then(|| {
            let words = say(700., 17., 22., t("sync.now"));
            let button = lamp_button("round", 46., c).px(px(26.)).child(words);
            if busy { button.opacity(0.5) } else { button.on_click(move |_, _, cx| cloud.update(cx, |cloud, cx| cloud.exchange(cx))) }
        });
        let sign_in = SignIn::lit(&self.sign_in, c, cx);
        let choice = several.then(|| div().mb(px(16.)).flex().child(SignIn::choice(&self.sign_in, c, cx)));
        // The places of one cloud go to the other with the first exchange, and nobody can take that back.
        let joins = first.filter(|_| !matches!(account, Account::In | Account::Refused));
        let joins = joins.map(|first| quiet(names::fill_of(first, "sync.join", &[]), c).mt(px(4.)));
        let auto =
            self.toggle("rounds", ("settings.rounds", Some("settings.rounds.about")), set.auto, c, |prefs, on| prefs.cloud.auto = on);
        let moon = dropbox
            .then(|| self.toggle("moon", ("settings.moon", Some("settings.moon.about")), set.moon, c, |prefs, on| prefs.cloud.moon = on));
        // What is exchanged, and when, is a question only after somebody has signed in.
        let exchange = (account == Account::In).then(|| div().child(auto).children(moon).child(gap(c)));
        let folded = self.glides.at("key", (if self.unfolded { 1. } else { 0. }, 0.)).0;
        let key = {
            let (quiet_, text) = (c.quiet, c.text);
            let head = div()
                .id("own-key")
                .h(px(36.))
                .flex()
                .items_center()
                .gap(px(7.))
                .cursor_pointer()
                .text_color(quiet_)
                .hover(move |s| s.text_color(text))
                .child(say(600., 16., 20., t("settings.key")))
                .child(glyph(if self.unfolded { CHEVRON } else { AFTER }, 16.))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.unfolded = !this.unfolded;
                    cx.notify();
                }));
            let inside = div()
                .h(px(92. * folded))
                .overflow_hidden()
                .opacity(folded)
                .child(quiet(t("settings.key.about"), c))
                .child(div().mt(px(8.)).child(self.own_field(&self.key, 400., c)));
            div().child(head).children((folded > 0.).then_some(inside))
        };
        let place = if dropbox {
            div()
                .child(line(t("settings.root"), self.own_field(&self.root, 220., c), c))
                .child(quiet(t("settings.root.about"), c).mb(px(6.)))
                .child(key)
        } else {
            div().pt(px(10.)).child(quiet(t("settings.drive.about"), c))
        };
        div()
            .children(choice)
            .child(title(26., 36., sentence).text_color(c.text))
            .children(joins)
            .children(trouble.map(|trouble| say(500., 16., 22., trouble).mt(px(4.)).text_color(c.lamp)))
            .children(other_key.then(|| quiet(t("settings.key.other"), c).mt(px(4.))))
            // Signing in takes the whole width: a code is long. The way out stands beside the button of the round.
            .child(div().mt(px(14.)).flex().items_center().gap(px(12.)).children(round).child(div().flex_1().min_w_0().child(sign_in)))
            .child(div().h(px(14.)))
            .child(gap(c))
            .children(exchange)
            .child(place)
    }

    /// The devices of a reader on one orbit around the cloud, and below them what happened.
    pub(super) fn around(&mut self, wide: f32, high: f32, c: &Night, cx: &mut Context<Self>) -> Div {
        let clouds = self.kit.cloud.read(cx);
        let (connected, busy, empty) = (clouds.connected(), clouds.busy(), clouds.journal().is_empty());
        let somebody = connected.iter().any(|cloud| clouds.account(*cloud) == Account::In);
        let calls = connected.iter().any(|cloud| clouds.account(*cloud) != Account::In || clouds.trouble(*cloud).is_some());
        // With one everybody knows which it is.
        let named = if connected.len() > 1 { connected } else { Vec::new() };
        let ((y, r), x, here) = (ORBIT, wide / 2., DEVICES[2].0);
        // While a round goes on the lamp goes from this computer to the others and back, as often as it takes.
        if busy && !self.exchange.moving() {
            self.exchange.set(0.);
            self.exchange.to(1.);
        }
        let mut drawn = Drawing::new();
        if somebody {
            drawn.line(&circle(x, y, r), 1.4, c.line.opacity(0.55));
        } else {
            drawn.dashed(&circle(x, y, r), 1.4, 5., c.line.opacity(0.5));
        }
        if self.exchange.moving() {
            let lamp = here + 360. * self.exchange.at;
            for (n, share) in [0.12, 0.2, 0.34, 0.6].into_iter().enumerate() {
                let to = lamp - 14. * (3 - n) as f32;
                drawn.line(&arc(x, y, r, to - 14., to), 3., c.lamp.opacity(share));
            }
            let at = pt(x, y, r, lamp);
            drawn.dot(at, 13., c.lamp.opacity(0.25)).dot(at, 5.5, c.lamp);
        }
        let device = |(n, (deg, sign)): (usize, (f32, &'static str))| {
            let ((a, b), mine) = (pt(x, y, r, deg), n == 2);
            let (ground, ink) = if mine { (c.well, c.title) } else { (c.shelf, c.quiet) };
            let round = at(a - DEVICE / 2., b - DEVICE / 2.).size(px(DEVICE)).rounded(px(DEVICE / 2.)).bg(ground).border_1();
            let round = round.border_color(c.quiet.opacity(if mine { 0.5 } else { 0.25 })).flex().items_center().justify_center();
            let word = say(600., 15., 20., pick("ui.devices", n)).text_color(if mine { c.text } else { c.quiet });
            // The words stand outside of the orbit.
            let word = at(if deg > 180. { a - DEVICE / 2. - 132. } else { a + DEVICE / 2. + 12. }, b - 10.).w(px(120.)).flex().child(word);
            let word = if deg > 180. { word.justify_end() } else { word };
            div().absolute().inset_0().child(round.child(icon_on(24., sign, 27., 1.6, ink, false))).child(word)
        };
        let same = somebody && !busy && !calls;
        let cloud = icon_on(24., if same { SYNC } else { CLOUD }, 62., 1.1, if somebody { c.title } else { c.quiet }, false);
        let shine = somebody.then(|| halo((x, y), 40., 170., c.glow.opacity(0.5)));
        // Under each other: beside them hang the devices.
        let named = named.into_iter().map(|cloud| say(600., 14., 18., names::name(cloud)).text_color(c.quiet));
        let named = at(x - r, y + 30.).w(px(2. * r)).flex().flex_col().items_center().children(named.collect::<Vec<_>>());
        let picture = div()
            .relative()
            .h(px(2. * y))
            .children(shine)
            .child(Rc::new(drawn).show())
            .child(at(x - 31., y - 33.).child(cloud))
            .child(named)
            .children(DEVICES.into_iter().enumerate().map(device).collect::<Vec<_>>());
        let below = if !somebody && empty {
            div().flex().justify_center().child(quiet(t("settings.clouds.why"), c))
        } else {
            self.journal(high - 2. * y - 14., c, cx)
        };
        div().child(picture).child(div().mt(px(14.)).child(below))
    }

    /// What happened, the newest first.
    pub(super) fn journal(&self, high: f32, c: &Night, cx: &mut Context<Self>) -> Div {
        let lines = self.kit.cloud.read(cx).journal();
        let today = clock::now().date;
        let (count, colours) = (lines.len(), *c);
        let make = cx.processor(move |_: &mut Self, range: Range<usize>, _, _| {
            let c = &colours;
            let one = |n: usize| {
                let (line, at) = (&lines[n], clock::local(lines[n].at));
                let when = if at.date == today { at.time().into() } else { numbers::day_time(at.date, &at.time()) };
                let when = say(600., 15., 20., when).w(px(130.)).flex_none().text_color(c.quiet);
                div().h_full().flex().items_center().child(when).child(say(500., 16., 20., line.text.clone()).flex_1().min_w_0().truncate())
            };
            range.map(|n| one(n).into_any_element()).collect::<Vec<_>>()
        });
        // Whole lines: the bar at the side tells that there are more, not half of a letter.
        let high = ((high - 48.) / ROW).floor() * ROW;
        let list = rows("journal", &self.scroll, count, ROW, make).bar(scroll_look(c)).w_full().h(px(high));
        let list = if count == 0 { quiet(t("settings.journal.none"), c).into_any_element() } else { list.into_any_element() };
        div().child(figure(26., 30., t("settings.journal")).text_color(c.text)).child(div().mt(px(14.)).child(list))
    }
}
