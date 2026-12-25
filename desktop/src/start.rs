//! What is settled before there is a window, and after it is gone: the folders of the program, what the old program leaves to it, files on
//! the command line, a program that runs already (`claim`).
//!
//! Without `--data` the library is `Documents/Orbit Reader/Library`, wherever Windows has the documents of this person. For trials
//! `--data` names another folder; it may hold two shelves, `mine` and `example`, or be one itself. **No test and no play touches the
//! library of a person, his Dropbox or his recycle bin**: without `--data` they do not even start, and with it (`is_trial`) the program
//! speaks only to a stand-in for Dropbox.
//!
//! The library of the old program lies in `Data` beside `Library`. It is only read: `Model::new` takes it over at the first start, in the
//! background, and `settings` makes settings of this program out of what came along.
mod claim;

pub use claim::{Claim, claim, given, hear, leave};

use crate::{
    model,
    prefs::{Columns, Page, Prefs, Tongue, Turn},
    ui::win32,
};
use gpui::App;
use orbit_core::{
    catalog,
    legacy::{self, Carried},
    shelf::{Shelf, read_patiently, write_atomic},
};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::LazyLock,
};

/// Options of the command line that are followed by a value: what comes after one of them is no file to open.
const VALUES: [&str; 12] =
    ["--data", "--shelf", "--screen", "--size", "--at", "--play", "--out", "--now", "--fill", "--moon-check", "--server", "--language"];
/// Size of the letters in the old program that nobody had changed.
const OLD_FONT: f32 = 21.;

/// Whether an option stands on the command line.
fn has(option: &str) -> bool {
    std::env::args().any(|arg| arg == option)
}

/// A folder for trials is open, not the library of a person.
pub fn is_trial() -> bool {
    static TRIAL: LazyLock<bool> = LazyLock::new(|| cfg!(test) || ["--data", "--play", "--background"].into_iter().any(has));
    *TRIAL
}

/// Nobody sits before the window: nothing may come to the front, no browser is opened.
pub fn is_alone() -> bool {
    static ALONE: LazyLock<bool> = LazyLock::new(|| cfg!(test) || ["--play", "--background"].into_iter().any(has));
    *ALONE
}

/// `--server http://127.0.0.1:8791`: the stand-in for Dropbox that a trial speaks to. The core takes only one on this computer.
pub fn server() -> Option<String> {
    static SERVER: LazyLock<Option<String>> = LazyLock::new(|| std::env::args().skip_while(|arg| arg != "--server").nth(1));
    SERVER.clone().filter(|_| is_trial())
}

/// The command line wants the invented books, for a trial or for pictures: then nobody has to be led back from them.
pub fn wants_example() -> bool {
    static WANTS: LazyLock<bool> =
        LazyLock::new(|| std::env::args().skip_while(|arg| arg != "--shelf").nth(1).is_some_and(|shelf| shelf != "mine"));
    *WANTS
}

/// What this start settles about the language: `--language en` of a trial, and that a library which begins now follows Windows. None: what was
/// chosen before stays, and a library that is older than the choice goes on in Russian until somebody chooses.
pub fn tongue(prefs: &Prefs, own_shelf: &Path, data: &Path) -> Option<Tongue> {
    let asked = std::env::args().skip_while(|arg| arg != "--language").nth(1).filter(|_| is_trial());
    if let Some(name) = asked {
        let known = Tongue::try_from(name);
        return known.map_err(|error| eprintln!("--language: {error}")).ok();
    }
    (prefs.language.is_none() && !is_trial() && is_new(own_shelf, data)).then_some(Tongue::System)
}

/// Nobody has a book here yet, and none waits in the library of the old program.
fn is_new(own_shelf: &Path, data: &Path) -> bool {
    let has_books = std::fs::read_dir(own_shelf.join("books")).is_ok_and(|mut folders| folders.next().is_some());
    !has_books && !has_old_program(data)
}

/// `Documents/Orbit Reader`: everything of the program that a person may want to find.
pub fn home() -> PathBuf {
    static HOME: LazyLock<PathBuf> = LazyLock::new(|| win32::documents().join("Orbit Reader"));
    HOME.clone()
}

/// The data folder without `--data`.
pub fn library() -> PathBuf {
    home().join("Library")
}

/// The library of the old program: `Data` beside that of this one.
pub fn old_library(data: &Path) -> PathBuf {
    data.with_file_name("Data")
}

