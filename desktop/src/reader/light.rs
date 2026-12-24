//! The light of the automatic reading over the pages, and the clock that counts what was read.
use super::*;
use crate::ui::win32;

/// Whoever comes back to the light finds his line first.
const FINDS: Duration = Duration::from_millis(1500);
/// So long the light goes on without a hand at the mouse or at the keys. After that nobody knows whether somebody is still awake.
const DOZES: Duration = Duration::from_secs(40 * 60);

impl Reader {
    /// A hand does something with the book, or in its window: somebody is there.
    pub fn touched(&mut self) {
        self.hand = (now(), self.place);
    }

    /// The light over the lines, or `None` when it is off.
    pub fn auto(&self) -> Option<Auto> {
        self.walk.as_ref().map(|w| w.light(now()))
    }

    /// Words a minute at which the light goes, or would go.
    pub fn auto_speed(&self) -> u32 {
        self.chosen.unwrap_or(self.speed).clamp(SLOWEST, FASTEST)
    }

    pub fn toggle_auto(&mut self, cx: &mut Context<Self>) {
        self.touched();
        if self.walk.is_some() {
            self.stop_auto(cx);
        } else if self.seen.is_some() {
            let speed = self.auto_speed();
            let mut walk = Walk::new(speed, vec![], false);
            walk.run(now());
            self.walk = Some(walk);
            // From the place the reader came to, not from the top of the page, if he was sent into the middle of it.
            self.start_light(Some(self.place.offset), cx);
        }
        cx.notify();
    }

    pub fn stop_auto(&mut self, cx: &mut Context<Self>) {
        self.ran = false;
        if self.walk.take().is_some() {
            self.pacer = None;
            win32::keep_lit(false);
            cx.notify();
        }
    }

    /// Words a minute for the light, instead of the measured ones. It stays on its line.
    pub fn set_speed(&mut self, speed: u32, cx: &mut Context<Self>) {
        let speed = speed.clamp(SLOWEST, FASTEST);
        self.chosen = Some(speed);
        self.link.clone().chose(speed, cx);
        if let Some(walk) = &mut self.walk {
            walk.set_speed(speed, now());
            self.pace_light(cx);
        }
        cx.notify();
    }

    /// Stops the light while something lies over the page, and lets it go on.
    pub fn hold_auto(&mut self, held: bool, cx: &mut Context<Self>) {
        self.touched();
        let Some(walk) = &mut self.walk else { return };
        if self.away {
            // A layer was closed while the screen went: nobody reads before he is back.
            self.ran = !held;
            return;
        }
        if walk.held() == held {
            return;
        }
        if held {
            walk.hold(now())
        } else {
            walk.run(now())
        }
        self.pace_light(cx);
        cx.notify();
    }

    /// The light goes on from the line with this character of the chapter.
    pub fn auto_from(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.walk.is_some() {
            self.start_light(Some(offset), cx);
            cx.notify();
        }
    }

    /// The beginning of the line under the light.
    pub(super) fn lit(&self) -> Option<Place> {
        let (light, seen) = (self.auto()?, self.seen.as_ref()?);
        let row = seen.pages.get(light.page)?.rows().get(light.line)?;
        Some(Place { chapter: seen.set.chapter, offset: row.chars.start as usize })
    }

    /// Lays the light on the pages that are seen now.
    pub(super) fn start_light(&mut self, from: Option<usize>, cx: &mut Context<Self>) {
        let (Some(old), Some(seen)) = (&self.walk, &self.seen) else { return };
        let lines = light_lines(&seen.set, &seen.pages);
        let ends = seen.left + seen.pages.len() >= seen.set.sheets.len();
        let mut walk = Walk::new(old.speed(), lines, ends);
        if let Some(offset) = from {
            let at = seen.pages.iter().enumerate().find_map(|(n, p)| p.line_of(offset).map(|line| (n, line)));
            if let Some((page, line)) = at {
                walk = walk.from(page, line);
            }
        }
        if !old.held() {
            // The eyes begin when the page has come to rest.
            let rest = self.turn.as_ref().map_or(Duration::ZERO, |t| t.length);
            walk.run(now() + rest);
        }
        self.walk = Some(walk);
        self.pace_light(cx);
    }

