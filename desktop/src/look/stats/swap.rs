//! Something that gives way to another of its kind: a cover, a sentence, the days that are shown. Whoever changes his mind on
//! the way turns round where he is.
use crate::ui::prelude::*;
use std::time::Duration;

pub struct Swap<T> {
    pub before: T,
    pub now: T,
    /// How much of the new one is there.
    share: Ease,
}

impl<T: Clone + PartialEq> Swap<T> {
    pub fn new(now: T, milliseconds: u64) -> Self {
        Self { before: now.clone(), now, share: Ease::new(1.).time(Duration::from_millis(milliseconds)).curve(curve::both) }
    }

    pub fn show(&mut self, new: T) {
        if new == self.now {
            return;
        }
        let share = self.share.at;
        if new == self.before {
            std::mem::swap(&mut self.before, &mut self.now);
            self.share.set(1. - share);
        } else if share < 0.5 {
            // The one that was coming was hardly seen: another one comes in its place.
            self.now = new;
        } else {
            self.before = std::mem::replace(&mut self.now, new);
            self.share.set(1. - share);
        }
        self.share.to(1.);
    }

    /// Without any movement.
    pub fn set(&mut self, new: T) {
        (self.before, self.now) = (new.clone(), new);
        self.share.set(1.);
    }

    pub fn share(&self) -> f32 {
        self.share.at
    }

    /// For what cannot lie on each other, like words: the old one goes, then the new one comes. Which one is seen, and how much.
    pub fn seen(&self) -> (&T, f32) {
        let share = self.share.at;
        if share < 0.5 { (&self.before, 1. - 2. * share) } else { (&self.now, 2. * share - 1.) }
    }
}

impl<T> Moves for Swap<T> {
    fn step(&mut self) -> bool {
        self.share.step()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_one_goes_before_the_new_one_comes() {
        let mut swap = Swap::new(1, 200);
        assert_eq!((swap.seen(), swap.share()), ((&1, 1.), 1.));
        swap.show(2);
        assert_eq!((swap.seen(), swap.share()), ((&1, 1.), 0.));
        swap.share.set(0.25);
        // Another one meanwhile: what is seen goes on going.
        swap.show(3);
        assert_eq!((swap.before, swap.now, swap.seen()), (1, 3, (&1, 0.5)));
        swap.share.set(0.75);
        swap.show(4);
        assert_eq!((swap.before, swap.now, swap.seen()), (3, 4, (&3, 0.5)));
    }

    #[test]
    fn who_changes_his_mind_turns_round() {
        let mut swap = Swap::new(1, 200);
        swap.show(2);
        swap.share.set(0.25);
        swap.show(1);
        assert_eq!((swap.before, swap.now, swap.share(), swap.seen()), (2, 1, 0.75, (&1, 0.5)));
        swap.set(5);
        assert_eq!((swap.before, swap.now, swap.share()), (5, 5, 1.));
    }
}
