//! A data folder belongs to one program at a time: two would write over each other's books, places and hours. Whoever starts a second one
//! gets the window that is there, and the files he gave it are handed over. A program whose window was closed may still be sending something:
//! then the second one waits for its end and opens as usual.
//!
//! ```text
//! open.lock       held as long as the program runs; the number of its window, nothing before it has one and after it was closed
//! given/<n>.json  files of a second start, read and deleted by the first one when it hears the knock
//! ```
use crate::{
    disk,
    model::{Bell, lock},
    ui::win32::{self, Hwnd},
};
use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io::{Seek, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr::null,
    sync::Mutex,
    time::{Duration, Instant},
};

const LOCK: &str = "open.lock";
const GIVEN: &str = "given";
/// The other program gets so long to show its window or to end.
const PATIENCE: Duration = Duration::from_secs(15);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateEventW(security: *const c_void, by_hand: i32, set: i32, name: *const u16) -> isize;
    fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> isize;
    fn SetEvent(event: isize) -> i32;
    fn WaitForSingleObject(object: isize, milliseconds: u32) -> u32;
    fn CloseHandle(object: isize) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn IsWindow(window: Hwnd) -> i32;
}

/// The data folder as long as this program has it: a file that nobody else can write. Windows gives it back at the end of the program,
/// however that comes.
pub struct Claim(Option<File>);

/// The file of the program that runs, for its end.
static HELD: Mutex<Option<File>> = Mutex::new(None);

impl Claim {
    /// None when another program has the folder; the window of that one, if it has one.
    pub fn of(data: &Path) -> Result<Self, Option<Hwnd>> {
        const OTHERS_READ: u32 = 1;
        const TAKEN: i32 = 32;
        let file = data.join(LOCK);
        match OpenOptions::new().write(true).create(true).truncate(true).share_mode(OTHERS_READ).open(&file) {
            Ok(file) => Ok(Self(Some(file))),
            Err(error) if error.raw_os_error() == Some(TAKEN) => {
                let window = fs::read_to_string(&file).ok().and_then(|text| text.trim().parse().ok());
                // SAFETY: a number that is no window is only answered with 0.
                Err(window.filter(|&window| unsafe { IsWindow(window) } != 0))
            }
            // A folder that cannot be written: nothing to take care of.
            Err(_) => Ok(Self(None)),
        }
    }

    /// Tells which window to show to somebody who starts the program again, and keeps the folder until the end of the program.
    pub fn tell(mut self, window: Hwnd) {
        if let Some(file) = &mut self.0 {
            let _ = write!(file, "{window}").and_then(|()| file.flush());
        }
        *lock(&HELD) = self.0.take();
    }
}

/// The window is gone, and the program still has something to do. Whoever starts it now waits for that.
pub fn leave() {
    if let Some(file) = lock(&HELD).as_mut() {
        let _ = file.set_len(0).and_then(|()| file.rewind());
    }
}

/// The folder for this program. None when another one has it and its window: that one is shown and gets the files.
pub fn claim(data: &Path, files: &[PathBuf], show: bool) -> Option<Claim> {
    let begun = Instant::now();
    loop {
        match Claim::of(data) {
            Ok(claim) => return Some(claim),
            Err(Some(window)) => {
                hand_over(data, files);
                if show {
                    win32::fetch(window);
                }
                return None;
            }
            Err(None) if begun.elapsed() > PATIENCE => return None,
            // It has no window yet, or none any more.
            Err(None) => std::thread::sleep(Duration::from_millis(60)),
        }
    }
}

/// The name by which two programs with the same data folder find each other.
fn name(data: &Path) -> Vec<u16> {
    let path = fs::canonicalize(data).unwrap_or_else(|_| data.to_owned());
    let name = disk::name(&path.to_string_lossy().to_lowercase());
    format!("Local\\OrbitReader-{name:x}").encode_utf16().chain([0]).collect()
}

