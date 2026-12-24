//! Setting of chapters off the main thread.
use super::{
    set::{self, Layout, Set},
    shape::Gpui,
    source::Texts,
};
use crate::ui::meter;
use gpui::TextSystem;
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// Everything a thread needs to set the chapters of a book.
#[derive(Clone)]
pub struct Job {
    pub texts: Arc<Texts>,
    pub layout: Arc<Layout>,
    /// Room above the first page of every chapter.
    pub openings: Arc<[f32]>,
    pub system: Arc<TextSystem>,
    /// The setting it works for, and the one that is wanted now.
    pub era: u64,
    pub now: Arc<AtomicU64>,
    pub quiet: Quiet,
}

/// Until when a page turns: work that nobody waits for lets it pass. Shaping letters locks the text system, and new letters
/// of the moving pages would have to wait for it.
#[derive(Clone)]
pub struct Quiet {
    zero: Instant,
    until: Arc<AtomicU64>,
}

impl Default for Quiet {
    fn default() -> Self {
        Self { zero: Instant::now(), until: Default::default() }
    }
}

impl Quiet {
    pub fn ask(&self, length: Duration) {
        self.until.store((self.zero.elapsed() + length).as_millis() as u64, Ordering::Relaxed);
    }

    /// Somebody waits for that work now.
    pub fn hurry(&self) {
        self.until.store(0, Ordering::Relaxed);
    }

    fn wait(&self) {
        while (self.zero.elapsed().as_millis() as u64) < self.until.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Job {
    fn valid(&self) -> bool {
        self.now.load(Ordering::Relaxed) == self.era
    }

    pub fn set(&self, chapter: usize, patient: bool) -> Option<Set> {
        let source = self.texts.chapter(chapter);
        let shaper = Gpui::new(self.system.clone());
        let go_on = || {
            if patient {
                self.quiet.wait();
            }
            // Also when somebody waits for this chapter: without it a very large one held the letters of the window for half a second.
            meter::let_pass();
            self.valid()
        };
        let made = catch_unwind(AssertUnwindSafe(|| set::set(&source, chapter, &self.layout, self.openings[chapter], &shaper, &go_on)));
        // An error in the setting of one chapter must not end the program: its page stays empty and the book goes on.
        made.unwrap_or_else(|_| {
            eprintln!("chapter {chapter} cannot be set");
            Some(Set::blank(chapter, &source, &self.layout))
        })
    }

    /// Pages of every chapter, or `None` if nobody wants them any more.
    pub fn survey(&self) -> Option<Vec<u32>> {
        let shaper = Gpui::new(self.system.clone());
        let go_on = || {
            self.quiet.wait();
            meter::let_pass();
            self.valid()
        };
        let pages = |n: usize| {
            // The text system is locked half of the time: let the letters of the window through.
            std::thread::sleep(Duration::from_millis(1));
            let source = self.texts.chapter(n);
            catch_unwind(AssertUnwindSafe(|| set::count(&source, &self.layout, self.openings[n], &shaper, &go_on)))
                .unwrap_or(Some(1))
                .map(|n| n as u32)
        };
        (0..self.texts.len()).map(pages).collect()
    }
}
