//! Looking at the covers of a shelf. Each is looked at once in its life, `measures.json` in the folder of the shelf keeps what was found. A
//! shelf may come with a thousand covers that nobody has looked at yet: that goes on beside the window, those before somebody's eyes first, and
//! what was found is told several times a second. What to do with the colours is the affair of `palette`.
use super::palette::{Measure, measure};
use crate::{
    model::{Bell, lock},
    ui::{NO_ROOM, open_picture},
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

/// Lies in the folder of the shelf.
pub const FILE: &str = "measures.json";
/// What was found is written down at most so often, and at the end.
pub const WRITTEN: Duration = Duration::from_secs(3);
/// The window waits so long for the covers that it is about to show, never longer.
pub const PATIENCE: Duration = Duration::from_millis(60);
/// What is found within this time is told together.
pub const TOGETHER: Duration = Duration::from_millis(80);
/// Covers that are looked at side by side: as long as some of them are seen, and afterwards.
const SEEN_EYES: usize = 4;
const EYES: usize = 2;

/// What was found, by the name of the picture and the length of its file. The names are made of the contents: another picture is another cover.
pub type Known = HashMap<String, (u64, Measure)>;
type Found = Vec<(String, (u64, Measure))>;

pub fn name(cover: &Path) -> String {
    cover.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Covers that wait, and what was found on others; the threads that look at them share it with the window.
#[derive(Default)]
struct Line {
    covers: VecDeque<(usize, PathBuf)>,
    /// Books whose colours a screen has asked for in vain.
    seen: HashSet<usize>,
    found: Found,
    /// Threads that look at covers now.
    eyes: usize,
}

impl Line {
    /// The next cover, one that is seen before the others. `helps`: this thread is only there for those.
    fn next(&mut self, helps: bool) -> Option<PathBuf> {
        let seen = self.covers.iter().position(|(book, _)| self.seen.contains(book));
        let next = if helps { seen? } else { seen.unwrap_or(0) };
        self.covers.remove(next).map(|(_, cover)| cover)
    }

    fn is_done(&self) -> bool {
        self.covers.is_empty() && self.eyes == 0
    }
}

/// The line, somebody who waits for it in the background, and somebody who cannot go on without it.
#[derive(Default)]
struct Shared {
    line: Mutex<Line>,
    bell: Bell,
    done: Condvar,
}

/// A thread at work. However it ends, the window hears of it.
struct Eye(Arc<Shared>);

impl Eye {
    fn look(self, helps: bool) {
        loop {
            let next = lock(&self.0.line).next(helps);
            let Some(cover) = next else { return };
            let found = look_at(&cover);
            lock(&self.0.line).found.extend(found);
            self.0.bell.ring();
        }
    }
}

impl Drop for Eye {
    fn drop(&mut self) {
        lock(&self.0.line).eyes -= 1;
        self.0.bell.ring();
        self.0.done.notify_all();
    }
}

/// The covers of a shelf that nobody has looked at yet.
#[derive(Default)]
pub struct Waiting {
    shared: Arc<Shared>,
    /// Those that were asked for: what is on its way is not asked for again, and what cannot be looked at now neither.
    names: HashSet<String>,
    /// The books that are seen, as in the line.
    seen: HashSet<usize>,
}

impl Drop for Waiting {
    /// Another shelf is shown: nobody wants to know any more.
    fn drop(&mut self) {
        lock(&self.shared.line).covers.clear();
    }
}

impl Waiting {
    /// Puts the cover of a book behind the others, unless it is known or on its way already.
    pub fn add(&mut self, book: usize, cover: &Path, known: &Known) {
        let name = name(cover);
        if !known.contains_key(&name) && self.names.insert(name) {
            lock(&self.shared.line).covers.push_back((book, cover.to_owned()));
        }
    }

    /// A screen has asked for the colours of this book in vain.
    pub fn sees(&mut self, book: usize) {
        if self.seen.insert(book) {
            lock(&self.shared.line).seen.insert(book);
        }
    }

    pub fn seen(&self) -> impl Iterator<Item = usize> + '_ {
        self.seen.iter().copied()
    }

    /// Rings when something was found.
    pub fn bell(&self) -> Bell {
        self.shared.bell.clone()
    }

    /// Sees to it that somebody looks at what waits.
    pub fn go_on(&self) {
        let mut line = lock(&self.shared.line);
        let seen = line.covers.iter().any(|(book, _)| line.seen.contains(book));
        let wanted = if seen { SEEN_EYES } else { EYES }.min(line.covers.len());
        for n in line.eyes..wanted {
            line.eyes += 1;
            let eye = Eye(self.shared.clone());
            // One that cannot begin is gone at once: its end takes the line, so that is let go before.
            drop(line);
            if let Err(error) = std::thread::Builder::new().name("covers".to_owned()).spawn(move || eye.look(n >= EYES)) {
                eprintln!("no thread for the covers: {error}");
            }
            line = lock(&self.shared.line);
        }
    }

    /// Waits until everything was looked at, but not longer than this.
    pub fn wait(&self, patience: Duration) {
        let line = lock(&self.shared.line);
        drop(self.shared.done.wait_timeout_while(line, patience, |line| !line.is_done()));
    }

    /// Nothing waits, and nothing was found that nobody has taken yet.
    pub fn is_over(&self) -> bool {
        let line = lock(&self.shared.line);
        line.is_done() && line.found.is_empty()
    }

    /// What was found since the last time, and whether that was all.
    pub fn take(&self) -> (Found, bool) {
        let mut line = lock(&self.shared.line);
        (std::mem::take(&mut line.found), line.is_done())
    }
}

/// A file that is no picture is remembered as such, so that nobody tries it at every start. One that cannot be read just now is not.
fn look_at(cover: &Path) -> Option<(String, (u64, Measure))> {
    let measure = match open_picture(cover) {
        Ok(picture) => measure(&picture),
        Err(error) => {
            eprintln!("cover: {error}");
            if error.ends_with(NO_ROOM) || std::fs::read(cover).is_err() {
                return None;
            }
            Measure::NOTHING
        }
    };
    let length = std::fs::metadata(cover).map_or(0, |about| about.len());
    Some((name(cover), (length, measure)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};
    use std::{prelude::v1::test, time::Instant};

    const LONG: Duration = Duration::from_secs(20);

    /// A folder with so many covers, each of another colour, and one that is no picture.
    fn covers(name: &str, count: usize) -> (PathBuf, Vec<PathBuf>) {
        let folder = std::env::temp_dir().join(format!("orbit-measures-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let cover = |n: usize| {
            let file = folder.join(format!("{n}.img"));
            RgbImage::from_pixel(60, 90, Rgb([n as u8 * 3, 40, 200])).save_with_format(&file, image::ImageFormat::Png).unwrap();
            file
        };
        let mut covers: Vec<PathBuf> = (0..count).map(cover).collect();
        covers.push(folder.join("words.img"));
        std::fs::write(&covers[count], "this is no picture").unwrap();
        (folder, covers)
    }

    #[test]
    fn every_cover_is_looked_at_once() {
        let (folder, covers) = covers("once", 40);
        let (mut waiting, mut known) = (Waiting::default(), Known::new());
        let ask = |waiting: &mut Waiting, known: &Known| {
            covers.iter().enumerate().for_each(|(book, cover)| waiting.add(book, cover, known));
            // Two books may have the same cover, and one that is not there now may come back at another start.
            waiting.add(50, &covers[3], known);
            waiting.add(51, &folder.join("nobody"), known);
            waiting.go_on();
        };
        ask(&mut waiting, &known);
        // While that goes on, and afterwards, it is not asked for again.
        ask(&mut waiting, &known);
        waiting.wait(LONG);
        let (found, last) = waiting.take();
        assert_eq!((found.len(), last), (41, true));
        known.extend(found);
        ask(&mut waiting, &known);
        assert!(known.len() == 41 && waiting.take() == (Vec::new(), true));
        // The one that is no picture is known as such.
        assert!(known["words.img"].1 == Measure::NOTHING && known["7.img"].1 != Measure::NOTHING);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn covers_that_are_seen_come_first() {
        let mut line = Line::default();
        line.covers.extend((0..30).map(|book| (book, PathBuf::from(book.to_string()))));
        line.seen.extend([21, 8]);
        let next = |line: &mut Line, helps: bool| line.next(helps).map(|cover| name(&cover));
        assert_eq!([next(&mut line, true), next(&mut line, false)], [Some("8".to_owned()), Some("21".to_owned())]);
        // The two who only helped with these are done, the others go on from the beginning.
        assert_eq!([next(&mut line, true), next(&mut line, false), next(&mut line, false)], [None, Some("0".into()), Some("1".into())]);
        assert_eq!(line.covers.len(), 26);
    }

    #[test]
    fn nobody_waits_longer_than_he_can() {
        let (folder, covers) = covers("patience", 30);
        let mut waiting = Waiting::default();
        covers.iter().enumerate().for_each(|(book, cover)| waiting.add(book, cover, &Known::new()));
        let begun = Instant::now();
        waiting.wait(Duration::from_millis(30));
        assert!(begun.elapsed() < Duration::from_secs(5) && waiting.take() == (Vec::new(), false), "nobody has looked yet");
        waiting.go_on();
        waiting.wait(LONG);
        assert!(!waiting.is_over() && waiting.take().0.len() == 31 && waiting.is_over() && begun.elapsed() < LONG);
        // Another shelf: what still waits is forgotten.
        waiting.add(99, &folder.join("another"), &Known::new());
        let shared = waiting.shared.clone();
        drop(waiting);
        assert!(lock(&shared.line).covers.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