fn hand_over(data: &Path, files: &[PathBuf]) {
    const MODIFY: u32 = 2;
    if files.is_empty() {
        return;
    }
    let folder = data.join(GIVEN);
    let written = fs::create_dir_all(&folder).map_err(|error| error.to_string());
    let given = folder.join(format!("{}.json", std::process::id()));
    let written = written.and_then(|()| disk::write_json(&given, &files).map_err(String::from));
    if let Err(error) = written {
        eprintln!("not handed over: {error}");
    }
    // SAFETY: the name ends with 0; a handle that was opened is given back. Without the event the first program looks when it has made it.
    unsafe {
        let event = OpenEventW(MODIFY, 0, name(data).as_ptr());
        if event != 0 {
            SetEvent(event);
            CloseHandle(event);
        }
    }
}

/// Files that others have handed over, each once.
pub fn given(data: &Path) -> Vec<PathBuf> {
    let mut lists: Vec<PathBuf> = fs::read_dir(data.join(GIVEN)).into_iter().flatten().flatten().map(|file| file.path()).collect();
    lists.retain(|file| file.extension().is_some_and(|ending| ending == "json"));
    lists.sort_by_key(|file| fs::metadata(file).and_then(|data| data.modified()).ok());
    let take = |file: &PathBuf| {
        let files: Vec<PathBuf> = disk::read(file).unwrap_or_default();
        let _ = fs::remove_file(file);
        files
    };
    lists.iter().flat_map(take).collect()
}

/// Rings whenever somebody starts the program again and gives it files. A thread waits for that, which costs nothing.
pub fn hear(data: &Path) -> Bell {
    let (bell, name) = (Bell::default(), name(data));
    // What was given before anybody listened.
    bell.ring();
    let rings = bell.clone();
    let thread = std::thread::Builder::new().name("knock".into()).spawn(move || {
        const FOR_EVER: u32 = u32::MAX;
        // SAFETY: the name ends with 0. The event lives as long as the program: Windows closes it.
        unsafe {
            let event = CreateEventW(null(), 0, 0, name.as_ptr());
            while event != 0 && WaitForSingleObject(event, FOR_EVER) == 0 {
                rings.ring();
            }
        }
    });
    if let Err(error) = thread {
        eprintln!("nobody listens for a second start: {error}");
    }
    bell
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{check, headless};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("orbit-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_folder_belongs_to_one_program() {
        let folder = folder("claim");
        let first = Claim::of(&folder).unwrap_or_else(|_| panic!("the folder is free"));
        assert_eq!(Claim::of(&folder).err(), Some(None));
        // A number that is no window any more is none.
        fn write(claim: &Claim, text: &str) {
            let mut file = claim.0.as_ref().unwrap();
            file.set_len(0).and_then(|()| file.rewind()).and_then(|()| write!(file, "{text}")).unwrap();
        }
        write(&first, "2");
        assert_eq!(Claim::of(&folder).err(), Some(None));
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDesktopWindow() -> Hwnd;
        }
        // SAFETY: no arguments.
        let window = unsafe { GetDesktopWindow() };
        write(&first, &window.to_string());
        assert_eq!(Claim::of(&folder).err(), Some(Some(window)));
        // Whoever comes while it ends waits for that.
        write(&first, "");
        let ends = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(first);
        });
        let begun = Instant::now();
        assert!(claim(&folder, &[], false).is_some() && begun.elapsed() >= Duration::from_millis(150));
        ends.join().unwrap();
        assert!(Claim::of(&folder.join("nowhere")).is_ok());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn files_of_a_second_start_come_to_the_first() {
        let folder = folder("knock");
        let place = folder.clone();
        headless(async move |cx| {
            // Given before anybody listens, and after that.
            hand_over(&place, &["C:/one.epub".into()]);
            let bell = hear(&place);
            bell.rung().await;
            check!(given(&place) == [PathBuf::from("C:/one.epub")] && given(&place).is_empty(), "the first one is not there, or twice");
            cx.background_executor().timer(Duration::from_millis(50)).await;
            let from = place.clone();
            std::thread::spawn(move || hand_over(&from, &["C:/two.epub".into(), "C:/three.fb2".into()]));
            bell.rung().await;
            check!(given(&place).len() == 2, "the others are not there");
            // Nothing given is no knock.
            hand_over(&place, &[]);
            check!(given(&place).is_empty(), "something out of nothing");
            Ok(())
        });
        fs::remove_dir_all(folder).unwrap();
    }
}