    /// Waits until the light has to go to another line or the page has to turn.
    fn pace_light(&mut self, cx: &mut Context<Self>) {
        self.pacer = None;
        // Nobody touches anything while the light goes: Windows would switch the screen off in the middle of a page.
        win32::keep_lit(self.awake());
        let Some(walk) = self.walk.as_ref().filter(|w| !w.held()) else { return };
        match walk.step(now()) {
            Step::Wait(time) => {
                self.pacer = Some(cx.spawn(async move |this, cx| {
                    rest(time, cx).await;
                    this.update(cx, |this, cx| {
                        this.pace_light(cx);
                        cx.notify();
                    })
                    .ok();
                }));
            }
            Step::Turn if since(self.hand.0) >= DOZES => self.doze(cx),
            Step::Turn => {
                // While the next chapter is still being set, `settle` begins again.
                if !self.turn_to(true, 0., cx) && self.wanted.is_none() {
                    self.stop_auto(cx);
                }
            }
        }
    }

    /// Somebody may have fallen asleep over the book. The light waits here, and the page he touched last is one press away.
    fn doze(&mut self, cx: &mut Context<Self>) {
        let last = self.hand.1;
        self.hold_auto(true, cx);
        if let Some(book) = self.book().filter(|_| !self.sees(last)) {
            self.offer_back(last, cx);
            self.link.clone().left(book, self.back, cx);
        }
        cx.emit(Rests);
    }

    /// Tells whether somebody can see the book: its screen is shown, the window is active and not minimised. The light waits meanwhile on
    /// its line: a place that moves without a reader is no place of his.
    pub fn present(&mut self, here: bool, cx: &mut Context<Self>) {
        if here == self.counter.looking() {
            return;
        }
        if here {
            self.away = false;
            if let Some(walk) = self.walk.as_mut().filter(|_| std::mem::take(&mut self.ran)) {
                walk.run(now() + FINDS);
                self.touched();
                self.pace_light(cx);
                cx.notify();
            }
        } else {
            let ran = self.awake();
            self.hold_auto(true, cx);
            (self.away, self.ran) = (true, ran);
        }
        self.counter.look(here, now());
        self.teller = None;
        if here {
            // The library may know a newer speed since the book was opened; both shall tell the same minutes.
            if let Some(book) = self.book() {
                let speed = self.link.speed(book, cx);
                if std::mem::replace(&mut self.speed, speed) != speed {
                    cx.notify();
                }
            }
            self.teller = Some(cx.spawn(async move |this, cx| {
                loop {
                    rest(Counter::TELL, cx).await;
                    let gone = this.update(cx, |this, cx| {
                        let seconds = this.counter.seconds(now());
                        this.pass_on(Read { seconds, words: 0 }, cx);
                    });
                    if gone.is_err() {
                        return;
                    }
                }
            }));
        } else {
            let seconds = self.counter.seconds(now());
            self.pass_on(Read { seconds, words: 0 }, cx);
        }
    }

    fn awake(&self) -> bool {
        self.walk.as_ref().is_some_and(|w| !w.held())
    }

    /// The pages that were seen are left; `words` of them were read.
    pub(super) fn tell(&mut self, words: usize, cx: &mut Context<Self>) {
        let read = self.counter.turned(words, self.awake(), now());
        self.pass_on(read, cx);
        if let Some(book) = &self.book {
            self.speed = self.link.speed(book.key, cx);
        }
    }

    fn pass_on(&self, read: Read, cx: &mut Context<Self>) {
        if let Some(book) = self.book.as_ref().filter(|_| read.seconds > 0. || read.words > 0) {
            self.link.clone().count(book.key, read, cx);
        }
    }

    pub(super) fn report(&mut self, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        self.link.clone().moved(book.key, self.place, cx);
    }
}

/// Lines of the pages with what there is to read in them, in words.
fn light_lines(set: &Set, pages: &[Rc<Page>]) -> Vec<Line> {
    let seen = |chars: &[char]| chars.iter().filter(|c| !text::blank(**c)).count();
    let all = seen(&set.chars).max(1) as f32;
    let mut out = Vec::new();
    for (page, sheet) in pages.iter().enumerate() {
        for (line, row) in sheet.rows().iter().enumerate() {
            let picture = matches!(row.look, Look::Picture(_));
            let letters = seen(&set.chars[row.chars.start as usize..row.chars.end as usize]) as f32;
            out.push(Line { page, line, words: letters / all * set.words as f32, picture });
        }
    }
    out
}
