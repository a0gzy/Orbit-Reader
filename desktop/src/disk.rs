//! Small files: read whole, written so that a crash or a power cut leaves the old one or the new one, and never half of it.
//!
//! What cannot be read is not the same as what is not there. A scanner, a backup or OneDrive may have a file for itself just when the program
//! starts: that is waited for, and if it does not end, nothing is written over that file as long as this program runs (`is_held`).
use crate::model::lock;
use orbit_core::{
    shelf::{read_patiently, write_atomic},
    trouble::{Code, Trouble},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeSet,
    fs,
    hash::{Hash, Hasher},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// Files that are there and could not be read. The program goes on with the usual values, which must not take their place.
static HELD: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

enum Found<T> {
    Good(T),
    Nothing,
    /// It was put aside under another name: it will be written anew, and somebody may still want to look into the old one.
    Broken,
    Held,
}

fn find<T: DeserializeOwned>(file: &Path) -> Found<T> {
    let bytes = match read_patiently(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Found::Nothing,
        Err(error) => {
            eprintln!("{}: {error}", file.display());
            lock(&HELD).insert(file.to_owned());
            return Found::Held;
        }
    };
    lock(&HELD).remove(file);
    match serde_json::from_slice(&bytes) {
        Ok(found) => Found::Good(found),
        Err(error) => {
            eprintln!("{}: {error}", file.display());
            let _ = fs::rename(file, file.with_extension("broken"));
            Found::Broken
        }
    }
}

/// What a JSON file holds. `None` when it is not there or cannot be read.
pub fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    if let Found::Good(found) = find(file) { Some(found) } else { None }
}

/// `read` for a file that nobody could make anew: its state of the last start lies beside it (`copy_of`, written by whoever reads it well). A
/// broken one is replaced from there, for one that is held it stands in.
pub fn read_kept<T: DeserializeOwned + Serialize>(file: &Path) -> Option<T> {
    match find(file) {
        Found::Good(found) => Some(found),
        Found::Nothing => None,
        Found::Held => read(&copy_of(file)),
        Found::Broken => {
            let copy = read(&copy_of(file))?;
            if let Err(error) = write_json(file, &copy) {
                eprintln!("{error}");
            }
            Some(copy)
        }
    }
}

pub fn copy_of(file: &Path) -> PathBuf {
    file.with_extension("bak")
}

/// Somebody else had this file for himself when it was to be read. What it holds is not known, so nothing may be written over it.
pub fn is_held(file: &Path) -> bool {
    lock(&HELD).contains(file)
}

pub fn write(file: &Path, bytes: &[u8]) -> Result<(), Trouble> {
    if is_held(file) {
        return Err(Trouble::new(Code::Save).because(format!("{}: it could not be read, so nothing is written over it", file.display())));
    }
    write_atomic(file, bytes)
}

pub fn write_json(file: &Path, value: &impl Serialize) -> Result<(), Trouble> {
    write(file, &serde_json::to_vec(value).map_err(|error| format!("{}: {error}", file.display()))?)
}

/// FNV-1a: names of files must be the same in the next version of the program, the hasher of Rust does not promise that.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// A number that stands for something for ever, for names of files.
pub fn name(what: &impl Hash) -> u64 {
    let mut hasher = Fnv(0xcbf2_9ce4_8422_2325);
    what.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_back_and_a_broken_one_is_none() {
        let file = std::env::temp_dir().join(format!("orbit-disk-{}.json", std::process::id()));
        assert_eq!(read::<Vec<u32>>(&file), None);
        write_json(&file, &[1, 2, 3]).unwrap();
        assert_eq!(read::<Vec<u32>>(&file), Some(vec![1, 2, 3]));
        write(&file, b"[1, 2").unwrap();
        assert_eq!(read::<Vec<u32>>(&file), None);
        // Nothing is written over it.
        write_json(&file, &[4]).unwrap();
        let aside = file.with_extension("broken");
        assert_eq!((fs::read(&aside).unwrap(), read::<Vec<u32>>(&file)), (b"[1, 2".to_vec(), Some(vec![4])));
        fs::remove_file(aside).and_then(|()| fs::remove_file(file)).unwrap();
    }

    /// A folder that is gone when the test is over.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("orbit-disk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_broken_file_comes_back_from_its_copy() {
        let folder = folder("copy");
        let file = folder.join("program.json");
        assert_eq!(read_kept::<Vec<u32>>(&file), None);
        write_json(&file, &[1, 2]).unwrap();
        write_json(&copy_of(&file), &[1]).unwrap();
        assert_eq!(read_kept::<Vec<u32>>(&file), Some(vec![1, 2]));
        // As Windows likes to leave it after a power cut.
        fs::write(&file, [0; 6]).unwrap();
        assert_eq!((read_kept::<Vec<u32>>(&file), read::<Vec<u32>>(&file)), (Some(vec![1]), Some(vec![1])));
        // Whoever deletes it wants the usual settings: that is no damage.
        fs::remove_file(&file).unwrap();
        assert_eq!(read_kept::<Vec<u32>>(&file), None);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn nothing_is_written_over_a_file_that_somebody_held() {
        use std::os::windows::fs::OpenOptionsExt;
        let folder = folder("held");
        let file = folder.join("a.json");
        write_json(&file, &[1, 2]).unwrap();
        write_json(&copy_of(&file), &[1]).unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
        assert_eq!((read::<Vec<u32>>(&file), read_kept::<Vec<u32>>(&file)), (None, Some(vec![1])));
        drop(held);
        assert!(is_held(&file) && write_json(&file, &[7]).is_err());
        // The next start reads it, and then it is a file like every other one.
        assert_eq!(read::<Vec<u32>>(&file), Some(vec![1, 2]));
        assert!(!is_held(&file) && write_json(&file, &[7]).is_ok());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn names_stay_the_same() {
        // They are names of files: a change here makes the program forget the covers and page numbers of its last start.
        assert_eq!(name(&"cover"), name(&"cover".to_owned()));
        assert_eq!(name(&("a", 1_u32)), 12_757_646_570_001_617_384);
        assert_ne!(name(&(1_u64, 2_u32)), name(&(1_u64, 3_u32)));
    }
}