/// Whether the old program is still there beside this one. Both have one sign-in to Dropbox.
pub fn has_old_program(data: &Path) -> bool {
    old_library(data).join("state.json").is_file()
}

/// The mark of this computer, by which a library that was copied here is told from the one that was here all the time (`Shelf::settle`): two
/// computers with one library would take each other's minutes for their own. It lies in `%LOCALAPPDATA%/Orbit Reader/installation`, where no
/// copy of the documents takes it along, and is made at the first start. Empty when it can neither be read nor kept: then nobody can tell, and
/// the library stays what it was. A trial never looks there: its mark is what somebody has written into `<shelf>.installation` beside its shelf.
pub fn installation(shelf: &Path) -> String {
    if is_trial() {
        return read_mark(&shelf.with_extension("installation")).ok().flatten().unwrap_or_default();
    }
    let Some(folder) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|folder| folder.is_absolute()) else {
        return String::new();
    };
    mark(&folder.join("Orbit Reader").join("installation")).unwrap_or_else(|error| {
        eprintln!("the mark of this computer: {error}");
        String::new()
    })
}

/// The mark in this file, None when there is none. An error says that there is a file, but not what is in it.
fn read_mark(file: &Path) -> Result<Option<String>, String> {
    let is_word = |mark: &&str| !mark.is_empty() && mark.bytes().all(|byte| byte.is_ascii_alphanumeric());
    match read_patiently(file) {
        // A file that Windows has filled with zeros after a power cut holds no mark: they would all be the same.
        Ok(bytes) => Ok(std::str::from_utf8(&bytes).ok().map(str::trim).filter(is_word).map(str::to_owned)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// The mark in this file, which is made when there is none yet. Only one that lies there is one: with another at every start the library would
/// be that of another computer every time.
fn mark(file: &Path) -> Result<String, String> {
    if let Some(mark) = read_mark(file)? {
        return Ok(mark);
    }
    let mark = Shelf::new_mark();
    std::fs::create_dir_all(file.parent().unwrap_or(file)).map_err(|error| error.to_string())?;
    write_atomic(file, mark.as_bytes())?;
    Ok(mark)
}

/// Where book files lie that come from Dropbox, and where new ones are looked for.
pub fn books_folder(prefs: &Prefs) -> PathBuf {
    prefs.books.folder.clone().unwrap_or_else(|| home().join("Books"))
}

/// The same, but a trial without a folder of its own has one in its shelf: it must neither look into that of a person nor write there. Its
/// name is another one than that of `books`, where the core keeps the texts: Windows does not tell capitals apart.
pub fn books_folder_of(prefs: &Prefs, shelf: &Path) -> PathBuf {
    if prefs.books.folder.is_none() && is_trial() { shelf.join("Book files") } else { books_folder(prefs) }
}

/// Files that Windows gives the program: "Open with", or a book that was dropped on its icon.
pub fn files(args: &[String]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if VALUES.contains(&arg.as_str()) {
            args.next();
        } else if !arg.starts_with("--")
            && Path::new(arg).file_name().is_some_and(|name| orbit_core::cloud::is_book(&name.to_string_lossy()))
        {
            // Another program may stand in another folder.
            found.push(std::path::absolute(arg).unwrap_or_else(|_| PathBuf::from(arg)));
        }
    }
    found
}

/// Shows a file in its folder. Tests only say so: Explorer would stand before the work of somebody else.
pub fn reveal(file: &Path, cx: &App) {
    if is_alone() { println!("explorer: a file") } else { cx.reveal_path(file) }
}

/// Opens a folder; one that does not exist yet is made.
pub fn open_folder(folder: &Path, cx: &App) {
    if is_alone() {
        return println!("explorer: a folder");
    }
    if let Err(error) = std::fs::create_dir_all(folder) {
        eprintln!("{}: {error}", folder.display());
    }
    cx.open_with_system(folder);
}

/// Shows a page in the browser. Tests only say which one.
pub fn browse(url: &str) {
    if is_alone() {
        println!("browser: {url}");
    } else if !win32_open(url) {
        eprintln!("no browser for {url}");
    }
}

fn win32_open(url: &str) -> bool {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(window: isize, verb: *const u16, file: *const u16, args: *const u16, folder: *const u16, how: i32) -> isize;
    }
    // Only pages: a path would start a program.
    if !["https://", "http://127.0.0.1", "http://localhost"].iter().any(|beginning| url.starts_with(beginning)) {
        return false;
    }
    let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    // SAFETY: the text ends with 0 and lives until the call returns; without a verb Windows takes the usual one.
    unsafe { ShellExecuteW(0, std::ptr::null(), url.as_ptr(), std::ptr::null(), std::ptr::null(), 1) > 32 }
}

/// What the old program leaves to this one besides the library itself.
pub fn carried(shelf: &Path) -> Option<Carried> {
    legacy::carried(shelf)
}

/// Its settings, as far as this program has the same ones. The light of the look and the paper are new, they begin as they are meant. Taking
/// them twice is the same as once: a start may end before they are written.
pub fn settings(carried: &Carried, prefs: &mut Prefs) {
    let usual = Page::default().size;
    prefs.page.size = if (carried.font - OLD_FONT).abs() < 0.1 {
        usual
    } else {
        // Its letters were counted in other units; halves are fine enough.
        (usual * carried.font / OLD_FONT * 2.).round().clamp(28., 68.) / 2.
    };
    prefs.page.columns = if carried.spread { Columns::Auto } else { Columns::One };
    prefs.page.turn = match carried.turn {
        legacy::Turn::Turn | legacy::Turn::Slide => Turn::Slide,
        legacy::Turn::Fade => Turn::Fade,
        legacy::Turn::Off => Turn::Still,
    };
    let dropbox = &carried.dropbox;
    (prefs.cloud.app_key, prefs.cloud.root) = (dropbox.app_key.trim().to_owned(), dropbox.root.clone());
    (prefs.cloud.moon, prefs.cloud.test_server) = (dropbox.moon, dropbox.test_server.clone());
    // The old one exchanged with Dropbox by itself, whatever its switch for the other ways said.
    prefs.cloud.auto = true;
    prefs.books.folder.clone_from(&carried.books_folder);
    (prefs.updates.check, prefs.updates.checked_at) = (carried.updates, carried.update_checked_at);
    prefs.updates.skipped.clone_from(&carried.skipped_version);
}

/// How the old program showed the shelf. None when nobody had changed that there: then this one shows it in its own way.
pub fn view(carried: &Carried) -> Option<model::View> {
    let old = &carried.view;
    if *old == catalog::View::default() {
        return None;
    }
    Some(model::View {
        group: old.group,
        sort: match old.sort {
            catalog::Sort::Recent => model::Sort::Recent,
            catalog::Sort::Title => model::Sort::Title,
            catalog::Sort::Author => model::Sort::Author,
            catalog::Sort::Added => model::Sort::Added,
            catalog::Sort::Progress => model::Sort::Progress,
        },
        unread: old.unread,
        reading: old.reading,
        finished: old.finished,
        ..model::View::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::dropbox::Config;

    #[test]
    fn only_books_of_the_command_line_are_opened() {
        let args =
            ["orbit.exe", "--data", "D:/a.epub", "C:/my books/One.EPUB", "--background", "C:/two.fb2.zip", "C:/picture.png", "C:/notes.md"];
        let args = args.map(str::to_owned);
        assert_eq!(files(&args), ["C:/my books/One.EPUB", "C:/two.fb2.zip", "C:/notes.md"].map(|file| std::path::absolute(file).unwrap()));
        assert!(files(&["orbit.exe".to_owned()]).is_empty());
        assert!(files(&["orbit.exe".to_owned(), "one.txt".to_owned()])[0].is_absolute());
    }

    #[test]
    fn the_folders_stand_beside_each_other() {
        assert!(home().is_absolute() && library().parent() == Some(home().as_path()));
        assert_eq!(old_library(&library()), home().join("Data"));
        let mut prefs = Prefs::default();
        assert_eq!(books_folder(&prefs), home().join("Books"));
        // A test never looks into that one.
        assert_eq!(books_folder_of(&prefs, Path::new("D:/Trial")), PathBuf::from("D:/Trial/Book files"));
        prefs.books.folder = Some("D:/Books".into());
        assert_eq!((books_folder(&prefs), books_folder_of(&prefs, Path::new("D:/Trial"))), ("D:/Books".into(), "D:/Books".into()));
    }

    #[test]
    fn only_a_library_that_begins_now_follows_windows() {
        let folder = std::env::temp_dir().join(format!("orbit-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let data = folder.join("Library");
        assert!(is_new(&data, &data));
        // It was opened once, and nobody has put a book there.
        std::fs::create_dir_all(data.join("books")).unwrap();
        assert!(is_new(&data, &data));
        std::fs::create_dir_all(data.join("books").join("one")).unwrap();
        assert!(!is_new(&data, &data));
        // The books of the old program will come over in a moment.
        let other = folder.join("Other").join("Library");
        std::fs::create_dir_all(folder.join("Other").join("Data")).unwrap();
        std::fs::write(folder.join("Other").join("Data").join("state.json"), "{}").unwrap();
        assert!(!is_new(&other, &other));
        std::fs::remove_dir_all(folder).unwrap();
        // A trial speaks Russian unless it is asked for something else.
        assert_eq!(tongue(&Prefs::default(), Path::new("D:/None"), Path::new("D:/None")), None);
    }

    #[test]
    fn the_mark_of_this_computer_is_made_once_and_never_guessed() {
        use std::{fs, os::windows::fs::OpenOptionsExt};
        let folder = std::env::temp_dir().join(format!("orbit-mark-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let file = folder.join("Orbit Reader/installation");
        let first = mark(&file).unwrap();
        assert_eq!((first.len(), mark(&file), read_mark(&file)), (32, Ok(first.clone()), Ok(Some(first.clone()))));
        // Somebody has it for himself: that is no reason to make another one.
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
        assert!(mark(&file).is_err());
        drop(held);
        assert_eq!(mark(&file), Ok(first.clone()));
        // Nothing but zeros, as after a power cut.
        fs::write(&file, [0; 32]).unwrap();
        let second = mark(&file).unwrap();
        assert!(second.len() == 32 && second != first && mark(&file) == Ok(second));
        // Where nothing can be written there is none.
        assert!(mark(&file.join("installation")).is_err());

        // A trial has the one that lies beside its shelf, and makes none.
        let shelf = folder.join("Library");
        assert_eq!((installation(&shelf), shelf.with_extension("installation").exists()), (String::new(), false));
        fs::write(folder.join("Library.installation"), "notebook\n").unwrap();
        assert_eq!(installation(&shelf), "notebook");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_settings_of_the_old_program_come_along() {
        let carried = |font: f32| Carried {
            from_backup: false,
            books: 1,
            without_file: Vec::new(),
            device: "desktop-1".into(),
            dropbox: Config { app_key: " key ".into(), root: "/Apps/Mine".into(), enabled: true, test_server: None, moon: false },
            books_folder: Some("D:/Books".into()),
            auto: false,
            exchanged_at: 7,
            font,
            dark: false,
            spread: false,
            turn: legacy::Turn::Off,
            view: catalog::View { group: catalog::Group::Author, sort: catalog::Sort::Added, finished: false, ..catalog::View::default() },
            updates: false,
            skipped_version: "0.5.0".into(),
            update_checked_at: 9,
        };
        let mut prefs = Prefs::default();
        settings(&carried(21.), &mut prefs);
        assert_eq!((prefs.page.size, prefs.page.columns, prefs.page.turn), (19., Columns::One, Turn::Still));
        assert_eq!(
            (prefs.cloud.app_key.as_str(), prefs.cloud.root.as_str(), prefs.cloud.moon, prefs.cloud.auto),
            ("key", "/Apps/Mine", false, true)
        );
        assert_eq!(
            (prefs.books.folder.clone(), prefs.updates.check, prefs.updates.skipped.as_str()),
            (Some("D:/Books".into()), false, "0.5.0")
        );
        for (old, new) in [(24., 21.5), (14., 14.), (60., 34.)] {
            let mut prefs = Prefs::default();
            settings(&carried(old), &mut prefs);
            settings(&carried(old), &mut prefs);
            assert_eq!(prefs.page.size, new, "{old}");
        }
        let changed = view(&carried(21.)).unwrap();
        assert!(changed.group == model::Group::Author && changed.sort == model::Sort::Added && changed.unread && !changed.finished);
        assert!(view(&Carried { view: catalog::View::default(), ..carried(21.) }).is_none());
    }

    #[test]
    fn a_page_is_a_page_and_no_program() {
        assert!(!win32_open("C:/Windows/notepad.exe") && !win32_open("file:///C:/x") && !win32_open("http://example.org"));
    }
}
