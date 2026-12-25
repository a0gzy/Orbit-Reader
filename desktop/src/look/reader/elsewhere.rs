//! A newer place of the open book from another device. The page never turns under the hands: a line at the foot of it asks once and quietly,
//! and it stays there, with the bars and without them, until somebody has said yes or no, or until the question has answered itself. On
//! the horizon a small light stands where the other device is. Afterwards the way back stands where it stands after every jump.
//!
//! Who does not want to be asked (`prefs.reading.ask_places`) goes there at once, and the same line tells about it.
use super::{horizon::SIDE, *};
use crate::model::{Device, Elsewhere};
use std::collections::HashMap;

/// The line in the sketch: its top and height. Between the chapters on the horizon and the bar nothing else has so much room.
const TOP: f32 = 778.;
const HIGH: f32 = 44.;
/// The percent under the lamp keeps so much room on both sides.
const PERCENT: f32 = 46.;
/// So long the line tells that the book was opened somewhere else.
const TOLD: Duration = Duration::from_secs(9);

// The devices, on the grid of 24.
const PHONE: &str = "M8 3.5H16V20.5H8ZM11 17.6H13";
const TABLET: &str = "M5 3.5H19V20.5H5ZM10.8 17.6H13.2";
const COMPUTER: &str = "M3.5 5H20.5V16H3.5ZM8.5 20H15.5M12 16V20";

/// What the line says about a place on another device.
#[derive(Clone, Copy, PartialEq)]
enum Said {
    /// It waits for an answer. `ahead`: somebody has read on there, not gone back.
    Asks { ahead: bool },
    /// The book was opened there without a question.
    Went,
}

/// The state of the line. Its words stay while it goes.
pub struct News {
    place: Option<(Elsewhere, Said)>,
    pub seen: Ease,
    /// The middle of the line: it stands beside the percent under the lamp, not over it. And its width.
    pub x: Glide,
    width: f32,
    /// Where this computer was before the place of another device was taken, as far as the way back was offered already.
    offered: HashMap<usize, Place>,
    leaving: Option<Task<()>>,
}

impl Default for News {
    fn default() -> Self {
        // It does not jump into the eye of somebody who has just come: first the page, then the line.
        let seen = Ease::new(0.).time(Duration::from_millis(560)).curve(|t| curve::out(((t - 0.4) / 0.6).max(0.)));
        Self { place: None, seen, x: Glide::new(room().w / 2., 9.), width: 0., offered: HashMap::new(), leaving: None }
    }
}

impl News {
    /// The place on the other device, as long as it is asked about.
    pub fn there(&self) -> Option<Elsewhere> {
        self.place.filter(|(_, said)| matches!(said, Said::Asks { .. }) && self.seen.target() > 0.).map(|(place, _)| place)
    }

    /// The line is there, or on its way.
    pub fn is_open(&self) -> bool {
        self.seen.target() > 0.
    }

    /// How much is seen of a small word on the ground at this place: under the line nothing, or half of it would look out.
    pub fn leaves(&self, x: f32) -> f32 {
        if (x - self.x.at).abs() < self.width / 2. + 10. { 1. - self.seen.at } else { 1. }
    }

    /// Another book is open: what was said was about the one before.
    pub fn forget(&mut self) {
        (self.place, self.leaving) = (None, None);
        // Whoever comes back to that one finds his way back there again.
        self.offered.clear();
        self.seen.set(0.);
    }

    fn say(&mut self, place: Elsewhere, said: Said) {
        self.leaving = None;
        self.place = Some((place, said));
        self.seen.to(1.);
    }

    fn close(&mut self) {
        self.leaving = None;
        self.seen.to(0.);
    }
}

/// "On the tablet".
pub fn on_device(device: Device) -> SharedString {
    t(match device {
        Device::Phone => "reader.there.phone",
        Device::Tablet => "reader.there.tablet",
        Device::Computer => "reader.there.computer",
        Device::Android => "reader.there.android",
    })
}

/// The question has answered itself: the place is before the eyes, or somebody has read past it here.
fn is_settled(sees: bool, ahead: bool, here: Place, there: Place, jumped: bool) -> bool {
    sees || ahead && here > there && !jumped
}

/// The middle of a line of this width: that of the window, or as near to it as the lamp at `lamp` leaves room for.
fn middle(width: f32, lamp: f32, w: f32) -> f32 {
    let (half, far) = (width / 2., width / 2. + PERCENT);
    let fits = |x: &f32| (24. + half..=w - 24. - half).contains(x);
    let near = |x: &f32| (x - w / 2.).abs();
    if (lamp - w / 2.).abs() >= far {
        return w / 2.;
    }
    [lamp - far, lamp + far].into_iter().filter(fits).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(w / 2.)
}

