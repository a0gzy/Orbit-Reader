//! When the program falls. A window that is suddenly gone tells nobody why, and what a program with a window prints is read by nobody.
//! So what happened is written into `crash.txt` beside the library, and a box says in plain words that it happened.
//!
//! Not every panic is the end. Work on files of others is held by `catch_unwind`, wherever it runs, and threads of our own (`model::aside`, the
//! keeper, the covers) lose only that piece of work. It is noted, and nobody is disturbed. The end is a panic that nobody holds: it comes as
//! far as a call from Windows, which it cannot pass, and Rust says so with a second one; or it falls out of `main`. And one thread cannot be
//! missed: the one that gives the window its frames.
use crate::{
    ui::{fill, t},
    updates::VERSION,
};
use orbit_core::updates::REPOSITORY;
use std::{
    cell::RefCell,
    fmt::Display,
    fs::{self, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, PoisonError},
    thread,
};

const FILE: &str = "crash.txt";
/// A file longer than this begins anew: somebody sends it by hand, and the last lines are those that count.
const LONGEST: u64 = 200_000;
/// The thread of gpui that waits for the screen. Without it the window stands still for ever.
const FRAMES: &str = "VSyncProvider";
/// What Rust says of a panic that can go no further, before it ends the program.
const STUCK: [&str; 2] = ["panic in a function that cannot unwind", "panic in a destructor during cleanup"];

struct Place {
    file: PathBuf,
    /// A test: the note is written, but no box stands in the way of somebody who works at this computer.
    quiet: bool,
}

static PLACE: OnceLock<Place> = OnceLock::new();

thread_local! {
    /// The last panic of this thread. Somebody may hold it; when not, it is the reason of the end.
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
}

/// For the end of `main`: a panic that comes by here has left everything behind it.
pub struct Watch;

impl Drop for Watch {
    fn drop(&mut self) {
        if thread::panicking() {
            told(&last(), "", "main", true);
        }
    }
}

/// From now on nothing falls without a word. Before the window is opened: a graphics card that cannot do it is the first thing that fails.
pub fn watch(folder: &Path, quiet: bool) -> Watch {
    if PLACE.set(Place { file: folder.join(FILE), quiet }).is_err() {
        return Watch;
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        let payload = info.payload();
        let words = payload.downcast_ref::<&str>().copied().or_else(|| payload.downcast_ref::<String>().map(String::as_str));
        let place = info.location().map_or_else(|| "somewhere".to_owned(), ToString::to_string);
        fallen(&format!("{place}\n{}", words.unwrap_or("no words")), &windows::ways());
    }));
    windows::watch(|code, ways| {
        // A panic can come as far as this too, then its reason is known. The stack may be the very thing that is used up.
        let (what, who) =
            (format!("{}\nWindows stops it: {code:#010x}", last()), thread::current().name().unwrap_or("of Windows").to_owned());
        let end = thread::Builder::new().name("fell".into()).spawn(move || told(what.trim_start(), &ways, &who, true));
        let _ = end.map(thread::JoinHandle::join);
    });
    Watch
}

/// The window could not be opened at all. Like every other end it does not come back when somebody has read the box.
pub fn without_window(error: &dyn Display) {
    told(&format!("no window: {error:#}"), "", "main", true);
}

/// Not `take` or `set`: a thread may fall while it is already being put away.
fn last() -> String {
    LAST.try_with(|last| last.take()).unwrap_or_default()
}

fn is_stuck(what: &str) -> bool {
    STUCK.iter().any(|words| what.ends_with(words))
}

fn fallen(what: &str, ways: &str) {
    let thread = thread::current();
    let name = thread.name().unwrap_or("of Windows");
    if is_stuck(what) {
        told(&format!("{}\n{what}", last()), ways, name, true);
    } else {
        let _ = LAST.try_with(|last| last.replace(what.to_owned()));
        told(what, ways, name, name == FRAMES);
    }
}

