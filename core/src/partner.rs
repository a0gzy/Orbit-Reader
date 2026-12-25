//! What a cloud is for the core, whichever it is: a place for books, for what every device knows about the reading, and for a few small files
//! of the apps. Dropbox keeps the places in one file that all devices write, Google Drive in one file for each device (`drive`); whoever asks
//! them does not see the difference. All calls wait for the network, may come from several threads and renew the access by themselves.
use crate::{
    books, dropbox, history,
    trouble::{Code, Trouble},
    Snapshot,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read, time::Duration};

/// A download or an upload that broke off is taken up again so many times in a row without getting further,
pub(crate) const RESUMES: u32 = 6;
/// after this pause, and twice as long each time: a quarter of a minute in all.
pub(crate) const PAUSE: Duration = Duration::from_millis(if cfg!(test) { 2 } else { 250 });

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Dropbox,
    Drive,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Dropbox, Kind::Drive];

    /// The value `cloud` of a trouble, and the name in the files with the words.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Dropbox => "dropbox",
            Kind::Drive => "drive",
        }
    }

    pub fn trouble(self, code: Code) -> Trouble {
        Trouble::new(code).with("cloud", self.key())
    }
}

/// A book that lies in a cloud.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub cloud: Kind,
    /// What it is asked for by: the name in the folder of Dropbox, the id in Drive, where two files may have one name.
    pub key: String,
    /// Only to be shown, and for the ending.
    pub name: String,
    pub size: u64,
    /// Another one when the contents are.
    pub version: String,
    pub contents: Contents,
    /// Seconds since 1970 by the clock of the cloud, 0 when it does not say.
    pub modified: u64,
}

/// By what the same book is known in every cloud and on the shelf, as far as a cloud tells it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contents {
    /// The digest of this edition. The book keeps its original shelf id across editions.
    pub sha256: Option<String>,
    /// `content_hash` of Dropbox.
    pub dropbox: Option<String>,
}

impl Contents {
    pub fn of(bytes: &[u8]) -> Self {
        Self { sha256: Some(books::digest(bytes)), dropbox: Some(dropbox::content_hash(bytes)) }
    }

    /// Whether both are certainly the same.
    pub fn is(&self, other: &Contents) -> bool {
        let same = |one: &Option<String>, two: &Option<String>| one.is_some() && one == two;
        same(&self.sha256, &other.sha256) || same(&self.dropbox, &other.dropbox)
    }

    /// Whether they are certainly not. Neither is known when each has another hash alone.
    pub fn differs(&self, other: &Contents) -> bool {
        let unlike = |one: &Option<String>, two: &Option<String>| one.is_some() && two.is_some() && one != two;
        unlike(&self.sha256, &other.sha256) || unlike(&self.dropbox, &other.dropbox)
    }
}

/// The hash of Dropbox for a file of which only the SHA-256 and the size are known: it hashes the hashes of blocks of 4 MiB, so it follows as
/// long as there is only one of them.
pub(crate) fn dropbox_hash(sha256: &str, size: u64) -> Option<String> {
    if !(1..=4 * 1024 * 1024).contains(&size) || sha256.len() != 64 || !sha256.is_ascii() {
        return None;
    }
    let raw: Option<Vec<u8>> = (0..32).map(|at| u8::from_str_radix(&sha256[2 * at..2 * at + 2], 16).ok()).collect();
    Some(format!("{:x}", Sha256::digest(raw?)))
}

/// Contents of a file as they come.
pub struct Reply {
    /// Where the body really begins: 0 when the other side knows no ranges.
    pub start: u64,
    /// The size of the whole file.
    pub size: u64,
    pub body: Box<dyn Read + Send>,
}

