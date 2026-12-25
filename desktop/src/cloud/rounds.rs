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
//! **One round is for all clouds**: both are asked at the same time, so one question comes of it and not two, and what one of them knows reaches
//! the other. But each has pauses of its own (`side::Health`): a round takes along every cloud whose pause is over, and those that somebody
//! wants to be asked now. The rest is waited for (`Asked::resting`): a page does not count before all have answered.
//!
//! Never two rounds at once: what is asked for meanwhile is one round afterwards. A round that fails is quiet: one line in the journal, the
//! sentence of `Cloud::trouble`, and another try after a pause that grows.
//!
//! All this decides how soon somebody sees what is new, and nothing else. That no page wins over chapters that were read elsewhere does not
//! hang on it: a page counts when the others were asked after it, however long that takes (`model/places`).
use super::{
    guest::{Ends, Plan},
    side::Due,
    *,
};
use crate::model::{Device, News, State};
use gpui::{AsyncApp, WeakEntity};
use std::{
    future::{Future, poll_fn},
    pin::Pin,
    task::Poll,
    time::{Duration, Instant},
};

/// While the window stands in front and nobody does anything.
const IDLE: Duration = Duration::from_secs(600);
/// Whoever was away for less than this comes back without a round.
const AWAY: Duration = Duration::from_secs(30);
/// The first screen comes first.
const FIRST: Duration = Duration::from_millis(900);
/// After the window was closed.
const GOODBYE: Duration = Duration::from_secs(8);
/// So much of it is for all clouds. What is left then belongs to those that have answered.
const TOGETHER: Duration = Duration::from_secs(4);

/// The round that goes on: who is asked in it, and in which era of his door. A play has no plan.
struct Going {
    asked: Vec<(Kind, u64)>,
    plan: Option<Plan>,
    _task: Task<()>,
}

#[derive(Default)]
pub struct Rounds {
    going: Option<Going>,
    /// Another one is wanted after it; whether somebody has pressed a button for it.
    again: Option<bool>,
    /// The next one that comes by itself: the earliest that a cloud waits for.
    timer: Option<(Instant, Task<()>)>,
    ended: Option<Instant>,
    /// The folder in Dropbox that the present round goes to, and whether that may be made when it is not there.
    root: String,
    makes: bool,
    /// The round that goes on now makes the folder when it is not there.
    pub(super) making: bool,
    /// The reader and the window are before somebody's eyes.
    reading: bool,
    active: bool,
}

impl Rounds {
    pub fn goes(&self) -> bool {
        self.going.is_some()
    }

    /// For another shelf: only the window stands where it stood.
    pub fn anew(&self) -> Self {
        Self { reading: self.reading, active: self.active, ..Self::default() }
    }

