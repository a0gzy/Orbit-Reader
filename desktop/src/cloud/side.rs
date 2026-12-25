//! One of the clouds: who is signed in to it, how it goes with it, what lies there. What all of them have in common stands in `Cloud`: one round
//! for all, one list of the books that are not here, one journal.
//!
//! Every cloud has pauses of its own (`Health`). One that does not answer must not make the other one wait; and one that has not been heard for an
//! hour is no reason for a round at every page.
use super::{Account, away::Look, door::Door, fetch::Sends};
use gpui::{SharedString, Task};
use orbit_core::partner::Kind;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// After the last page.
const QUIET: Duration = Duration::from_secs(5);
/// After the first one.
const LATEST: Duration = Duration::from_secs(30);
/// While somebody reads. What the others have done since is not known any more.
const READING: Duration = Duration::from_secs(120);
/// After a round that failed, by the number of failures in a row.
const PAUSES: [u64; 6] = [20, 60, 120, 300, 600, 900];
/// Somebody comes back or opens a book: that is a reason to try at once, but not again within this time after a failure.
const JUST: Duration = Duration::from_secs(3);
/// What is asked for at the same moment is one round.
pub const TOGETHER: Duration = Duration::from_millis(30);

/// What is found again at the next start.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptSide {
    /// Somebody has signed in with this key of an app; the sign-in itself lies in the vault.
    pub signed: Option<String>,
    /// The end of the last round that went well, seconds since 1970, and the folder in Dropbox it went to.
    pub exchanged: Option<u64>,
    pub root: String,
}

pub struct Side {
    pub cloud: Kind,
    pub account: Account,
    /// What is wrong, as long as it is.
    pub trouble: Option<SharedString>,
    pub kept: KeptSide,
    pub door: Door,
    pub signing: Option<Task<()>>,
    pub health: Health,
    pub look: Look,
    /// Books on their way there, and those of the other shelf, which is not seen just now.
    pub sending: Sends,
    pub parked: Sends,
    /// For a play: a program that does not know this cloud.
    pub hidden: bool,
}

impl Side {
    pub fn new(door: Door, kept: KeptSide) -> Self {
        Self {
            cloud: door.cloud(),
            account: Account::Out,
            trouble: None,
            kept,
            door,
            signing: None,
            health: Health::default(),
            look: Look::default(),
            sending: Sends::new(),
            parked: Sends::new(),
            hidden: false,
        }
    }

    pub fn is_in(&self) -> bool {
        self.account == Account::In
    }

    /// Somebody has signed in to it here, also when it wants a new sign-in just now: pages wait until it has answered. A first sign-in that
    /// did not go through is nobody's.
    pub fn is_somebodys(&self) -> bool {
        self.is_in() || self.account != Account::Out && self.kept.signed.is_some()
    }
}

/// A round that a cloud still waits for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Due {
    pub at: Instant,
    /// One more page puts it off: only that nobody turns pages is waited for.
    pub soft: bool,
    /// It has nothing to send, and is worth nothing when the window is not in front any more.
    pub idle: bool,
}

/// When a cloud was heard, and when it is asked again.
#[derive(Default)]
pub struct Health {
    /// The first change that it was not told of yet.
    pub since: Option<Instant>,
    /// The end of the last round that went well: so far what the others have done there is known.
    pub heard: Option<Instant>,
    failures: usize,
    failed: Option<Instant>,
    /// The next round that it wants by itself.
    pub due: Option<Due>,
    /// For a play: there is no network.
    pub alone: bool,
}

impl Health {
    /// The last round did not go well.
    pub fn fails(&self) -> bool {
        self.failed.is_some()
    }

    pub fn forget_failures(&mut self) {
        (self.failures, self.failed) = (0, None);
    }

    pub fn went_well(&mut self, now: Instant) {
        self.forget_failures();
        self.heard = Some(now);
    }

    pub fn went_wrong(&mut self, now: Instant) {
        self.failures += 1;
        self.failed = Some(now);
        // It still has to be sent.
        self.since.get_or_insert(now);
    }

    /// A round begins that takes everything along.
    pub fn begins(&mut self) {
        (self.due, self.since) = (None, None);
    }

    /// Whether a round that comes by itself takes this cloud along: its pause is over, or this is the moment it has waited for.
    pub fn takes_part(&self, now: Instant) -> bool {
        self.not_before(now) <= now || self.is_due(now)
    }

    pub fn is_due(&self, now: Instant) -> bool {
        self.due.is_some_and(|due| due.at <= now)
    }