/// What the other devices have left in a cloud.
#[derive(Clone, Default)]
pub struct Heard {
    /// The SHA-256 of a progress file and what it says, only of those that were not known.
    pub files: Vec<(String, Snapshot)>,
    /// The SHA-256 of every progress file there, also of the known and the broken ones.
    pub listed: BTreeSet<String>,
    /// Dropbox: the revision that `tell` replaces.
    pub expected: Option<String>,
    /// Drive: the files of this device, the oldest first; `tell` writes over that one. Several are there only after an answer was lost.
    pub own: Vec<File>,
    /// Drive: files of this device that cannot be read. Nobody writes over them, they go to the bin once there is another one.
    pub own_broken: Vec<File>,
    /// Files that cannot be read: a line for the journal each, they stop nobody.
    pub broken: Vec<Trouble>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// The SHA-256 of what lies there now.
    Saved(String),
    /// Another device was faster: hear it first.
    Rival,
}

pub trait Partner: Send + Sync {
    fn kind(&self) -> Kind;

    /// Every book there, or an error; never half of them.
    fn books(&self) -> Result<Vec<File>, Trouble>;

    /// A known edition of a book on another device.
    fn edition_id(&self, _digest: &str) -> Result<Option<String>, Trouble> {
        Ok(None)
    }

    fn remember_edition(&self, _id: &str, _digest: &str) -> Result<(), Trouble> {
        Ok(())
    }

    /// The contents of a book from `start` on, `len` bytes or all that is left. `Changed` when it is another file by now.
    fn read(&self, file: &File, start: u64, len: Option<u64>) -> Result<Reply, Trouble>;

    /// Sends a book. The same contents are there already: that is as good. Another file under this name is `OtherFile`; nothing is ever
    /// written over, and an answer that was lost makes no second file. `told` hears how many bytes of how many are there, and stops the
    /// upload by answering false; the error is `Stopped` then.
    fn put_book_with(&self, name: &str, bytes: Vec<u8>, told: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), Trouble>;

    fn put_book(&self, name: &str, bytes: Vec<u8>) -> Result<(), Trouble> {
        self.put_book_with(name, bytes, &mut |_, _| true)
    }

    /// A small file of the app itself, such as its settings, and when it was written. Only names that begin with "orbit-".
    fn app_file(&self, name: &str) -> Result<Option<(Vec<u8>, u64)>, Trouble>;

    /// Saves such a file in place of the old one: the last one written holds.
    fn put_app_file(&self, name: &str, bytes: Vec<u8>) -> Result<(), Trouble>;

    /// What the devices know. Files whose SHA-256 is in `known` need not be read once more.
    fn hear(&self, known: &BTreeSet<String>) -> Result<Heard, Trouble>;

    /// Leaves what this device knows, after `Heard` was taken over.
    fn tell(&self, snapshot: &Snapshot, heard: &Heard) -> Result<Told, Trouble>;
}

/// Fetches a whole book. `told` hears how many bytes of how many are here, from 0 to the last one, and stops the download by answering false; the
/// error is `Stopped` then. A connection that breaks off is taken up again where it was.
pub fn download(from: &dyn Partner, file: &File, told: &mut dyn FnMut(u64, u64) -> bool) -> Result<Vec<u8>, Trouble> {
    let trouble = |code| from.kind().trouble(code);
    if file.size > dropbox::BOOK_LIMIT {
        return Err(trouble(Code::CloudTooLarge));
    }
    let mut bytes = Vec::new();
    let mut failures = 0;
    loop {
        let before = bytes.len();
        let Some(broken) = receive(from, file, &mut bytes, told)? else { break };
        // Nothing came at all: that is no broken download, and the reader hears it at once.
        failures = if bytes.len() > before { 0 } else { failures + 1 };
        if bytes.is_empty() || failures == RESUMES {
            return Err(broken);
        }
        for _ in 0..1 << failures {
            std::thread::sleep(PAUSE);
            if !told(bytes.len() as u64, file.size) {
                return Err(trouble(Code::Stopped));
            }
        }
    }
    let whole = match (&file.contents.sha256, &file.contents.dropbox) {
        (Some(sha256), _) => *sha256 == books::digest(&bytes),
        (None, Some(hash)) => *hash == dropbox::content_hash(&bytes),
        (None, None) => true,
    };
    if whole { Ok(bytes) } else { Err(trouble(Code::Changed)) }
}

