//! When the devices exchange. As on the phone, and a little more often, because a computer has nothing to save:
//!
//! - when the program starts, when a book is opened or left, when somebody comes back to the window or touches it again after a while, when
//!   the computer wakes (`back`);
//! - five seconds after the last page that was turned, and at the latest half a minute after the first; at once when the others were not heard
//!   for two minutes: whoever has read on there shall not read on here for long;
//! - every two minutes while somebody reads, every ten while the window only stands in front, for what comes from elsewhere: the question
//!   stands there already when he comes back;
//! - when the window goes away with something that is not sent yet, and after it was closed (`goodbye`).
//!
//! Never two rounds at once: what is asked for meanwhile is one round afterwards. A round that fails is quiet: one line in the journal, the
//! sentence of `Cloud::trouble`, and another try after a pause that grows.
//!
//! All this decides how soon somebody sees what is new, and nothing else. That no page wins over chapters that were read elsewhere does not
//! hang on it: a page counts when the others were asked after it, however long that takes (`model/places`).
use super::*;
use crate::model::{Device, News, State};
use gpui::{AsyncApp, WeakEntity};
use orbit_core::cloud::{Round, sync};
use std::{
    future::{Future, poll_fn},
    pin::Pin,
    task::Poll,
    time::{Duration, Instant},
};

/// After the last page.
const QUIET: Duration = Duration::from_secs(5);
/// After the first one.
const LATEST: Duration = Duration::from_secs(30);
/// While somebody reads. What the others have done since is not known any more.
const READING: Duration = Duration::from_secs(120);
/// While the window stands in front and nobody does anything.
const IDLE: Duration = Duration::from_secs(600);
/// Whoever was away for less than this comes back without a round.
const AWAY: Duration = Duration::from_secs(30);
/// After a round that failed, by the number of failures in a row.
const PAUSES: [u64; 6] = [20, 60, 120, 300, 600, 900];
/// Somebody comes back or opens a book: that is a reason to try at once, but not again within this time after a failure.
const JUST: Duration = Duration::from_secs(3);
/// What is asked for at the same moment is one round.
const TOGETHER: Duration = Duration::from_millis(30);
/// The first screen comes first.
const FIRST: Duration = Duration::from_millis(900);
/// After the window was closed.
const GOODBYE: Duration = Duration::from_secs(8);

/// A round that is still to come.
struct Due {
    at: Instant,
    /// One more page puts it off: only that nobody turns pages is waited for.
    soft: bool,
    /// It has nothing to send, and is worth nothing when the window is not in front any more.
    idle: bool,
    _task: Task<()>,
}

#[derive(Default)]
pub struct Rounds {
    /// The round that goes on.
    pub(super) going: Option<Task<()>>,
    /// Another one is wanted after it; whether somebody has pressed a button for it.
    again: Option<bool>,
    /// The next one that comes by itself.
    due: Option<Due>,
    /// The first change that no round has taken along yet.
    since: Option<Instant>,
    ended: Option<Instant>,
    /// The end of the last one that went well: so far what the others have done is known.
    heard: Option<Instant>,
    failures: usize,
    failed: Option<Instant>,
    /// The folder in Dropbox that the present round goes to, and whether that may be made when it is not there.
    root: String,
    makes: bool,
    /// The round that goes on now makes the folder when it is not there.
    pub(super) making: bool,
    /// The reader and the window are before somebody's eyes.
    reading: bool,
    active: bool,
    /// For a play: there is no network.
    pub(super) alone: bool,
}

impl Rounds {
    pub fn goes(&self) -> bool {
        self.going.is_some()
    }

    pub fn forget_failures(&mut self) {
        (self.failures, self.failed) = (0, None);
    }

    /// For another shelf, or for nobody: only the window stands where it stood.
    pub fn anew(&self) -> Self {
        Self { reading: self.reading, active: self.active, ..Self::default() }
    }

    /// The moment for a round after a change now.
    fn next(&mut self, now: Instant) -> Instant {
        let first = *self.since.get_or_insert(now);
        self.not_before((now + if self.is_old(now) { TOGETHER } else { QUIET }).min(first + LATEST))
    }

    /// Nobody was heard for a while.
    fn is_old(&self, now: Instant) -> bool {
        self.heard.is_none_or(|heard| now.saturating_duration_since(heard) >= READING)
    }

    /// The moment for a round because somebody is here. The pauses begin anew: his network may have come with him.
    fn at_once(&mut self, now: Instant) -> Instant {
        self.failures = self.failures.min(1);
        self.failed.map_or(now, |failed| now.max(failed + JUST)) + TOGETHER
    }

