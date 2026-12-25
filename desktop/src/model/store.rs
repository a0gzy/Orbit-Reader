//! Files of one data folder. The books, places and hours of reading belong to `orbit_core::shelf`; beside them lie a few small
//! files of the desktop app:
//!
//! ```text
//! index.json      words of the chapters, first words of the bookmarks
//! cloud.json      books that lie in the clouds or in the books folder, their covers in cloud/
//! left.json       pages this computer was on before a place from another device was taken
//! ends.json       the days on which books were read to their end, see `ends`
//! settings.json   daily goal, kinds of the devices, when the invented reading was made
//! today.json      stretches of today that this program counted itself
//! invented.json   an example: these books are shown as if they had been read
//! measures.json   what was found on the covers, see `look/palette`
//! pages.json      page numbers of the reader
//! pictures/       covers as they were shown last, see `pictures`
//! ```
//!
//! `program.json` lies in the data folder: the settings and what the screens want to find again, the same for all its shelves.
use super::{
    about::Away,
    ends::Ends,
    index::Index,
    ledger::{Device, Live},
    places::Lefts,
};
use crate::{book::letters::fold, disk, start};
use orbit_core::{
    catalog::Edits,
    partner::{Contents, File, Kind},
    shelf::Shelf,
    trouble::Trouble,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// Begins the id of this computer in the exchange with the other devices, as in the present Windows app.
const DEVICE: &str = "desktop";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Minutes of reading a day.
    pub goal: u32,
    /// What a device is, by its id.
    pub devices: BTreeMap<String, Device>,
    /// When the invented reading was made, seconds since 1970: what is newer was really read.
    pub synced_at: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { goal: 60, devices: BTreeMap::new(), synced_at: 0 }
    }
}

/// The file of a book in a cloud: what `partner::File` says about it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct There {
    pub cloud: Kind,
    /// What it is asked for by: its name in Dropbox, its id in Google Drive.
    pub key: String,
    #[serde(default)]
    pub name: String,
    /// Which version of the file lies there, empty when that is not known yet.
    #[serde(default)]
    pub version: String,
    /// What this cloud knows of its contents.
    #[serde(default)]
    pub contents: Contents,
}

impl There {
    pub fn of(file: &File) -> Self {
        let File { cloud, key, name, version, contents, .. } = file.clone();
        Self { cloud, key, name, version, contents }
    }

    /// The file as the core asks for it.
    pub fn file(&self, size: u64) -> File {
        let Self { cloud, key, name, version, contents } = self.clone();
        File { cloud, key, name, size, version, contents, modified: 0 }
    }
}

/// A book that is not on this shelf: it lies in the books folder or in a cloud, or in several of these places.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudBook {
    /// Name of the file: a file added under this name is this book.
    pub file: String,
    pub title: String,
    pub author: String,
    pub series: Option<String>,
    pub number: Option<f32>,
    pub description: String,
    /// Picture in the folder `cloud`.
    pub cover: Option<String>,
    pub favorite: bool,
    pub stars: u8,
    /// The whole path of a file in the books folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    /// The clouds in which it lies, each once and Dropbox first. Up to 0.7.1 there was only Dropbox, and it stood nowhere: see `settled`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clouds: Vec<There>,
    /// The id that the book has on a shelf, as far as the file could be read for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// By this Dropbox knows the contents of a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    pub size: u64,
    /// Which version of the file Dropbox had, in a file up to 0.7.1.
    #[serde(skip_serializing)]
    pub rev: String,
    /// What somebody has written about it before it was here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edits: Option<Edits>,
}

impl CloudBook {
    pub fn lies(&self) -> Away {
        Away { folder: self.path.is_some(), ..Away::of(self.clouds.iter().map(|there| there.cloud)) }
    }

    /// Its file in this cloud.
    pub fn there(&self, cloud: Kind) -> Option<&There> {
        self.clouds.iter().find(|there| there.cloud == cloud)
    }

    /// As it was noted up to 0.7.1, in `cloud.json` or for the invented shelf: what does not lie in the folder lies in Dropbox.
    pub fn settled(mut self) -> Self {
        if self.path.is_none() && self.clouds.is_empty() {
            let (name, version) = (self.file.clone(), std::mem::take(&mut self.rev));
            let contents = Contents { sha256: None, dropbox: self.hash.clone() };
            self.clouds.push(There { cloud: Kind::Dropbox, key: name.clone(), name, version, contents });
        }
        self
    }