    /// Somebody has signed out of this cloud. A round with it alone is nobody's; one that asks the other too goes on for that.
    pub fn leave(&mut self, cloud: Kind) {
        if self.going.as_ref().is_some_and(|going| going.asked.iter().all(|(asked, _)| *asked == cloud)) {
            (self.going, self.making) = (None, false);
        }
        if cloud == Kind::Dropbox {
            self.makes = false;
        }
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

/// What a cloud says at the end of a round: None when all is well, otherwise a sentence, and whether it wants a new sign-in.
pub(super) type Said = (Kind, Option<(SharedString, bool)>);

impl Cloud {
    /// Rounds may come without somebody asking for them.
    pub(super) fn goes_by_itself(&self, cx: &App) -> bool {
        self.sides.iter().any(Side::is_in) && prefs(cx).cloud.auto && self.has_partner(cx)
    }

    /// The clouds that somebody is in just now.
    fn ours(&mut self) -> impl Iterator<Item = &mut Side> {
        self.sides.iter_mut().filter(|side| side.is_in())
    }

    /// At the start, and for another shelf.
    pub(super) fn begin(&mut self, cx: &mut Context<Self>) {
        if self.goes_by_itself(cx) {
            let at = Instant::now() + FIRST;
            self.ours().for_each(|side| side.health.wait_for(at, false));
            self.arm(cx);
        }
        self.look_soon(cx);
    }

    pub(super) fn on_stir(&mut self, stir: &Stir, cx: &mut Context<Self>) {
        match stir {
            Stir::Opened(_) => self.back(cx),
            Stir::Changed => self.soon(cx),
            Stir::Read => {
                let (now, waits) = (Instant::now(), !self.busy() && self.goes_by_itself(cx));
                for side in self.ours() {
                    side.health.since.get_or_insert(now);
                    if waits && side.health.is_old(now) {
                        side.health.wait_for(side.health.not_before(now), false);
                    }
                }
                self.arm(cx);
            }
            Stir::Files => self.look_into(Place::Folder, cx),
            Stir::Moved(..) | Stir::Newer(_) | Stir::Renewed(_) | Stir::Gone(_) | Stir::Covers => {}
        }
    }

    /// A round now, with every cloud. One that is asked for while another goes on follows it. Whoever presses that knows the name of his
    /// folder: one that is not there is made.
    pub fn exchange(&mut self, cx: &mut Context<Self>) {
        if !self.has_partner(cx) {
            return cx.emit(CloudEvent::Failed(t("cloud.trouble.example")));
        }
        self.rounds.makes = true;
        self.round(true, cx);
    }

    /// Somebody has signed in to this cloud. The usual folder in Dropbox is made for whoever has none yet; another one was written by hand, and
    /// may be written wrongly.
    pub(super) fn first_round(&mut self, cloud: Kind, cx: &mut Context<Self>) {
        if cloud == Kind::Dropbox {
            self.rounds.makes = prefs(cx).cloud.root == CloudPrefs::default().root;
        }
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
        let (now, waits) = (Instant::now(), !self.busy() && self.goes_by_itself(cx));
        for side in self.ours() {
            let at = side.health.next(now);
            if waits {
                side.health.wait_for(at, true);
            }
        }
        self.arm(cx);
    }

    /// Lets the timer go off with the earliest round that a cloud waits for.
    fn arm(&mut self, cx: &mut Context<Self>) {
        let earliest = self.ours().filter_map(|side| side.health.due).map(|due| due.at).min();
        let Some(at) = earliest else { return self.rounds.timer = None };
        if self.rounds.timer.as_ref().is_some_and(|(set, _)| *set == at) {
            return;
        }
        let time = at.saturating_duration_since(Instant::now());
        let task = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            cx.background_executor().timer(time).await;
            let _ = this.update(cx, |this, cx| this.ring(cx));
        });
        self.rounds.timer = Some((at, task));
    }

    fn ring(&mut self, cx: &mut Context<Self>) {
        self.rounds.timer = None;
        let (now, active) = (Instant::now(), self.rounds.active);
        let mut wanted = false;
        for side in self.ours().filter(|side| side.health.is_due(now)) {
            match side.health.due {
                Some(Due { idle: true, .. }) if !active => side.health.due = None,
                _ => wanted = true,
            }
        }
        if wanted { self.round(false, cx) } else { self.arm(cx) }
    }

    /// Somebody opens a book, is back at the window, or his computer wakes: has anybody read on?
    pub(super) fn back(&mut self, cx: &mut Context<Self>) {
        if self.goes_by_itself(cx) {
            let now = Instant::now();
            for side in self.ours() {
                let at = side.health.at_once(now);
                side.health.wait_for(at, false);
            }
            self.arm(cx);
        }
    }

    /// A hand is at the window again after some rest. Told whatever the hand does; when nobody was heard since, they are asked.
    pub fn touched(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let old = self.ours().any(|side| side.health.is_older(now, AWAY));
        if old && self.rounds.active && !self.busy() && self.goes_by_itself(cx) {
            for side in self.ours().filter(|side| side.health.is_older(now, AWAY)) {
                side.health.wait_for(side.health.not_before(now), false);
            }
            self.arm(cx);
        }
    }

    /// Nothing is to be sent, and the window stands in front: the next look at the others.
    fn idle(&mut self, cx: &mut Context<Self>) {
        if self.rounds.active && self.goes_by_itself(cx) {
            let at = Instant::now() + IDLE;
            for side in self.ours().filter(|side| side.health.due.is_none()) {
                side.health.due = Some(Due { at, soft: true, idle: true });
            }
        }
        self.arm(cx);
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
        // A cloud that does not answer has always something that it was not told of. That is no reason to ask it again at every look.
        let unsent = self.ours().any(|side| side.health.since.is_some() && !side.health.fails());
        if reading && active && !(was_reading && was_active) {
            if !was_reading || old || unsent {
                self.back(cx);
            }
        } else if was_reading && !reading || was_active && !active {
            // The book or the window is left.
            for side in self.ours().filter(|side| side.health.since.is_some()) {
                side.health.wait_for(side.health.not_before(now), false);
            }
            self.arm(cx);
        } else if active && !was_active && old {
            self.back(cx);
        }
        if active && !was_active {
            self.idle(cx);
            self.look_again(cx);
        }
    }