    /// Nothing is tried again before the pause after a failure is over.
    fn not_before(&self, at: Instant) -> Instant {
        let pause = Duration::from_secs(PAUSES[self.failures.saturating_sub(1).min(PAUSES.len() - 1)]);
        self.failed.map_or(at, |failed| at.max(failed + pause))
    }
}

/// The first of the two that ends; true for the work.
pub async fn first(work: &mut (impl Future + Unpin), other: impl Future<Output = ()>) -> bool {
    let mut other = Box::pin(other);
    poll_fn(|context| match Pin::new(&mut *work).poll(context) {
        Poll::Ready(_) => Poll::Ready(true),
        Poll::Pending => other.as_mut().poll(context).map(|()| false),
    })
    .await
}

/// The answer of some work, or None when it takes too long. The work goes on behind.
pub async fn within<T>(time: Duration, work: impl Future<Output = T>, cx: &AsyncApp) -> Option<T> {
    let (mut work, mut timer) = (Box::pin(work), cx.background_executor().timer(time));
    poll_fn(|context| {
        if let Poll::Ready(made) = work.as_mut().poll(context) {
            return Poll::Ready(Some(made));
        }
        Pin::new(&mut timer).poll(context).map(|()| None)
    })
    .await
}

impl Cloud {
    /// Rounds may come without somebody asking for them.
    pub(super) fn goes_by_itself(&self, cx: &App) -> bool {
        self.account == Account::In && prefs(cx).cloud.auto && self.has_partner(cx)
    }

    /// At the start, and for another shelf.
    pub(super) fn begin(&mut self, cx: &mut Context<Self>) {
        if self.goes_by_itself(cx) {
            self.wait(Instant::now() + FIRST, cx);
        }
        self.look_soon(cx);
    }

    pub(super) fn on_stir(&mut self, stir: &Stir, cx: &mut Context<Self>) {
        match stir {
            Stir::Opened(_) => self.back(cx),
            Stir::Changed => self.soon(cx),
            Stir::Read => {
                self.rounds.since.get_or_insert_with(Instant::now);
                if self.rounds.is_old(Instant::now()) && !self.busy() && self.goes_by_itself(cx) {
                    self.wait(self.rounds.not_before(Instant::now()), cx);
                }
            }
            Stir::Files => self.look_folder(cx),
            Stir::Moved(..) | Stir::Newer(_) | Stir::Renewed(_) | Stir::Gone(_) | Stir::Covers => {}
        }
    }

    /// A round now. One that is asked for while another goes on follows it. Whoever presses that knows the name of his folder: one that is
    /// not there is made.
    pub fn exchange(&mut self, cx: &mut Context<Self>) {
        if !self.has_partner(cx) {
            return cx.emit(CloudEvent::Failed(t("cloud.trouble.example")));
        }
        self.rounds.makes = true;
        self.round(true, cx);
    }

    /// Somebody has signed in. The usual folder is made for whoever has none yet; another one was written by hand, and may be written wrongly.
    pub(super) fn first_round(&mut self, cx: &mut Context<Self>) {
        self.rounds.makes = prefs(cx).cloud.root == CloudPrefs::default().root;
        self.round(true, cx);
    }

    /// A round for something that has just happened, unless rounds do not come by themselves.
    pub(super) fn follow(&mut self, cx: &mut Context<Self>) {
        if self.goes_by_itself(cx) {
            self.round(false, cx);
        }
    }

    /// Something has changed that the others shall hear of.
    pub(super) fn soon(&mut self, cx: &mut Context<Self>) {
        let at = self.rounds.next(Instant::now());
        if !self.busy() && self.goes_by_itself(cx) {
            self.wait_for(at, true, cx);
        }
    }

    /// A round at this moment.
    fn wait(&mut self, at: Instant, cx: &mut Context<Self>) {
        self.wait_for(at, false, cx);
    }

