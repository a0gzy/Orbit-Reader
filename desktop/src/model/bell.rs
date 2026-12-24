//! Work beside the window: a bell that another thread rings for it, a gate that lets only a few in, and threads of their own for whatever
//! waits for a network or reads the files of others. The threads of gpui are few and shall not wait for anybody; and what breaks there is the
//! end of the program, here it is only an answer that does not come.
use std::{
    collections::VecDeque,
    future::{Future, poll_fn},
    sync::{Arc, Mutex, MutexGuard},
    task::{Poll, Waker},
};

/// A panic of another thread must not make what it held unusable.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Somebody waits for it, somebody else rings it, from any thread. Ringing twice before it was heard is ringing once.
#[derive(Clone, Default)]
pub struct Bell(Arc<Mutex<(bool, Option<Waker>)>>);

impl Bell {
    pub fn ring(&self) {
        let waker = {
            let mut bell = lock(&self.0);
            bell.0 = true;
            bell.1.take()
        };
        waker.into_iter().for_each(Waker::wake);
    }

    /// Comes to its end when the bell was rung since the last time.
    pub fn rung(&self) -> impl Future<Output = ()> + use<> {
        let bell = self.0.clone();
        poll_fn(move |context| {
            let mut bell = lock(&bell);
            if std::mem::take(&mut bell.0) {
                return Poll::Ready(());
            }
            bell.1 = Some(context.waker().clone());
            Poll::Pending
        })
    }
}

/// Lets so many in at the same time, in the order in which they came: whoever drops a hundred files on the window has not the memory for all
/// of them at once.
#[derive(Clone)]
pub struct Gate(Arc<Mutex<(usize, VecDeque<Bell>)>>);

/// A place before the gate, and behind it. When it goes the next one comes in.
pub struct Pass {
    gate: Gate,
    bell: Bell,
}

impl Gate {
    pub fn new(places: usize) -> Self {
        Self(Arc::new(Mutex::new((places, VecDeque::new()))))
    }

    pub fn line_up(&self) -> Pass {
        let bell = Bell::default();
        let mut gate = lock(&self.0);
        match gate.0.checked_sub(1) {
            Some(free) => {
                gate.0 = free;
                bell.ring();
            }
            None => gate.1.push_back(bell.clone()),
        }
        Pass { gate: self.clone(), bell }
    }
}

impl Pass {
    pub fn comes_in(&self) -> impl Future<Output = ()> + use<> {
        self.bell.rung()
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        let mut gate = lock(&self.gate.0);
        // Nobody waits here any more.
        if let Some(at) = gate.1.iter().position(|bell| Arc::ptr_eq(&bell.0, &self.bell.0)) {
            gate.1.remove(at);
            return;
        }
        match gate.1.pop_front() {
            Some(next) => next.ring(),
            None => gate.0 += 1,
        }
    }
}

/// Room for the calls of a thread of ours. A book may have its parts in each other a thousand times; Windows only promises this room and
/// gives it when it is needed.
const STACK: usize = 64 << 20;

/// Rings when a thread ends, however it does.
struct AtTheEnd(Bell);

impl Drop for AtTheEnd {
    fn drop(&mut self) {
        self.0.ring();
    }
}

/// Does work on a thread of its own. None when it came to no end. Nobody has to wait for the answer: the thread goes on without that.
pub fn aside<T: Send + 'static, W: FnOnce() -> T + Send + 'static>(name: &str, work: W) -> impl Future<Output = Option<T>> + use<T, W> {
    let (bell, made) = (Bell::default(), Arc::new(Mutex::new(None)));
    let (end, target) = (AtTheEnd(bell.clone()), made.clone());
    let thread = std::thread::Builder::new().name(name.to_owned()).stack_size(STACK).spawn(move || {
        let end = end;
        *lock(&target) = Some(work());
        drop(end);
    });
    if let Err(error) = thread {
        eprintln!("no thread for {name}: {error}");
    }
    async move {
        bell.rung().await;
        lock(&made).take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{check, headless};
    use std::time::{Duration, Instant};

    #[test]
    fn only_a_few_come_in_at_once_and_in_their_order() {
        let is_in = |pass: &Pass| lock(&pass.bell.0).0;
        let gate = Gate::new(2);
        let mut line: Vec<Pass> = (0..5).map(|_| gate.line_up()).collect();
        let who = |line: &[Pass]| line.iter().map(is_in).collect::<Vec<_>>();
        assert_eq!(who(&line), [true, true, false, false, false]);
        // One goes away before it was in, one that was in goes out.
        drop(line.remove(3));
        drop(line.remove(0));
        assert_eq!(who(&line), [true, true, false]);
        line.clear();
        assert_eq!(who(&[gate.line_up(), gate.line_up(), gate.line_up()]), [true, true, false]);
        let empty = lock(&gate.0);
        assert_eq!((empty.0, empty.1.len()), (2, 0));
    }

    #[test]
    fn a_thread_of_ours_has_room_for_deep_books() {
        fn deep(n: usize) -> usize {
            let room = std::hint::black_box([n; 64]);
            if n == 0 { 0 } else { deep(n - 1) + room[n % 64] / n }
        }
        headless(async |_| {
            let found = aside("test", || deep(10_000)).await;
            check!(found == Some(10_000), "{found:?}");
            Ok(())
        });
    }

    #[test]
    fn work_beside_the_window_wakes_who_waits_for_it() {
        headless(async |cx| {
            let begun = Instant::now();
            let made = aside("test", || {
                std::thread::sleep(Duration::from_millis(30));
                7
            });
            check!(made.await == Some(7) && begun.elapsed() >= Duration::from_millis(30), "{:?}", begun.elapsed());
            // One that breaks is an end too.
            let broken = aside("test", || -> u32 { std::panic::resume_unwind(Box::new(())) });
            check!(broken.await.is_none(), "an answer of a broken thread");
            let bell = Bell::default();
            let far = bell.clone();
            cx.spawn(async move |_| far.ring()).detach();
            bell.rung().await;
            // Heard is heard.
            bell.ring();
            bell.ring();
            bell.rung().await;
            check!(!lock(&bell.0).0, "it still rings");
            Ok(())
        });
    }
}