fn told(what: &str, ways: &str, thread: &str, end: bool) {
    /// Whether it was said. Who falls while the box is open waits here, or the box would be gone with the program.
    static SAID: Mutex<bool> = Mutex::new(false);
    let Some(place) = PLACE.get() else { return };
    let head = format!(
        "{}  Orbit Reader {VERSION}, {}, thread {thread}{}",
        windows::now(),
        windows::version(),
        if end { ", the end" } else { "" }
    );
    if let Err(error) = note(&place.file, &format!("{head}\n{what}\n{ways}\n\n")) {
        eprintln!("{}: {error}", place.file.display());
    }
    if !end {
        return;
    }
    if place.quiet {
        // Only this one thread would end, and the test would wait for its window for ever.
        if thread == FRAMES {
            windows::end();
        }
        return;
    }
    let mut said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    if !std::mem::replace(&mut *said, true) {
        let words = words(what, &place.file);
        // In a thread of its own: the box hands on messages, and the window of the program must not draw itself in the middle of its fall.
        let _ =
            thread::Builder::new().name("fell".into()).spawn(move || windows::tell(&t("fell.title"), &words)).map(thread::JoinHandle::join);
    }
    // At once: Windows would write a report of its own for some seconds, and whoever starts the program again would only wake the old window.
    windows::end();
}

fn words(what: &str, file: &Path) -> String {
    let graphics = ["initialize graphics", "Device lost", "DirectX", "Direct3D", "no window"].iter().any(|word| what.contains(word));
    let (file, page) = (file.display().to_string(), format!("github.com/{REPOSITORY}/issues"));
    fill(if graphics { "fell.graphics" } else { "fell.words" }, &[("file", &file), ("page", &page)]).to_string()
}

fn note(file: &Path, text: &str) -> std::io::Result<()> {
    let long = fs::metadata(file).is_ok_and(|about| about.len() > LONGEST);
    let mut open = OpenOptions::new();
    let mut out = if long { open.write(true).truncate(true) } else { open.create(true).append(true) }.open(file)?;
    out.write_all(text.as_bytes())
}

