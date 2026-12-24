//! The clock of everything that is seen. It runs with the real one. While a film is recorded somebody holds it and moves it on by one
//! picture after another, however long that picture took to draw: so every movement is even.
//!
//! Whatever moves, waits or counts for the eye asks `now()` and waits with `rest(time, cx).await`. Work that is only measured or held
//! back (files, setting of chapters, memory) keeps the real clock.
use gpui::{AsyncApp, Task};
use std::{
    cell::{Cell, RefCell},
    future::{Future, poll_fn},
    pin::Pin,
    sync::{
        LazyLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    task::{Poll, Waker},
    time::{Duration, Instant},
};

static ZERO: LazyLock<Instant> = LazyLock::new(Instant::now);
const RUNS: u64 = u64::MAX;
/// Nanoseconds after `ZERO` where it is held, or `RUNS`.
static HELD: AtomicU64 = AtomicU64::new(RUNS);
/// Nanoseconds that it is late, because it was held once.
static LATE: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// Somebody may hold the clock: then everybody who waits has to be known.
    static WATCHED: Cell<bool> = const { Cell::new(false) };
    static WAITING: RefCell<Vec<Waker>> = const { RefCell::new(Vec::new()) };
}

pub fn now() -> Instant {
    match HELD.load(Relaxed) {
        RUNS => Instant::now() - Duration::from_nanos(LATE.load(Relaxed)),
        held => *ZERO + Duration::from_nanos(held),
    }
}

/// Time since a moment of this clock.
pub fn since(moment: Instant) -> Duration {
    now().saturating_duration_since(moment)
}

/// How far it is behind the real one.
pub fn late() -> Duration {
    Instant::now().saturating_duration_since(now())
}

pub fn is_held() -> bool {
    HELD.load(Relaxed) != RUNS
}

/// Said before anybody waits, by whoever may hold the clock later.
pub fn watch() {
    WATCHED.set(true);
}

fn wake() {
    WAITING.take().iter().for_each(Waker::wake_by_ref);
}

/// It stands from now on.
pub fn hold() {
    let zero = *ZERO;
    HELD.store(now().saturating_duration_since(zero).as_nanos() as u64, Relaxed);
    wake();
}

/// The next picture, for a clock that is held.
pub fn forward(by: Duration) {
    if is_held() {
        HELD.fetch_add(by.as_nanos() as u64, Relaxed);
        wake();
    }
}

/// It runs again, from where it stands.
pub fn release() {
    if is_held() {
        LATE.store(late().as_nanos() as u64, Relaxed);
        HELD.store(RUNS, Relaxed);
        wake();
    }
}

/// A pause by this clock; `cx.background_executor().timer(..)` would be one by the real clock.
pub fn rest(time: Duration, cx: &AsyncApp) -> impl Future<Output = ()> + use<> {
    let (until, executor) = (now() + time, cx.background_executor().clone());
    let mut real: Option<Task<()>> = None;
    poll_fn(move |context| {
        let left = until.saturating_duration_since(now());
        if left.is_zero() {
            return Poll::Ready(());
        }
        if WATCHED.get() {
            WAITING.with_borrow_mut(|all| all.push(context.waker().clone()));
        }
        if is_held() {
            real = None;
            return Poll::Pending;
        }
        Pin::new(real.get_or_insert_with(|| executor.timer(left))).poll(context)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{check, headless};

    #[test]
    fn a_held_clock_goes_step_by_step_and_wakes_those_who_wait() {
        headless(async |cx| {
            watch();
            let woke = std::rc::Rc::new(Cell::new(0));
            for time in [50, 100] {
                let (woke, pause) = (woke.clone(), rest(Duration::from_millis(time), cx));
                cx.spawn(async move |_| {
                    pause.await;
                    woke.set(woke.get() + time);
                })
                .detach();
            }
            hold();
            let begun = now();
            // Real time passes, this one does not.
            cx.background_executor().timer(Duration::from_millis(130)).await;
            check!(now() == begun && woke.get() == 0, "{}", woke.get());
            forward(Duration::from_millis(60));
            cx.background_executor().timer(Duration::from_millis(5)).await;
            check!(since(begun) == Duration::from_millis(60) && woke.get() == 50, "{}", woke.get());
            let late = late();
            check!(late >= Duration::from_millis(70), "{late:?}");
            release();
            // From where it stood, and late for ever.
            check!(since(begun) < Duration::from_millis(80), "{:?}", since(begun));
            cx.background_executor().timer(Duration::from_millis(80)).await;
            check!(woke.get() == 150, "{}", woke.get());
            LATE.store(0, Relaxed);
            Ok(())
        });
    }
}