    /// Whether these are the same contents. Where nobody can compare them it is the same file by its name and size: a large one that came to
    /// Google Drive in some other way has no hash in common with that in Dropbox.
    pub fn is(&self, other: &Self) -> bool {
        let same = |one: &Option<String>, two: &Option<String>| one.as_ref().zip(two.as_ref()).map(|(one, two)| one == two);
        match (same(&self.hash, &other.hash), same(&self.id, &other.id)) {
            (Some(true), _) | (_, Some(true)) => true,
            (None, None) => self.size > 0 && self.size == other.size && fold(&self.file) == fold(&other.file),
            _ => false,
        }
    }

    /// The first of its places, in the order in which they are asked: it says what the book is called.
    pub fn rank(&self) -> usize {
        match self.path {
            Some(_) => 0,
            None => self.clouds.first().map_or(Kind::ALL.len(), |there| there.cloud as usize) + 1,
        }
    }

    /// The same book in another place. What is known of it already stays, and what nobody knew yet comes from there.
    pub fn join(&mut self, other: Self) {
        let same = |one: &Option<String>, two: &Option<String>| one.is_some() && one == two;
        if same(&self.hash, &other.hash) || same(&self.id, &other.id) {
            self.id = self.id.take().or(other.id);
            self.hash = self.hash.take().or(other.hash);
        }
        if self.cover.is_none() && other.cover.is_some() || self.author.is_empty() && !other.author.is_empty() {
            (self.title, self.author, self.series, self.number, self.cover) =
                (other.title, other.author, other.series, other.number, other.cover);
        }
        self.path = self.path.take().or(other.path);
        for there in other.clouds {
            if self.there(there.cloud).is_none() {
                self.clouds.push(there);
            }
        }
        self.clouds.sort_by_key(|there| there.cloud);
    }

    /// Only the places that are not among these.
    pub fn outside_of(mut self, places: Away) -> Self {
        self.path = self.path.filter(|_| !places.folder);
        self.clouds.retain(|there| !places.is_in(there.cloud));
        self
    }
}

/// A book of an example, in the order of reading.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub words: usize,
    /// Share that is read, as the core counts it.
    pub percent: f32,
}

/// Everything read from the disk, before the window is there. Made on any thread.
pub struct Loaded {
    pub(super) folder: PathBuf,
    pub(super) shelf: Shelf,
    pub(super) index: Index,
    pub(super) cloud: Vec<CloudBook>,
    pub(super) settings: Settings,
    pub(super) live: Live,
    pub(super) invented: Vec<Plan>,
    pub(super) left: Lefts,
    pub(super) ends: Ends,
}

/// The folder of a shelf. The own one is the data folder itself, or `mine` in it where somebody has two for trials; the invented one is
/// `example` in it.
pub fn shelf_folder(data: &Path, example: bool) -> PathBuf {
    let mine = data.join("mine");
    match example {
        true => data.join("example"),
        false if mine.is_dir() => mine,
        false => data.to_owned(),
    }
}

/// Where `Loaded::nothing` lies.
pub(super) fn nowhere() -> PathBuf {
    std::env::temp_dir().join(format!("orbit-reader-{:x}", std::process::id()))
}

impl Loaded {
    /// Reads one shelf; a folder that does not exist becomes an empty one. Takes a few milliseconds, whatever the size of the books.
    ///
    /// A library that was copied from another computer goes on under an id of its own from here on, and what was read there stays with the old
    /// one. So does one that has lost its mark, because Windows was installed anew: the minutes and places are the same.
    pub fn open(folder: &Path) -> Result<Self, Trouble> {
        let mut shelf = Shelf::open(folder, DEVICE)?;
        let (known, today) = (shelf.device().to_owned(), folder.join("today.json"));
        if let Err(error) = shelf.settle(&start::installation(folder), 0) {
            // It holds in the memory, and comes to the disk with the next change: a full disk keeps nobody from his books.
            eprintln!("{}: {error}", folder.display());
        }
        let moved = shelf.device() != known;
        if moved {
            // These stretches were counted by the other one, and are among its hours.
            let _ = std::fs::remove_file(&today);
        }
        Ok(Self {
            live: if moved { Live::default() } else { disk::read(&today).unwrap_or_default() },
            shelf,
            index: disk::read(&folder.join("index.json")).unwrap_or_default(),
            cloud: disk::read(&folder.join("cloud.json")).unwrap_or_default(),
            settings: disk::read(&folder.join("settings.json")).unwrap_or_default(),
            invented: disk::read(&folder.join("invented.json")).unwrap_or_default(),
            left: disk::read(&folder.join("left.json")).unwrap_or_default(),
            ends: disk::read(&folder.join("ends.json")).unwrap_or_default(),
            folder: folder.to_owned(),
        })
    }