    /// The moment for a round after a change now.
    pub fn next(&mut self, now: Instant) -> Instant {
        let first = *self.since.get_or_insert(now);
        self.not_before((now + if self.is_old(now) { TOGETHER } else { QUIET }).min(first + LATEST))
    }

    /// Nobody was heard for a while.
    pub fn is_old(&self, now: Instant) -> bool {
        self.is_older(now, READING)
    }

    pub fn is_older(&self, now: Instant, than: Duration) -> bool {
        self.heard.is_none_or(|heard| now.saturating_duration_since(heard) >= than)
    }

    /// The moment for a round because somebody is here. The pauses begin anew: his network may have come with him.
    pub fn at_once(&mut self, now: Instant) -> Instant {
        self.failures = self.failures.min(1);
        self.failed.map_or(now, |failed| now.max(failed + JUST)) + TOGETHER
    }

    /// Nothing is tried again before the pause after a failure is over.
    pub fn not_before(&self, at: Instant) -> Instant {
        let pause = Duration::from_secs(PAUSES[self.failures.saturating_sub(1).min(PAUSES.len() - 1)]);
        self.failed.map_or(at, |failed| at.max(failed + pause))
    }

    /// Takes the place of what was due, unless that comes earlier and waits for nothing.
    pub fn wait_for(&mut self, at: Instant, soft: bool) {
        if self.due.is_none_or(|due| due.soft || due.at > at) {
            self.due = Some(Due { at, soft, idle: false });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_sent_together_and_failures_make_pauses() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut health = Health { heard: Some(start), ..Health::default() };
        // Five seconds after the last page, thirty after the first.
        assert_eq!([0, 3, 20, 24, 27].map(|now| health.next(at(now)) - start), [5, 8, 25, 29, 30].map(Duration::from_secs));
        (health.since, health.failures, health.failed) = (None, 1, Some(at(100)));
        assert_eq!((health.next(at(101)), health.not_before(at(300))), (at(120), at(300)));
        health.failures = 40;
        assert_eq!(health.not_before(at(0)), at(1000));
        health.forget_failures();
        assert_eq!(health.not_before(at(0)), at(0));
    }

    #[test]
    fn whoever_comes_back_and_whoever_was_not_heard_is_asked_at_once() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut health = Health::default();
        // Nobody was heard yet, or not for two minutes: then a page does not wait for the next one.
        assert_eq!(health.next(at(0)), at(0) + TOGETHER);
        (health.heard, health.since) = (Some(at(0)), None);
        assert_eq!((health.next(at(119)), health.next(at(120))), (at(124), at(120) + TOGETHER));
        // An evening without a network. Pages wait for the next pause, but not somebody who opens a book.
        (health.failures, health.failed) = (5, Some(at(200)));
        assert_eq!(
            (health.next(at(210)), health.at_once(at(201)), health.at_once(at(210))),
            (at(800), at(203) + TOGETHER, at(210) + TOGETHER)
        );
        // From then on the pauses are short again.
        assert_eq!(health.next(at(211)), at(220));
    }

    #[test]
    fn a_cloud_that_fails_is_left_out_until_its_pause_is_over_or_somebody_wants_it() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut health = Health::default();
        assert!(health.takes_part(at(0)));
        health.went_wrong(at(0));
        health.went_wrong(at(20));
        assert!(!health.takes_part(at(79)) && health.takes_part(at(80)));
        // Not heard for ever, and all the same nothing is due before the pause is over.
        let next = health.next(at(30));
        health.wait_for(next, true);
        assert_eq!((next, health.is_due(at(79)), health.is_due(at(80))), (at(80), false, true));
        // Somebody opens a book.
        let now = health.at_once(at(30));
        health.wait_for(now, false);
        assert!(!health.takes_part(at(30)) && health.takes_part(at(31)));
        health.begins();
        assert!(health.due.is_none() && health.since.is_none());
        health.went_well(at(42));
        assert!(health.takes_part(at(42)) && !health.fails() && !health.is_old(at(43)));
    }

    #[test]
    fn what_comes_earlier_and_waits_for_nothing_stays() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut health = Health::default();
        let due = |health: &Health| health.due.map(|due| (due.at, due.soft));
        // One more page puts it off; a book that is opened does not wait for that.
        health.wait_for(at(5), true);
        health.wait_for(at(8), true);
        assert_eq!(due(&health), Some((at(8), true)));
        health.wait_for(at(1), false);
        health.wait_for(at(9), true);
        health.wait_for(at(9), false);
        assert_eq!(due(&health), Some((at(1), false)));
    }
}
