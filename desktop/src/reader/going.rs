//! Turning pages and going to places.
use super::*;

/// A page that is pulled so far turns, as a part of its width.
const FAR: f32 = 0.18;

impl Reader {
    /// The next pages. False at the end of the book, or while the text of the last step is still on its way.
    pub fn next(&mut self, cx: &mut Context<Self>) -> bool {
        self.touched();
        self.turn_to(true, 0., cx)
    }

    pub fn prev(&mut self, cx: &mut Context<Self>) -> bool {
        self.touched();
        self.turn_to(false, 0., cx)
    }

    pub(super) fn turn_to(&mut self, forward: bool, from: f32, cx: &mut Context<Self>) -> bool {
        let (Some(seen), Some(book)) = (&self.seen, &self.book) else { return false };
        if self.wanted.is_some() {
            return false;
        }
        let chapter = seen.set.chapter;
        let goal = match step(seen.left, seen.set.sheets.len(), self.layout.columns, forward) {
            Some(page) => Goal::At(Place { chapter, offset: seen.set.sheets[page].chars.start as usize }),
            // The story ends here, whatever else the file has: `go_behind` leads on.
            None if forward && book.behind == Some(chapter + 1) => {
                self.finish(cx);
                return false;
            }
            None if forward && chapter + 1 < book.chapters.len() => Goal::At(Place { chapter: chapter + 1, offset: 0 }),
            None if !forward && chapter > 0 => Goal::EndOf(chapter - 1),
            None => {
                if forward {
                    self.finish(cx);
                }
                return false;
            }
        };
        self.want(goal, How::Turn { forward, from }, cx);
        true
    }

    /// The last page was read: the book is finished, the page stays.
    fn finish(&mut self, cx: &mut Context<Self>) {
        let (Some(seen), Some(book)) = (&self.seen, &self.book) else { return };
        // Behind the last character, not behind the last line: a text may go on with empty ones. And behind all that follows the story.
        let end = book.end();
        if self.place != end {
            let words = seen.words();
            self.place = end;
            self.tell(words, cx);
            self.report(cx);
            self.stop_auto(cx);
            cx.notify();
        }
        cx.emit(Finished);
    }

    /// Goes to a place, from the contents, a bookmark, the search. Remembers where the reader was, see `back`: the first page that was
    /// left counts, but not a way back that he was only offered. Since then he was reading here.
    pub fn go(&mut self, to: impl Into<Place>, cx: &mut Context<Self>) {
        self.touched();
        let to = to.into();
        if self.back == Some(to) {
            // The way back, by another way.
            return self.go_back(cx);
        }
        self.leave(to, self.back.is_none() || self.offered, false, cx);
    }

    /// `anew`: the page that is seen now is the one to come back to. `offered`: the library knows that already.
    fn leave(&mut self, to: Place, anew: bool, offered: bool, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let to = book.measure.clamp(to);
        if self.seen.is_some() && anew && !self.sees(to) {
            (self.back, self.offered) = (Some(self.place), offered);
            self.told = self.back.filter(|_| offered);
        }
        self.since = 0;
        self.want(Goal::At(to), How::Jump, cx);
    }

    /// Whether the pages after these, or before them, are of the same chapter.
    pub fn goes_on(&self, forward: bool) -> bool {
        self.seen.as_ref().is_some_and(|seen| step(seen.left, seen.set.sheets.len(), self.layout.columns, forward).is_some())
    }

    pub fn sees(&self, place: Place) -> bool {
        self.seen.as_ref().is_some_and(|s| s.set.chapter == place.chapter && (s.start().offset..s.end().max(1)).contains(&place.offset))
    }

    /// To a part of the whole book, 0 to 1.
    pub fn go_share(&mut self, share: f32, cx: &mut Context<Self>) {
        if let Some(book) = &self.book {
            self.go(book.measure.place(share), cx);
        }
    }

    /// The beginning of the next or of the previous chapter; back from the middle of a chapter to its own beginning. Those that begin on the
    /// pages before the eyes are there already.
    pub fn go_chapter(&mut self, forward: bool, cx: &mut Context<Self>) {
        let (Some(seen), Some(book)) = (&self.seen, &self.book) else { return };
        let start = seen.start();
        let mut places = book.lines.iter().filter(|line| !line.over).map(|line| line.place);
        let to = if forward {
            places.find(|place| *place > start && !self.sees(*place))
        } else {
            // Before the first chapter that has a name stands the beginning of the book.
            places.take_while(|place| *place < start).last().or((start > Place::default()).then(Place::default))
        };
        if let Some(to) = to {
            self.go(to, cx);
        }
    }

    /// First or last pages of the chapter.
    pub fn go_edge(&mut self, end: bool, cx: &mut Context<Self>) {
        let Some(seen) = &self.seen else { return };
        let page = if end { seen.set.sheets.len() - 1 } else { 0 };
        let left = left_page(page, self.layout.columns);
        let place = Place { chapter: seen.set.chapter, offset: seen.set.sheets[left].chars.start as usize };
        if seen.left != left {
            self.go(place, cx);
        }
    }

