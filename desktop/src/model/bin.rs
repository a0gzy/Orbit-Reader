//! Files that somebody deletes go to the recycle bin of Windows, where he finds them again.
use crate::start;
use orbit_core::trouble::{Code, Trouble};
use std::{ffi::c_void, fs, os::windows::ffi::OsStrExt, path::Path, ptr::null};

/// What Windows wants to know about it, `SHFILEOPSTRUCTW`.
#[repr(C)]
struct Operation {
    window: isize,
    what: u32,
    from: *const u16,
    to: *const u16,
    flags: u16,
    aborted: i32,
    names: *mut c_void,
    title: *const u16,
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHFileOperationW(operation: *mut Operation) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *const c_void, how: u32) -> i32;
    fn CoUninitialize();
}

/// Into the recycle bin; Windows itself asks when the disk of the file has none. In a folder for trials the file is simply deleted: the
/// recycle bin belongs to a person. Only off the main thread.
pub fn throw_away(file: &Path) -> Result<(), Trouble> {
    if start::is_trial() {
        return fs::remove_file(file).map_err(|error| Trouble::new(Code::DeleteFile).because(error));
    }
    recycle(file)
}

fn recycle(file: &Path) -> Result<(), Trouble> {
    const DELETE: u32 = 3;
    const SILENT: u16 = 0x4;
    const NOT_ASKED: u16 = 0x10;
    const INTO_THE_BIN: u16 = 0x40;
    const NO_ERRORS_SHOWN: u16 = 0x400;
    const WARN_WITHOUT_BIN: u16 = 0x4000;
    const APARTMENT: u32 = 2;
    // Windows reads a list here: it ends with a second 0.
    let backwards = |letter: u16| if letter == u16::from(b'/') { u16::from(b'\\') } else { letter };
    let from: Vec<u16> = file.as_os_str().encode_wide().map(backwards).chain([0, 0]).collect();
    let mut operation = Operation {
        window: 0,
        what: DELETE,
        from: from.as_ptr(),
        to: null(),
        flags: INTO_THE_BIN | NOT_ASKED | SILENT | NO_ERRORS_SHOWN | WARN_WITHOUT_BIN,
        aborted: 0,
        names: std::ptr::null_mut(),
        title: null(),
    };
    // SAFETY: the structure and the list of names live until the call returns; COM is given back only when it was taken here.
    let answer = unsafe {
        let taken = CoInitializeEx(null(), APARTMENT) >= 0;
        let answer = SHFileOperationW(&mut operation);
        if taken {
            CoUninitialize();
        }
        answer
    };
    if answer == 0 && operation.aborted == 0 && !file.exists() {
        return Ok(());
    }
    // It has numbers of its own, for which there are no words.
    Err(Trouble::new(Code::DeleteFile).because(format!("{answer:#x} (Windows)")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test --release -- --ignored --nocapture a_file_goes_into_the_bin`: leaves one small file in the recycle bin.
    #[test]
    #[ignore = "puts a file into the recycle bin of whoever runs it"]
    fn a_file_goes_into_the_bin() {
        let file = std::env::temp_dir().join(format!("orbit-bin-{}.txt", std::process::id()));
        fs::write(&file, "This file may be deleted.").unwrap();
        recycle(&file).unwrap();
        assert!(!file.exists());
        assert!(recycle(&file).is_err());
        println!("{}", file.display());
    }
}