/// The calls into Windows of this module.
mod windows {
    use std::{ffi::c_void, fmt::Write as _, ptr::null_mut, sync::OnceLock};

    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        inner: *const Record,
        address: *const c_void,
    }

    #[repr(C)]
    struct Pointers {
        record: *const Record,
        context: *const c_void,
    }

    /// OSVERSIONINFOW: its size, major, minor, build, platform, and words nobody fills any more.
    #[repr(C)]
    struct Version([u32; 5], [u16; 128]);

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetModuleHandleW(name: *const u16) -> *const u8;
        fn SetUnhandledExceptionFilter(filter: Option<unsafe extern "system" fn(*const Pointers) -> i32>) -> *const c_void;
        fn TerminateProcess(process: isize, code: u32) -> i32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(version: *mut Version) -> i32;
        fn RtlCaptureStackBackTrace(skip: u32, count: u32, frames: *mut *const u8, hash: *mut u32) -> u16;
    }

    pub fn now() -> String {
        let [year, month, day, hour, minute, second] = crate::ui::win32::wall_clock();
        format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
    }

    pub fn version() -> String {
        let mut version = Version([size_of::<Version>() as u32, 0, 0, 0, 0], [0; 128]);
        // SAFETY: a valid pointer to an OSVERSIONINFOW that says its size.
        unsafe { RtlGetVersion(&mut version) };
        let [_, major, minor, build, _] = version.0;
        format!("Windows {major}.{minor}.{build}")
    }

    /// Where the program stands in memory: its beginning and its length.
    fn body() -> (usize, usize) {
        const HEADER: usize = 0x3c;
        const LENGTH: usize = 0x50;
        // SAFETY: the module of the program itself is always there and begins with its headers.
        unsafe {
            let base = GetModuleHandleW(null_mut());
            let header = base.add(HEADER).cast::<u32>().read_unaligned() as usize;
            (base as usize, base.add(header + LENGTH).cast::<u32>().read_unaligned() as usize)
        }
    }

    /// The way that led here, as distances from the beginning of the program: with the symbols of the same build they become names.
    pub fn ways() -> String {
        let mut frames = [null_mut::<u8>().cast_const(); 60];
        // SAFETY: a valid pointer to as many places as are promised.
        let found = unsafe { RtlCaptureStackBackTrace(1, frames.len() as u32, frames.as_mut_ptr(), null_mut()) };
        let (base, length) = body();
        let mut text = String::new();
        for frame in &frames[..usize::from(found)] {
            match (*frame as usize).checked_sub(base) {
                Some(far) if far < length => drop(write!(text, "{far:x} ")),
                _ => {}
            }
        }
        text
    }

    static STRUCK: OnceLock<fn(u32, String)> = OnceLock::new();

    /// What Rust knows nothing about: memory that is not ours, a stack that is used up.
    pub fn watch(struck: fn(u32, String)) {
        unsafe extern "system" fn filter(about: *const Pointers) -> i32 {
            const LOOK_FURTHER: i32 = 0;
            // SAFETY: Windows gives two valid pointers for the length of this call.
            let (code, address) = unsafe {
                let record = &*(*about).record;
                (record.code, record.address as usize)
            };
            if let Some(struck) = STRUCK.get() {
                let (base, length) = body();
                let far = address.checked_sub(base).filter(|far| *far < length);
                struck(code, far.map_or_else(|| "outside of the program".to_owned(), |far| format!("{far:x}")));
            }
            LOOK_FURTHER
        }
        if STRUCK.set(struck).is_ok() {
            // SAFETY: the function stays for the whole life of the program.
            unsafe { SetUnhandledExceptionFilter(Some(filter)) };
        }
    }

    /// The end of the program, without anything that would still be done on the way out.
    pub fn end() {
        // SAFETY: a plain call for this very process.
        unsafe { TerminateProcess(GetCurrentProcess(), 101) };
    }

    pub fn tell(title: &str, words: &str) {
        const WARNING: u32 = 0x30;
        const TO_THE_FRONT: u32 = 0x1_0000;
        const ABOVE_ALL: u32 = 0x4_0000;
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
        let (title, words) = (wide(title), wide(words));
        // SAFETY: both texts end with a zero and live until the box is closed.
        unsafe { MessageBoxW(0, words.as_ptr(), title.as_ptr(), WARNING | TO_THE_FRONT | ABOVE_ALL) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words are those of Rust: another version of it may say them in another way.
    #[test]
    fn only_a_panic_that_nobody_holds_is_the_end() {
        extern "system" fn call_from_windows() {
            panic!("the reason");
        }
        if std::env::var_os("ORBIT_FALL").is_some() {
            call_from_windows();
        }
        let me = std::env::current_exe().unwrap();
        let name = "fell::tests::only_a_panic_that_nobody_holds_is_the_end";
        let fallen = std::process::Command::new(me).args([name, "--exact", "--nocapture"]).env("ORBIT_FALL", "1").output().unwrap();
        let said = String::from_utf8_lossy(&fallen.stderr).replace('\r', "");
        assert!(!fallen.status.success() && said.contains("the reason"), "{said}");
        assert!(said.lines().any(is_stuck), "{said}");
        assert!(!is_stuck("src/main.rs:1:1\nindex out of bounds"));
    }

    #[test]
    fn the_note_grows_and_begins_anew_when_it_is_long() {
        let file = std::env::temp_dir().join(format!("orbit-crash-{}.txt", std::process::id()));
        note(&file, "one\n").and_then(|()| note(&file, "two\n")).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "one\ntwo\n");
        note(&file, &"x".repeat(LONGEST as usize)).and_then(|()| note(&file, "three\n")).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "three\n");
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn the_words_name_the_file_and_know_the_graphics_card() {
        let file = Path::new("C:/Orbit Reader/Library/crash.txt");
        let (usual, graphics) = (words("index out of bounds", file), words("failed to initialize graphics: no adapter", file));
        assert!(usual.contains("crash.txt") && usual.contains(REPOSITORY) && !usual.contains('{'), "{usual}");
        assert!(graphics.contains("DirectX 11") && graphics.contains("crash.txt") && !graphics.contains('{'), "{graphics}");
    }

    #[test]
    fn windows_tells_where_we_are() {
        assert!(
            windows::version().starts_with("Windows 1") && windows::now().starts_with("20"),
            "{} {}",
            windows::version(),
            windows::now()
        );
        assert!(windows::ways().split_whitespace().count() > 2, "{}", windows::ways());
    }
}
