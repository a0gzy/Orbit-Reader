//! One quiet line in the sky, across from the minutes of today, for what a person has to know and nobody asked for: books of the old
//! program are still coming over, something could not be saved, there is a new version. It stays until it is over or answered.
use super::*;

#[derive(Clone, PartialEq, Debug)]
enum What {
    /// So many of so many books.
    Moving(usize, usize),
    Trouble(SharedString),
    Release(SharedString),
}

pub struct News {
    what: Option<What>,
    seen: Ease,
}

impl Default for News {
    fn default() -> Self {
        Self { what: None, seen: Ease::new(0.).time(Duration::from_millis(300)) }
    }
}

impl Moves for News {
    fn step(&mut self) -> bool {
        self.seen.step()
    }
}

impl News {
    /// What is to be told now. What was told before goes away with its own words.
    fn tell(&mut self, now: Option<What>) {
        self.seen.to(if now.is_some() { 1. } else { 0. });
        self.what = now.or(self.what.take()).filter(|_| self.seen.moving() || self.seen.at > 0.);
    }
}

impl Library {
    /// Asks everybody, before anything moves in this frame. The empty shelf tells of the old library and of its trouble itself.
    pub(super) fn ask_news(&mut self, cx: &App) {
        let model = self.kit.model.read(cx);
        let moving = model.moving_in().filter(|_| !self.is_empty()).map(|(done, all)| What::Moving(done, all));
        let trouble = model.trouble().filter(|_| !self.is_empty()).map(What::Trouble);
        let release = || self.kit.updates.read(cx).news(cx).map(|known| What::Release(known.version.clone().into()));
        let now = trouble.or(moving).or_else(release);
        self.news.tell(now);
    }

    pub(super) fn told_news(&self, c: &Night) -> Option<Div> {
        let (what, seen) = (self.news.what.clone()?, self.news.seen.at);
        let text = c.text;
        let act = |id: &'static str, words: &str| {
            let ground = c.quiet;
            div()
                .id(id)
                .h(px(28.))
                .px(px(10.))
                .rounded(px(14.))
                .flex()
                .flex_none()
                .items_center()
                .cursor_pointer()
                .hover(move |s| s.bg(ground.opacity(0.14)).text_color(text))
                .child(say(600., 15., 20., t(words)).whitespace_nowrap())
        };
        let updates = self.kit.updates.clone();
        let (sign, words, acts) = match what {
            What::Moving(done, all) => {
                let mut ring = Drawing::new();
                ring.line(&circle(10., 10., 7.5), 1.6, c.quiet.opacity(0.4));
                ring.round(&arc(10., 10., 7.5, 0., (360. * done as f32 / all.max(1) as f32).clamp(8., 359.)), 2.4, c.lamp);
                let ring = div().relative().size(px(20.)).flex_none().child(Rc::new(ring).show()).into_any_element();
                (ring, fill("library.moving.line", &[("done", &done.to_string()), ("all", &all.to_string())]), vec![])
            }
            What::Trouble(words) => {
                let model = self.kit.model.clone();
                let forget = act("understood", "library.trouble.seen")
                    .on_click(move |_, _, cx| model.update(cx, |model, cx| model.forget_trouble(cx)));
                (dot(c.lamp), words, vec![forget])
            }
            What::Release(version) => {
                let (kit, later, skip) = (self.kit.clone(), updates.clone(), updates);
                // What is new stands on the page of the program, and there the way to GitHub begins.
                let look = act("release", "library.release.look")
                    .text_color(c.title)
                    .on_click(move |_, window, cx| kit.settings(crate::app::Topic::About, window, cx));
                let later =
                    act("later", "library.release.later").on_click(move |_, _, cx| later.update(cx, |updates, cx| updates.later(cx)));
                let skip = act("skip", "library.release.skip").on_click(move |_, _, cx| skip.update(cx, |updates, cx| updates.skip(cx)));
                (dot(c.lamp), fill("library.release", &[("version", &version)]), vec![look, later, skip])
            }
        };
        // A little higher than the minutes of today: here the horizon comes up below it. A long sentence grows upwards.
        let line = div()
            .absolute()
            .left(px(MARGIN))
            .bottom(px(room().h - (LOW + room().high() * 0.55 - 42.)))
            .max_w(px(Self::hero_width() + 40.))
            .flex()
            .items_center()
            .gap(px(9.))
            .text_color(c.quiet)
            .child(sign)
            .child(say(600., 15., 20., words).text_color(c.text).min_w_0())
            .child(div().flex().flex_none().children(acts));
        Some(line.opacity(seen))
    }
}

/// A small lamp before the words.
fn dot(colour: Hsla) -> AnyElement {
    div().size(px(7.)).flex_none().rounded(px(3.5)).bg(colour).into_any_element()
}