    /// Where the reader was before he jumped away: for "back to page 262".
    pub fn back(&self) -> Option<Peek> {
        self.back.map(|place| self.at(place))
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(place) = self.back.take() {
            self.touched();
            self.want(Goal::At(place), How::Jump, cx);
        }
    }

    /// This page is where somebody is, he has said so: the library keeps it, whatever it thinks of the book.
    pub fn mean_it(&mut self, cx: &mut Context<Self>) {
        if let Some(book) = self.book() {
            self.link.clone().meant(book, cx);
        }
    }

    /// The way back to a place where somebody was before on this computer, although no jump led away from it here. The library knows of it.
    pub fn offer_back(&mut self, place: Place, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let place = book.measure.clamp(place);
        if place != self.place && !self.sees(place) {
            (self.back, self.offered, self.told, self.since) = (Some(place), true, Some(place), 0);
            cx.notify();
        }
    }

    /// The way back of a jump that was made before another book was opened, or before this start. The page he left then stays the first one.
    pub fn bring_back(&mut self, place: Place, cx: &mut Context<Self>) {
        self.offer_back(place, cx);
        self.offered &= self.back.is_none();
    }

    /// Goes to a place from elsewhere: the way back leads to the page that is seen now, whatever was there before. The library knows of that,
    /// too: it was there when the place came.
    pub fn follow(&mut self, to: Place, cx: &mut Context<Self>) {
        (self.back, self.told) = (None, None);
        self.leave(to, true, true, cx);
    }

    /// The way back outlives this reader. Every jump is told: until there are pages after it nobody has settled.
    pub(super) fn tell_back(&mut self, jumped: bool, cx: &mut Context<Self>) {
        let own = self.back.filter(|_| !self.offered);
        if let Some(book) = self.book()
            && (self.told != self.back || jumped && own.is_some())
        {
            self.told = self.back;
            self.link.clone().left(book, self.back, cx);
        }
    }

    pub(super) fn begin_turn(&mut self, from: Seen, to: Seen, forward: bool, start: f32, cx: &App) {
        let now = now();
        let leafing = self.turned.replace(now).is_some_and(|last| now - last < LEAFING);
        let length = self.style.as_ref().map_or(0., |s| s.turn);
        if length <= 0. || cx.reduce_motion() || leafing && start == 0. {
            return;
        }
        let length = Duration::from_secs_f32(length * (1. - start).max(0.2));
        self.quiet.ask(length + Duration::from_millis(20));
        self.turn = Some(Turn { from, to, forward, start, goal: 1., began: now, length });
    }

    /// The movement of a page, while there is one: ask for the next frame as long as this is something.
    pub fn turning(&self) -> Option<Turning> {
        if let Some((to, forward, share)) = &self.pull {
            let from = self.spread_of(self.seen.as_ref()?);
            return Some(Turning { from, to: self.spread_of(to), forward: *forward, share: *share, pulled: true });
        }
        let turn = self.turn.as_ref()?;
        let time = since(turn.began).as_secs_f32() / turn.length.as_secs_f32();
        let back = turn.goal < turn.start;
        // A pulled page goes on from the hand with the speed of the hand, or falls back.
        let share = if turn.start > 0. { turn.start + (turn.goal - turn.start) * (1. - (1. - time.min(1.)).powi(3)) } else { time };
        (time < 1.).then(|| Turning {
            from: self.spread_of(&turn.from),
            to: self.spread_of(&turn.to),
            forward: turn.forward,
            share,
            pulled: turn.start > 0. || back,
        })
    }

    /// The mouse pulls the page: `by` is its way as a part of the width, to the left (below 0) for the next page.
    pub fn pull(&mut self, by: f32, cx: &mut Context<Self>) {
        if self.wanted.is_some() || by == 0. {
            return;
        }
        let forward = by < 0.;
        let same = self.pull.as_ref().is_some_and(|p| p.1 == forward);
        if same {
            if let Some(pull) = &mut self.pull {
                pull.2 = by.abs().min(1.);
            }
        } else {
            self.pull = self.beside(forward, cx).map(|to| (to, forward, by.abs().min(1.)));
            self.turn = None;
        }
        self.past = if forward && self.pull.is_none() { -by } else { 0. };
        self.quiet.ask(Duration::from_millis(100));
        cx.notify();
    }

    /// The mouse lets the page go: it turns if it was pulled far enough, or falls back.
    pub fn let_go(&mut self, cx: &mut Context<Self>) {
        let past = std::mem::take(&mut self.past);
        let Some((to, forward, share)) = self.pull.take() else {
            // Nothing comes along behind the last page, but the hand means the same.
            if past > FAR {
                self.turn_to(true, 0., cx);
            }
            return;
        };
        if share > FAR && self.turn_to(forward, share.min(0.98), cx) {
            return;
        }
        if let Some(from) = self.seen.clone() {
            self.turn = Some(Turn { from, to, forward, start: share, goal: 0., began: now(), length: Duration::from_millis(180) });
        }
        cx.notify();
    }
}