    /// Somebody is signed in to these clouds as well, and they are not asked: pages wait for them.
    fn waited_for(&self, asked: &[Kind]) -> Vec<Kind> {
        self.connected().into_iter().filter(|cloud| !asked.contains(cloud)).collect()
    }

    /// `asked`: somebody wants it now, and all clouds are asked. Otherwise those that rest after a failure are left alone.
    fn round(&mut self, asked: bool, cx: &mut Context<Self>) {
        if !self.sides.iter().any(Side::is_in) || !self.has_partner(cx) {
            return;
        }
        if self.busy() {
            self.rounds.again = Some(asked || self.rounds.again.unwrap_or(false));
            return;
        }
        let now = Instant::now();
        let mut clouds = Vec::new();
        for side in self.ours().filter(|side| asked || side.health.takes_part(now)) {
            side.health.begins();
            clouds.push(side.cloud);
        }
        if clouds.is_empty() {
            return self.arm(cx);
        }
        self.rounds.timer = None;
        self.rounds.root.clone_from(&prefs(cx).cloud.root);
        if clouds.contains(&Kind::Dropbox) {
            self.rounds.making = std::mem::take(&mut self.rounds.makes);
        }
        let eras = clouds.iter().map(|cloud| (*cloud, self.side(*cloud).door.era())).collect();
        if self.is_played(cx) {
            self.rounds.going = Some(Going { asked: eras, plan: None, _task: self.play_round(clouds, asked, cx) });
            return cx.notify();
        }
        let model = self.model.read(cx);
        let (library, shelf) = (model.library(), model.shelf());
        let plan = Plan {
            unseen: !self.rounds.making && self.rounds.root != self.side(Kind::Dropbox).kept.root,
            // Its place is offered to Moon+ Reader.
            current: shelf.open_book().filter(|book| book.here() && book.state != State::Unread).map(|book| book.id.clone()),
            ..self.plan(&clouds, cx)
        };
        let (turn, work) = (self.turn.clone(), plan.clone());
        let round = aside("exchange", move || {
            let _turn = lock(&turn);
            // What was read last is written before it is sent.
            library.flush();
            work.run(&library).0
        });
        let task = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let ends = round.await.unwrap_or_else(|| clouds.iter().map(|cloud| (*cloud, Err(cloud.trouble(Code::Inner)))).collect::<Ends>());
            let fresh = this.update(cx, |this, cx| this.model.update(cx, |model, cx| model.freshen(cx)));
            let news = match fresh {
                Ok(fresh) => fresh.await,
                Err(_) => return,
            };
            let said = ends.into_iter().map(|(cloud, end)| (cloud, end.err().map(|trouble| words::sentence(&trouble)))).collect();
            let _ = this.update(cx, |this, cx| this.told(said, news.unwrap_or_default(), asked, cx));
        });
        self.rounds.going = Some(Going { asked: eras, plan: Some(plan), _task: task });
        cx.notify();
    }

    /// A round with these clouds, as far as the settings say how.
    fn plan(&self, clouds: &[Kind], cx: &App) -> Plan {
        Plan {
            doors: clouds.iter().map(|cloud| self.way_to(*cloud, cx)).collect(),
            resting: self.waited_for(clouds),
            unseen: false,
            moon: prefs(cx).cloud.moon,
            current: None,
            heard: Arc::default(),
        }
    }

    /// The end of a round: how it went with every cloud, and what comes next.
    pub(super) fn told(&mut self, said: Vec<Said>, news: News, asked: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        let eras = self.rounds.going.take().map(|going| going.asked).unwrap_or_default();
        (self.rounds.making, self.rounds.ended) = (false, Some(now));
        self.write_places(&news, cx);
        let (mut went, mut wrong, mut back) = (false, None, Vec::new());
        for (cloud, trouble) in said {
            // Somebody has signed out of it meanwhile, or in anew: this is not about him.
            if !self.side(cloud).is_in() || !eras.contains(&(cloud, self.side(cloud).door.era())) {
                continue;
            }
            let root = self.rounds.root.clone();
            let side = self.side_mut(cloud);
            let Some((why, signed_out)) = trouble else {
                went = true;
                side.health.went_well(now);
                side.kept.exchanged = Some(clock::unix());
                if cloud == Kind::Dropbox {
                    side.kept.root = root;
                }
                if side.trouble.take().is_some() {
                    back.push(cloud);
                }
                continue;
            };
            side.health.went_wrong(now);
            if side.trouble.replace(why.clone()).as_ref() != Some(&why) {
                self.write(why.clone(), cx);
            }
            if signed_out {
                self.refused(cloud);
            }
            wrong.get_or_insert(why);
        }
        for cloud in &back {
            let alone = self.connected().len() == 1;
            self.write(if alone { t("cloud.journal.again") } else { fill_of(*cloud, "cloud.journal.again.of", &[]) }, cx);
        }
        // Only when it holds for all of them.
        let all_is_well = went && self.sides.iter().all(|side| !side.is_somebodys() || side.is_in() && side.trouble.is_none());
        if all_is_well && back.is_empty() && news.places.is_empty() {
            self.write(t("cloud.journal.round"), cx);
        }
        self.remember(cx);
        if let Some(why) = wrong.filter(|_| asked) {
            cx.emit(CloudEvent::Failed(why));
        }
        self.what_comes_next(cx);
        cx.notify();
    }

    /// The journal tells who has read on elsewhere.
    fn write_places(&mut self, news: &News, cx: &mut Context<Self>) {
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
    }

    fn what_comes_next(&mut self, cx: &mut Context<Self>) {
        let (now, goes) = (Instant::now(), self.goes_by_itself(cx));
        // What came while the round went on, and what a cloud that did not answer still has to hear.
        for side in self.ours().filter(|side| goes && side.health.since.is_some()) {
            let at = side.health.next(now);
            side.health.wait_for(at, true);
        }
        let some_answer = self.ours().any(|side| !side.health.fails());
        match self.rounds.again.take() {
            Some(asked) if asked || goes && some_answer => self.round(asked, cx),
            _ => self.idle(cx),
        }
        // A list that did not come is asked for again when the cloud answers.
        let waiting: Vec<Kind> =
            self.ours().filter(|side| side.look.waits_for_a_round() && side.trouble.is_none()).map(|side| side.cloud).collect();
        waiting.into_iter().for_each(|cloud| self.look_into(Place::Cloud(cloud), cx));
    }

    /// The window is closed: whoever starts the program now waits for its end. Everything is written down at once, and what the other
    /// devices do not know yet gets a few seconds.
    pub fn goodbye(&mut self, cx: &mut Context<Self>) -> Task<()> {
        start::leave();
        // Whoever still signs in over there does it in vain.
        self.page = None;
        self.rounds.timer = None;
        let (library, turn) = (self.model.read(cx).library(), self.turn.clone());
        let goes = self.goes_by_itself(cx) && !self.is_played(cx);
        let root = &prefs(cx).cloud.root;
        // Not to a folder that nobody has seen yet: there would be nobody left who hears that it is another one than he meant.
        let ready = |side: &&Side| goes && side.is_in() && (side.cloud != Kind::Dropbox || side.kept.root == *root);
        // One that does not answer just now would take the few seconds from the other one, and does so after every close.
        let some_answer = self.sides.iter().filter(ready).any(|side| !side.health.fails());
        let clouds: Vec<Kind> =
            self.sides.iter().filter(ready).filter(|side| !some_answer || !side.health.fails()).map(|side| side.cloud).collect();
        let current = self.model.read(cx).shelf().open_book().filter(|book| book.here()).map(|book| book.id.clone());
        let plan = Plan { current, ..self.plan(&clouds, cx) };
        let (first, of) = (plan.clone(), library.clone());
        // It may be the round that goes on already in which one of them hangs.
        let plans = [Some(plan), self.rounds.going.as_ref().and_then(|going| going.plan.clone())];
        let sent = aside("goodbye", move || {
            of.flush();
            // A round that is going on takes it along, or it is sent after that.
            let _turn = lock(&turn);
            let owes = clouds.iter().any(|cloud| lock(of.shelf()).owes(*cloud));
            if owes {
                of.last_round(|| first.run(&of).1);
            }
        });
        cx.spawn(async move |_, cx| {
            let mut sent = Box::pin(sent);
            if within(TOGETHER, &mut sent, cx).await.is_some() {
                return;
            }
            let rest = GOODBYE - TOGETHER;
            let over = match plans.into_iter().flatten().find(Plan::is_held_up) {
                // One of them hangs, and the round waits for it. The others hear at least what is known without it.
                Some(plan) => {
                    let last = aside("goodbye to the others", move || library.last_round(|| plan.without_the_silent().run(&library).1));
                    within(rest, last, cx).await.is_some()
                }
                None => within(rest, sent, cx).await.is_some(),
            };
            if !over {
                eprintln!("the end of the program did not wait for the clouds");
            }
        })
    }
}
