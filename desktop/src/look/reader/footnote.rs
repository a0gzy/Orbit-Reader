//! A footnote under the mouse: its words stand beside their sign, nobody has to leave the page for them. A press on the sign goes to the
//! note, and the way back stands on the horizon as after every jump.
use super::{page::Shape, *};

/// Width of the words, distance from the line of the sign.
const WIDE: f32 = 420.;
const APART: f32 = 7.;
/// The mouse may be so far beside a sign.
const NEAR: f32 = 5.;

/// The raised sign of a note on the page.
#[derive(Clone, PartialEq)]
struct Sign {
    place: Place,
    words: SharedString,
    /// Where it is seen in the window: its middle, the top and the foot of its line.
    x: f32,
    top: f32,
    foot: f32,
}

pub struct Foot {
    /// The one under the mouse; afterwards the last one, while its words go.
    sign: Option<Sign>,
    over: bool,
    pub seen: Ease,
}

impl Default for Foot {
    fn default() -> Self {
        // A mouse that only passes by shall not wake it.
        let seen = Ease::new(0.).time(Duration::from_millis(280)).curve(|t| curve::out(((t - 0.45) / 0.55).max(0.)));
        Self { sign: None, over: false, seen }
    }
}

impl Reading {
    fn sign_at(&self, x: f32, y: f32, cx: &App) -> Option<Sign> {
        let (Shape { stand, .. }, reader) = (self.shape(), self.kit.reader.read(cx));
        let spread = reader.spread().filter(|_| reader.turning().is_none())?;
        spread.pages.iter().enumerate().find_map(|(n, page)| {
            let (left, y) = (stand.left + stand.step * n as f32, y - stand.top);
            // It is small: beside it is still on it.
            let chars = [0., NEAR, -NEAR].into_iter().find_map(|aside| page.sign(page.hit(x - left + aside, y)?))?;
            let band = page.bands(chars.clone()).into_iter().next()?;
            let near = (band.x - NEAR..band.x + band.w + NEAR).contains(&(x - left));
            near.then(|| Sign {
                place: Place { chapter: page.chapter(), offset: chars.start },
                words: page.text(chars).into(),
                x: left + band.x + band.w / 2.,
                top: stand.top + band.y,
                foot: stand.top + band.y + band.h,
            })
        })
    }

    /// The mouse is there now, or nowhere. True when it is on the sign of a note that was found.
    pub fn follow_sign(&mut self, at: Option<(f32, f32)>, cx: &mut Context<Self>) -> bool {
        let sign = at.filter(|_| !self.layer.is_open() && self.marking.is_none()).and_then(|(x, y)| self.sign_at(x, y, cx));
        self.foot.over = sign.is_some();
        if let Some(sign) = sign.filter(|sign| self.foot.sign.as_ref() != Some(sign)) {
            self.foot.sign = Some(sign);
            self.foot.seen.set(0.);
        }
        let there = self.foot.over && self.footnote(cx).is_some();
        let seen = if there { 1. } else { 0. };
        if self.foot.seen.target() != seen {
            self.foot.seen.to(seen);
            cx.notify();
        }
        there
    }

    /// Once per frame, for a mouse that lies still: the words of its note were found, or the page was turned under it.
    pub fn check_sign(&mut self, cx: &mut Context<Self>) {
        let reader = self.kit.reader.read(cx);
        if self.foot.sign.as_ref().is_some_and(|sign| reader.turning().is_some() || !reader.sees(sign.place)) {
            (self.foot.sign, self.foot.over) = (None, false);
            self.foot.seen.set(0.);
        } else if self.foot.over && self.foot.seen.target() < 1. && self.footnote(cx).is_some() {
            self.foot.seen.to(1.);
            self.on_page = true;
        }
    }

    /// The mouse rests on a sign whose words are seen.
    pub fn is_reading_note(&self) -> bool {
        self.foot.over && self.foot.seen.target() > 0.
    }

    fn footnote(&self, cx: &mut Context<Self>) -> Option<Footnote> {
        let sign = self.foot.sign.clone()?;
        self.kit.reader.update(cx, |reader, cx| reader.footnote(sign.place, &sign.words, cx))
    }

    /// A press on a sign goes to its note.
    pub fn follow_footnote(&mut self, offset: usize, cx: &mut Context<Self>) -> bool {
        let sign = self.foot.sign.as_ref().filter(|sign| self.foot.over && sign.place.offset <= offset);
        let on = sign.is_some_and(|sign| offset < sign.place.offset + sign.words.chars().count());
        let Some(note) = on.then(|| self.footnote(cx)).flatten() else { return false };
        self.follow_sign(None, cx);
        self.kit.reader.update(cx, |reader, cx| reader.go(note.place, cx));
        self.wake(LONG, false, cx);
        true
    }

    /// The words of the note, over the line of its sign or under it: where more room is.
    pub fn foot_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (seen, paper) = (self.foot.seen.at, self.paper.at);
        if seen <= 0. {
            return None;
        }
        let (sign, note) = (self.foot.sign.clone()?, self.footnote(cx)?);
        let left = (sign.x - WIDE / 2.).clamp(24., room().w - WIDE - 24.);
        let words = title(16.5, 24., note.words).line_clamp(12).text_color(paper.text);
        let card = sheet(&paper).max_w_full().px(px(18.)).py(px(13.)).shadow(vec![shadow(6., 24., 0.4)]).child(words);
        let place = div().absolute().left(px(left)).w(px(WIDE)).flex().justify_center().opacity(seen).child(card);
        let below = sign.foot < room().h * 0.55;
        Some(if below { place.top(px(sign.foot + APART)) } else { place.bottom(px(room().h - sign.top + APART)) })
    }
}
