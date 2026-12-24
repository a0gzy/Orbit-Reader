//! Pages that take their time: a chapter as long as a whole book is set in a second or two. An empty page without a word looks broken, so after
//! a moment a quiet line says that they are coming.
use super::{page::Shape, *};

/// Most chapters are there before anybody could read a line about them.
const MOMENT: Duration = Duration::from_millis(400);

pub struct Waiting {
    since: Option<Instant>,
    /// How much of the line is seen.
    pub seen: Ease,
    rings: Option<Task<()>>,
}

impl Waiting {
    pub fn new() -> Self {
        Self { since: None, seen: Ease::new(0.).time(Duration::from_millis(220)), rings: None }
    }

    /// In every frame: whether there is a book and nothing of it to be seen yet.
    pub fn look(&mut self, empty: bool, cx: &mut Context<Reading>) {
        if !empty {
            // The pages come up in its place.
            (self.since, self.rings) = (None, None);
            self.seen.set(0.);
        } else if self.since.is_none() {
            self.since = Some(now());
            self.rings = Some(cx.spawn(async move |this, cx| {
                rest(MOMENT, cx).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }));
        }
        if self.since.is_some_and(|begun| since(begun) >= MOMENT) {
            self.seen.to(1.);
        }
    }
}

impl Reading {
    pub fn wait_for_pages(&mut self, cx: &mut Context<Self>) {
        let reader = self.kit.reader.read(cx);
        let empty = reader.book().is_some() && reader.spread().is_none() && reader.turning().is_none();
        self.waiting.look(empty, cx);
    }

    /// The line in the middle of the empty page.
    pub fn waiting_line(&self) -> Option<Div> {
        let (seen, Shape { stand, high, .. }) = (self.waiting.seen.at, self.shape());
        let line = at(0., stand.top + (high - 24.) / 2.).w_full().flex().justify_center();
        (seen > 0.).then(|| line.opacity(seen).text_color(self.sheet.quiet).child(say(600., 17., 24., t("reader.waiting"))))
    }
}