    /// An empty shelf that is thrown away, for a folder that cannot be opened: what is in it must not be written over.
    pub fn nothing() -> Self {
        Self::open(&nowhere()).unwrap_or_else(|error| panic!("no place for a shelf: {error}"))
    }

    #[cfg(test)]
    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        cloud::mock,
        model::{clock::Moment, desk::Desk, fresh::Fresh},
    };
    use orbit_core::{
        books::golden,
        cloud::sync,
        dropbox::{Config, Dropbox},
        history::Span,
        progress::read_snapshot,
    };
    use std::fs;

    const EVENING: Moment = Moment { date: 20261222, seconds: 20 * 3600 };

    /// Some computers, each with its library and its mark, and one Dropbox.
    struct Computers {
        root: PathBuf,
        client: Dropbox,
    }

    impl Computers {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("orbit-computers-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("there/Apps/Books")).unwrap();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let server = Some(format!("http://{}", listener.local_addr().unwrap()));
            let config = Config { app_key: "mock".into(), test_server: server, ..Config::default() };
            let there = root.join("there");
            std::thread::spawn(move || mock::serve(there, listener, mock::Shared::default()));
            Self { client: Dropbox::connect(&config, "refresh").unwrap(), root }
        }

        /// The mark that this computer has from now on.
        fn mark(&self, name: &str, mark: &str) {
            fs::write(self.root.join(name).with_extension("installation"), mark).unwrap();
        }

        fn start(&self, name: &str) -> Desk {
            Desk::new(Loaded::open(&self.root.join(name)).unwrap(), EVENING)
        }

        /// The documents are copied from one of them to another.
        fn copy(&self, from: &str, to: &str) {
            fn all(from: &Path, to: &Path) {
                fs::create_dir_all(to).unwrap();
                for file in fs::read_dir(from).unwrap().flatten() {
                    let target = to.join(file.file_name());
                    if file.path().is_dir() { all(&file.path(), &target) } else { _ = fs::copy(file.path(), target).unwrap() }
                }
            }
            all(&self.root.join(from), &self.root.join(to));
        }

        fn round(&self, name: &str, desk: &mut Desk) {
            desk.keeper().flush();
            assert!(sync(&desk.keeper().shelf(), &self.client, None, false).complete);
            let fresh = desk.keeper().flusher().read(|shelf, written| Fresh::of(&self.root.join(name), shelf, written));
            assert!(desk.refresh(fresh).is_some());
        }

        /// Seconds by device in the file that all of them share.
        fn there(&self) -> Vec<f64> {
            let snapshot = read_snapshot(&self.root.join("there/Apps/Books/orbit-progress-v1.json")).unwrap();
            let mut read: Vec<f64> =
                snapshot.statistics.into_values().flat_map(|devices| devices.into_values()).map(|read| read.seconds).collect();
            read.sort_by(f64::total_cmp);
            read
        }
    }

    fn device(desk: &Desk) -> String {
        desk.keeper().flusher().read(|shelf, _| shelf.device().to_owned())
    }

    /// All that was read, by what the statistics say, and how long the stretches of today are together.
    fn read(desk: &Desk) -> (f64, f64) {
        let stretches = desk.today(EVENING).sessions.iter().map(|session| f64::from(session.to - session.from) * 3600.).sum::<f64>();
        ((desk.report(Span::All, 0, None, EVENING).total.seconds * 10.).round() / 10., (stretches / 10.).round() * 10.)
    }

    /// He buys a notebook and copies his documents. Then both are read, the notebook without a network: every minute counts once.
    #[test]
    fn a_library_copied_to_another_computer_counts_its_own_minutes() {
        let all = Computers::new("copied");
        all.mark("pc", "pc");
        all.mark("notebook", "notebook");
        Shelf::open(&all.root.join("pc"), DEVICE).unwrap().add("golden.epub", &golden::epub()).unwrap();
        let mut pc = all.start("pc");
        let old = device(&pc);
        pc.go(0, (1, 5).into());
        pc.count(0, 152.1, 400, EVENING);
        all.round("pc", &mut pc);
        pc.flush();
        drop(pc);
        all.copy("pc", "notebook");

        let mut notebook = all.start("notebook");
        assert_eq!((read(&notebook), device(&notebook) == old), ((152.1, 150.), false));
        notebook.count(0, 33.6, 90, EVENING);
        notebook.flush();
        let mut pc = all.start("pc");
        assert_eq!((read(&pc), device(&pc)), ((152.1, 150.), old.clone()));
        pc.count(0, 23.8, 60, EVENING);
        all.round("pc", &mut pc);
        // The notebook has a network again, at its next start.
        drop(notebook);
        let mut notebook = all.start("notebook");
        let new = device(&notebook);
        for _ in 0..2 {
            all.round("notebook", &mut notebook);
            all.round("pc", &mut pc);
        }
        assert_eq!((read(&notebook).0, read(&pc).0, all.there()), (209.5, 209.5, vec![33.6, 175.9]));
        // From now on each of them is the same one at every start.
        pc.flush();
        assert_eq!((device(&all.start("pc")), device(&all.start("notebook"))), (old, new));
        crate::samples::clear(&all.root);
    }

    /// Windows was installed anew and the documents are those of before; or its folder for marks was cleared up. Nothing happens to the library.
    #[test]
    fn a_library_whose_computer_has_lost_its_mark_is_the_same_one() {
        let all = Computers::new("lost");
        all.mark("pc", "first");
        Shelf::open(&all.root.join("pc"), DEVICE).unwrap().add("golden.epub", &golden::epub()).unwrap();
        let mut pc = all.start("pc");
        pc.others(true);
        pc.go(0, (1, 5).into());
        pc.count(0, 600., 1500, EVENING);
        all.round("pc", &mut pc);
        // A page that nobody was asked about yet.
        pc.go(0, (2, 7).into());
        pc.flush();
        let (known, seen) = (device(&pc), read(&pc));
        drop(pc);
        // Without a mark nobody can tell, and everything stays as it is.
        fs::remove_file(all.root.join("pc.installation")).unwrap();
        assert_eq!((device(&all.start("pc")), read(&all.start("pc"))), (known.clone(), seen));
        all.mark("pc", "second");
        for _ in 0..2 {
            let mut pc = all.start("pc");
            let book = pc.shelf().open_book().unwrap().clone();
            assert_eq!((book.place, read(&pc), device(&pc) != known), ((2, 7).into(), seen, true));
            all.round("pc", &mut pc);
            assert!(pc.elsewhere(0).is_none() && pc.left(0).is_none());
            pc.flush();
        }
        assert_eq!(all.there(), [600.]);
        crate::samples::clear(&all.root);
    }

    #[test]
    fn a_copied_library_that_cannot_be_written_opens_all_the_same() {
        let all = Computers::new("full");
        all.mark("pc", "pc");
        let old = device(&all.start("pc"));
        let file = all.root.join("pc/reading.json");
        let locked = |locked: bool| {
            let mut rights = fs::metadata(&file).unwrap().permissions();
            rights.set_readonly(locked);
            fs::set_permissions(&file, rights).unwrap();
        };
        locked(true);
        all.mark("pc", "notebook");
        let desk = all.start("pc");
        assert_ne!(device(&desk), old);
        locked(false);
        drop(desk);
        crate::samples::clear(&all.root);
    }

    #[test]
    fn a_library_is_a_shelf_and_a_folder_for_trials_has_two() {
        let data = std::env::temp_dir().join(format!("orbit-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        assert_eq!((shelf_folder(&data, false), shelf_folder(&data, true)), (data.clone(), data.join("example")));
        std::fs::create_dir_all(data.join("mine")).unwrap();
        assert_eq!(shelf_folder(&data, false), data.join("mine"));
        std::fs::remove_dir_all(data).unwrap();
    }
}