/// Asks for what is still missing of a book and reads it as far as it comes. None when everything is here, otherwise why it broke off. An
/// error is final.
fn receive(from: &dyn Partner, file: &File, bytes: &mut Vec<u8>, told: &mut dyn FnMut(u64, u64) -> bool) -> Result<Option<Trouble>, Trouble> {
    let trouble = |code| from.kind().trouble(code);
    let here = bytes.len() as u64;
    if !told(here, file.size) {
        return Err(trouble(Code::Stopped));
    }
    let mut reply = match from.read(file, here, None) {
        Ok(reply) => reply,
        Err(passing) if passing.is_passing() => return Ok(Some(passing)),
        Err(last) => return Err(last),
    };
    if reply.size != file.size {
        return Err(trouble(Code::Changed));
    }
    if reply.start > here {
        return Err(trouble(Code::Strange).because("more was left out than asked for"));
    }
    // The beginning, or a server that knows no ranges and begins anew.
    bytes.truncate(reply.start as usize);
    let size = file.size as usize;
    bytes.reserve_exact(size - bytes.len());
    let mut piece = [0; 64 * 1024];
    while bytes.len() < size {
        match reply.body.read(&mut piece) {
            Ok(0) => return Ok(Some(trouble(Code::BrokenOff))),
            Ok(count) => bytes.extend_from_slice(&piece[..count.min(size - bytes.len())]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Ok(Some(trouble(Code::BrokenOff).because(e))),
        }
        if !told(bytes.len() as u64, file.size) {
            return Err(trouble(Code::Stopped));
        }
    }
    Ok(None)
}

/// Seconds since 1970 of a time as both clouds write it: `2026-11-25T12:34:56Z`, `2026-11-25T12:34:56.789Z`.
pub(crate) fn epoch(stamp: &str) -> Option<u64> {
    let number = |range: std::ops::Range<usize>| stamp.get(range)?.parse::<u32>().ok();
    let days = history::day_number(number(0..4)? * 10_000 + number(5..7)? * 100 + number(8..10)?)?;
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    Some(days as u64 * 86_400 + u64::from(hour * 3_600 + minute * 60 + second))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_is_known_by_either_hash_and_the_one_follows_from_the_other_up_to_four_mebibytes() {
        for (size, follows) in [(1, true), (100_000, true), (4 << 20, true), ((4 << 20) + 1, false), (0, false)] {
            let bytes = vec![7; size];
            let both = Contents::of(&bytes);
            let hash = dropbox_hash(both.sha256.as_deref().unwrap(), size as u64);
            assert_eq!(hash.is_some(), follows, "{size}");
            assert!(hash.is_none() || hash == both.dropbox);
        }
        assert_eq!(dropbox_hash(&"\u{436}".repeat(32), 1), None);
        assert_eq!(dropbox_hash(&"x".repeat(64), 1), None);
        let (one, two) = (Contents::of(b"one"), Contents::of(b"two"));
        assert!(!one.is(&two) && one.is(&Contents { sha256: None, ..one.clone() }) && one.is(&Contents { dropbox: None, ..one.clone() }));
        assert!(!Contents::default().is(&Contents::default()), "nothing is known of either");
    }

    #[test]
    fn times_of_both_clouds_are_understood_and_others_are_none() {
        assert_eq!(epoch("2026-11-25T12:34:56Z"), Some(1_795_610_096));
        assert_eq!(epoch("2026-11-25T12:34:56.789Z"), Some(1_795_610_096));
        for odd in ["", "yesterday", "2026-13-25T12:34:56Z", "2026-11-25", "2026-11-25T\u{436}\u{436}\u{436}\u{436}"] {
            assert_eq!(epoch(odd), None, "{odd}");
        }
    }
}