    /// Takes the place of the one that was due, unless that one comes earlier and waits for nothing.
    fn wait_for(&mut self, at: Instant, soft: bool, cx: &mut Context<Self>) {
        if self.rounds.due.as_ref().is_some_and(|due| !due.soft && due.at <= at) {
            return;
        }
        let time = at.saturating_duration_since(Instant::now());
        let task = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            cx.background_executor().timer(time).await;
            let _ = this.update(cx, |this, cx| {
                let idle = this.rounds.due.take().is_some_and(|due| due.idle);
                if !idle || this.rounds.active {
                    this.round(false, cx);
                }
            });
        });
        self.rounds.due = Some(Due { at, soft, idle: false, _task: task });
    }

    /// Somebody opens a book, is back at the window, or his computer wakes: has anybody read on?
    pub(super) fn back(&mut self, cx: &mut Context<Self>) {
        if self.goes_by_itself(cx) {
            let at = self.rounds.at_once(Instant::now());
            self.wait(at, cx);
        }
    }

    /// A hand is at the window again after some rest. Told whatever the hand does; when nobody was heard since, they are asked.
    pub fn touched(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let old = self.rounds.heard.is_none_or(|heard| now.saturating_duration_since(heard) >= AWAY);
        if old && self.rounds.active && !self.busy() && self.goes_by_itself(cx) {
            self.wait(self.rounds.not_before(now), cx);
        }
    }

    /// Nothing is to be sent, and the window stands in front: the next look at the others.
    fn idle(&mut self, cx: &mut Context<Self>) {
        if self.rounds.active && self.rounds.due.is_none() && self.goes_by_itself(cx) {
            self.wait_for(Instant::now() + IDLE, true, cx);
            self.rounds.due.iter_mut().for_each(|due| due.idle = true);
        }
    }

    /// What is before somebody's eyes: told by the window whenever the screen or the window in front changes.
    pub fn present(&mut self, reading: bool, active: bool, cx: &mut Context<Self>) {
        self.model.update(cx, |model, _| model.present(reading));
        let (was_reading, was_active) = (self.rounds.reading, self.rounds.active);
        (self.rounds.reading, self.rounds.active) = (reading, active);
        if !self.goes_by_itself(cx) {
            return;
        }
        let (now, old) = (Instant::now(), self.rounds.ended.is_none_or(|ended| ended.elapsed() >= AWAY));
        let unsent = self.rounds.since.is_some();
        if reading && active && !(was_reading && was_active) {
            if !was_reading || old || unsent {
                self.back(cx);
            }
        } else if was_reading && !reading || was_active && !active {
            // The book or the window is left.
            if unsent {
                self.wait(self.rounds.not_before(now), cx);
            }
        } else if active && !was_active && old {
            self.back(cx);
        }
        if active && !was_active {
            self.idle(cx);
            self.look_again(cx);
        }
    }

    fn round(&mut self, asked: bool, cx: &mut Context<Self>) {
        if self.account != Account::In || !self.has_partner(cx) {
            return;
        }
        if self.busy() {
            self.rounds.again = Some(asked || self.rounds.again.unwrap_or(false));
            return;
        }
        (self.rounds.due, self.rounds.since) = (None, None);
        self.rounds.root.clone_from(&prefs(cx).cloud.root);
        // An exchange with a folder that is not there would make it and say that all is well, while the other devices use another one.
        self.rounds.making = std::mem::take(&mut self.rounds.makes);
        let is_there = self.rounds.making || self.rounds.root == self.kept.root;
        if self.is_played(cx) {
            return self.play_round(asked, cx);
        }
        let (door, moon) = (self.way(cx), prefs(cx).cloud.moon);
        let model = self.model.read(cx);
        let (library, shelf) = (model.library(), model.shelf());
        // Its place is offered to Moon+ Reader.
        let current = shelf.open_book().filter(|book| book.here() && book.state != State::Unread).map(|book| book.id.clone());
        let round = aside("exchange", move || {
            let _turn = crate::model::lock(&door.turn);
            // What was read last is written before it is sent.
            library.flush();
            let client = door.open()?;
            if !is_there {
                client.books()?;
            }
            Ok::<_, String>(sync(library.shelf(), &client, current.as_deref(), moon))
        });
        self.rounds.going = Some(cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let round = round.await.unwrap_or_else(|| Err(t("cloud.trouble.broken").to_string()));
            let fresh = this.update(cx, |this, cx| this.model.update(cx, |model, cx| model.freshen(cx)));
            let news = match fresh {
                Ok(fresh) => fresh.await,
                Err(_) => return,
            };
            let _ = this.update(cx, |this, cx| this.ended(round, news, asked, cx));
        }));
        cx.notify();
    }

    fn ended(&mut self, round: Result<Round, String>, news: Option<News>, asked: bool, cx: &mut Context<Self>) {
        let trouble = match round {
            Ok(round) if round.complete => None,
            Ok(round) => Some(round.log),
            Err(error) => Some(vec![error]),
        };
        self.told(trouble.map(|lines| words::sentence(&lines)), news.unwrap_or_default(), asked, cx);
    }

    /// The end of a round: how it went, and what comes next.
    pub(super) fn told(&mut self, trouble: Option<(SharedString, bool)>, news: News, asked: bool, cx: &mut Context<Self>) {
        self.rounds.going = None;
        self.rounds.making = false;
        self.rounds.ended = Some(Instant::now());
        for (book, there) in &news.places {
            let title = self.model.read(cx).shelf().books.get(*book).map(|book| book.short.clone()).unwrap_or_default();
            let device = t(match there.from {
                Device::Phone => "cloud.device.phone",
                Device::Tablet => "cloud.device.tablet",
                Device::Computer => "cloud.device.computer",
                Device::Android => "cloud.device.android",
            });
            let percent = crate::ui::numbers::percent(there.share * 100.);
            self.write(fill("cloud.journal.place", &[("title", &title), ("device", &device), ("percent", &percent)]), cx);
        }
        match trouble {
            None => {
                self.rounds.forget_failures();
                self.rounds.heard = self.rounds.ended;
                self.kept.root.clone_from(&self.rounds.root);
                self.kept.exchanged = Some(clock::unix());
                let again = self.trouble.take().is_some();
                if again || news.places.is_empty() {
                    self.write(t(if again { "cloud.journal.again" } else { "cloud.journal.round" }), cx);
                }
                self.remember(cx);
            }
            Some((why, signed_out)) => {
                self.rounds.failures += 1;
                self.rounds.failed = Some(Instant::now());
                // It still has to be sent.
                self.rounds.since.get_or_insert_with(Instant::now);
                if self.trouble.as_ref() != Some(&why) {
                    self.write(why.clone(), cx);
                }
                self.trouble = Some(why.clone());
                if signed_out {
                    self.refused();
                }
                if asked {
                    cx.emit(CloudEvent::Failed(why));
                }
            }
        }
        match self.rounds.again.take() {
            Some(asked) if asked || self.goes_by_itself(cx) && self.rounds.failed.is_none() => self.round(asked, cx),
            _ if self.goes_by_itself(cx) && self.rounds.since.is_some() => {
                let at = self.rounds.next(Instant::now());
                self.wait_for(at, true, cx);
            }
            _ => self.idle(cx),
        }
        if self.lists.waits_for_a_round() && self.trouble.is_none() {
            self.look(cx);
        }
        cx.notify();
    }

    /// The window is closed: whoever starts the program now waits for its end. Everything is written down at once, and what the other
    /// devices do not know yet gets a few seconds.
    pub fn goodbye(&mut self, cx: &mut Context<Self>) -> Task<()> {
        start::leave();
        self.rounds.due = None;
        let (door, moon, library) = (self.way(cx), prefs(cx).cloud.moon, self.model.read(cx).library());
        let current = self.model.read(cx).shelf().open_book().filter(|book| book.here()).map(|book| book.id.clone());
        // Not to a folder that nobody has seen yet: there would be nobody left who hears that it is another one than he meant.
        let sends = self.goes_by_itself(cx) && !self.is_played(cx) && self.kept.root == prefs(cx).cloud.root;
        let sent = aside("goodbye", move || {
            library.flush();
            if !sends {
                return;
            }
            // A round that is going on takes it along, or it is sent after that.
            let _turn = crate::model::lock(&door.turn);
            if crate::model::lock(library.shelf()).dirty()
                && let Ok(client) = door.open()
            {
                library.last_round(|| sync(library.shelf(), &client, current.as_deref(), moon).replaced);
            }
        });
        cx.spawn(async move |_, cx| {
            if within(GOODBYE, sent, cx).await.is_none() {
                eprintln!("the end of the program did not wait for Dropbox");
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_sent_together_and_failures_make_pauses() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut rounds = Rounds { heard: Some(start), ..Rounds::default() };
        // Five seconds after the last page, thirty after the first.
        assert_eq!([0, 3, 20, 24, 27].map(|now| rounds.next(at(now)) - start), [5, 8, 25, 29, 30].map(Duration::from_secs));
        (rounds.since, rounds.failures, rounds.failed) = (None, 1, Some(at(100)));
        assert_eq!((rounds.next(at(101)), rounds.not_before(at(300))), (at(120), at(300)));
        rounds.failures = 40;
        assert_eq!(rounds.not_before(at(0)), at(1000));
        rounds.forget_failures();
        assert_eq!(rounds.not_before(at(0)), at(0));
    }

    #[test]
    fn whoever_comes_back_and_whoever_was_not_heard_is_asked_at_once() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut rounds = Rounds::default();
        // Nobody was heard yet, or not for two minutes: then a page does not wait for the next one.
        assert_eq!(rounds.next(at(0)), at(0) + TOGETHER);
        (rounds.heard, rounds.since) = (Some(at(0)), None);
        assert_eq!((rounds.next(at(119)), rounds.next(at(120))), (at(124), at(120) + TOGETHER));
        // An evening without a network. Pages wait for the next pause, but not somebody who opens a book.
        (rounds.failures, rounds.failed) = (5, Some(at(200)));
        assert_eq!(
            (rounds.next(at(210)), rounds.at_once(at(201)), rounds.at_once(at(210))),
            (at(800), at(203) + TOGETHER, at(210) + TOGETHER)
        );
        // From then on the pauses are short again.
        assert_eq!(rounds.next(at(211)), at(220));
    }
}