impl Reading {
    /// The model or the reader has changed: is there news about the open book, and does it still matter?
    pub fn follow_elsewhere(&mut self, cx: &mut Context<Self>) {
        let (model, reader) = (self.kit.model.read(cx), self.kit.reader.read(cx));
        // The reader may have another book already, of which this screen hears in a moment: the way back of the last one is no place in that.
        let Some(book) = self.book.filter(|&book| reader.book() == Some(book)) else { return };
        let (found, left, here) = (model.elsewhere(book), model.left(book), reader.left().place);
        let jumped = reader.back().is_some();
        // A newer place was taken without a question. While this book was closed: it opens there, and the page that this computer was on is
        // one press away. Before the eyes: the pages go there now, and the line tells why.
        // The page somebody has jumped away from stands on the horizon already.
        let (own, by_jump) = (reader.back().map(|back| back.place), model.has_jumped(book));
        if let Some(left) = left.filter(|left| own != Some(*left) && self.news.offered.get(&book) != Some(left)) {
            self.news.offered.insert(book, left);
            let place = model.shelf().books.get(book).map_or(here, |book| book.place);
            if place != here && reader.sees(left) {
                let taken = Elsewhere { place, share: reader.at(place).share, from: Device::Tablet, at: 0 };
                self.kit.reader.update(cx, |reader, cx| reader.follow(place, cx));
                return self.went(taken, cx);
            } else if !jumped {
                self.kit.reader.update(cx, |reader, cx| if by_jump { reader.bring_back(left, cx) } else { reader.offer_back(left, cx) });
            }
        }
        let Some(found) = found else {
            if self.news.there().is_some() {
                self.news.close();
                cx.notify();
            } else if self.news.is_open() && !jumped {
                // The way back is gone, and there is nothing more to tell.
                self.news.close();
                cx.notify();
            }
            return;
        };
        let reader = self.kit.reader.read(cx);
        if reader.spread().is_none() {
            return;
        }
        let ahead = match self.news.place {
            Some((known, Said::Asks { ahead })) if known == found => ahead,
            _ => found.place > here,
        };
        if is_settled(reader.sees(found.place), ahead, here, found.place, jumped) {
            self.stay_here(cx);
        } else if !prefs(cx).reading.ask_places && self.kit.model.read(cx).is_ahead(book) {
            // It was read later here.
            self.stay_here(cx);
        } else if !prefs(cx).reading.ask_places {
            self.go_there(cx);
            self.went(found, cx);
        } else if self.news.there() != Some(found) {
            self.news.say(found, Said::Asks { ahead });
            cx.notify();
        }
    }

    /// The book is somewhere else now, and nobody was asked: that is told for a while.
    fn went(&mut self, found: Elsewhere, cx: &mut Context<Self>) {
        self.news.say(found, Said::Went);
        self.news.leaving = Some(cx.spawn(async move |this, cx| {
            rest(TOLD, cx).await;
            let _ = this.update(cx, |this, cx| {
                this.news.close();
                cx.notify();
            });
        }));
        self.wake(LONG, false, cx);
        cx.notify();
    }

    /// Yes: to that place. The way back leads to the page that is seen now.
    pub fn go_there(&mut self, cx: &mut Context<Self>) {
        let model = self.kit.model.clone();
        let Some((book, found)) = self.book.and_then(|book| Some((book, model.read(cx).elsewhere(book)?))) else { return };
        model.update(cx, |model, cx| model.answer(book, true, cx));
        if let Some(left) = model.read(cx).left(book) {
            self.news.offered.insert(book, left);
        }
        self.kit.reader.update(cx, |reader, cx| reader.follow(found.place, cx));
        // There the way back stands, on the horizon.
        self.wake(LONG, false, cx);
        cx.notify();
    }

    /// No: the page stays, here and for all devices. It is the one that is seen, also in a finished book that was only looked into.
    fn stay_here(&mut self, cx: &mut Context<Self>) {
        if let Some(book) = self.book {
            self.kit.reader.clone().update(cx, |reader, cx| reader.mean_it(cx));
            self.kit.model.clone().update(cx, |model, cx| model.answer(book, false, cx));
        }
    }

    /// "On the tablet you have read up to 47 %" and the chapter there.
    fn news_words(&self, found: &Elsewhere, said: Said, cx: &App) -> (SharedString, SharedString) {
        let reader = self.kit.reader.read(cx);
        let (there, here) = (reader.at(found.place), reader.left().share);
        let (percent, now) = (numbers::percent(there.share * 100.), numbers::percent(here * 100.));
        // Some pages of the same percent: their number says more.
        let page = |key: &str| fill(key, &[("n", &numbers::grouped(there.page as u64))]);
        let place = match said {
            Said::Asks { ahead: true } if percent == now => page("reader.there.page"),
            Said::Asks { ahead: false } if percent == now => page("reader.there.page.at"),
            _ => fill("reader.there.percent", &[("percent", &percent)]),
        };
        let key = match said {
            Said::Asks { ahead: true } => "reader.there.ahead",
            Said::Asks { ahead: false } => "reader.there.behind",
            Said::Went => "reader.there.went",
        };
        let chapter = match (&there.heading.name, &there.heading.label) {
            (name, label) if name.is_empty() => label.clone(),
            (name, _) => fill("reader.there.chapter", &[("name", name)]),
        };
        (fill(key, &[("device", &on_device(found.from)), ("place", &place)]), chapter)
    }

    /// The line at the foot of the page.
    pub fn news_line(&mut self, scene: Option<&Scene>, cx: &mut Context<Self>) -> Option<Div> {
        let ((found, said), seen) = (self.news.place?, self.news.seen.at);
        if seen <= 0. {
            return None;
        }
        let paper = self.paper.at;
        let (words, chapter) = self.news_words(&found, said, cx);
        let (go, stay) = match said {
            Said::Asks { .. } => (t("reader.there.go"), Some(t("reader.there.stay"))),
            Said::Went => (t("reader.there.back"), None),
        };
        let long = |weight: f32, words: &str| Face::Sans.width(weight, words, cx) * 15.;
        let buttons = long(700., &go) + 28. + stay.as_ref().map_or(0., |stay| long(600., stay) + 26. + 4.);
        // The name of a chapter may be a little longer than the sentence above it.
        let said_wide = long(600., &words).max((long(500., &chapter) * 14. / 15.).min(long(600., &words) + 50.)) + 2.;
        let width = (18. + 22. + 11. + said_wide + 18. + buttons + 8.).ceil();
        let lamp = scene.map_or(self.news.x.target, |scene| SIDE + scene.s);
        // Where it comes up it stands already.
        let x = middle(width, lamp, room().w);
        self.news.width = width;
        if seen < 0.02 {
            self.news.x.set(x)
        } else {
            self.news.x.to(x)
        }
        let sign = match found.from {
            _ if said == Said::Went => CLOUD,
            Device::Phone => PHONE,
            Device::Tablet => TABLET,
            Device::Computer => COMPUTER,
            Device::Android => TABLET,
        };
        let yes = paper.glowing("there", 30.).px(px(14.)).child(say(700., 15., 18., go).whitespace_nowrap()).on_click(cx.listener(
            move |this, _, _, cx| match said {
                Said::Asks { .. } => this.go_there(cx),
                Said::Went => this.kit.reader.update(cx, |reader, cx| reader.go_back(cx)),
            },
        ));
        let no = stay.map(|stay| {
            let no = paper.press("here").h(px(30.)).px(px(13.)).ml(px(4.)).rounded(px(15.)).text_color(paper.hush);
            no.child(say(600., 15., 18., stay).whitespace_nowrap()).on_click(cx.listener(|this, _, _, cx| this.stay_here(cx)))
        });
        let line = div()
            .id("elsewhere")
            .occlude()
            .w(px(width))
            .h(px(HIGH))
            .pl(px(18.))
            .pr(px(8.))
            .rounded(px(HIGH / 2.))
            .bg(paper.shelf)
            .border_1()
            .border_color(paper.quiet.opacity(0.2))
            .shadow(vec![shadow(6., 22., 0.36)])
            .text_color(paper.text)
            .flex()
            .items_center()
            .child(div().text_color(paper.lamp).child(sign_on(24., sign, 22., 1.7)))
            .child(
                div()
                    .ml(px(11.))
                    .flex_1()
                    .min_w_0()
                    .child(say(600., 15., 18., words).whitespace_nowrap())
                    .when(!chapter.is_empty(), |all| all.child(say(500., 14., 17., chapter).truncate().text_color(paper.quiet))),
            )
            .child(yes.ml(px(18.)))
            .children(no);
        let rises = 8. * (1. - seen);
        Some(at((self.news.x.at - width / 2.).round(), room().bottom(TOP) + rises).opacity(seen).child(line))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn a_question_answers_itself_only_by_reading() {
        let settled =
            |sees: bool, ahead: bool, here: (usize, usize), jumped: bool| is_settled(sees, ahead, here.into(), (9, 100).into(), jumped);
        // Still before it; read past it; gone past it by a jump, to look something up.
        assert_eq!((settled(false, true, (9, 0), false), settled(false, true, (9, 700), false)), (false, true));
        assert!(!settled(false, true, (20, 0), true) && settled(true, true, (9, 0), true));
        // The other device has gone back: being further here is what is asked about.
        assert!(!settled(false, false, (20, 0), false) && settled(true, false, (9, 90), false));
    }

    #[test]
    fn the_line_stands_beside_the_lamp() {
        // Far from the lamp it is in the middle.
        assert_eq!([200., 1300.].map(|lamp| middle(560., lamp, 1440.)), [720.; 2]);
        for lamp in [430., 540., 700., 720., 760., 1000.] {
            let x = middle(560., lamp, 1440.);
            assert!((x - lamp).abs() >= 280. + PERCENT && (304. ..=1136.).contains(&x), "{lamp}: {x}");
        }
        // Too long to stand beside it: then the percent is what gives way.
        assert_eq!(middle(900., 720., 1440.), 720.);
    }
}
