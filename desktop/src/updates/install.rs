//! A portable Windows installation. Stage on the same volume, leave the
//! running image available for rollback, and close through the normal UI.
use orbit_core::shelf::Shelf;
use std::{
    env, fs,
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{self, Command},
};

const RESTART: &str = "ORBIT_UPDATE_PARENT";

pub(super) struct Prepared {
    exe: PathBuf,
    folder: PathBuf,
    mark: String,
    guard: Option<fs::File>,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        self.guard.take();
        let _ = fs::remove_file(self.folder.join("next.exe"));
        // Never delete a backup on a failed rollback.
        let _ = fs::remove_dir(&self.folder);
    }
}

fn folder(exe: &Path, mark: &str) -> PathBuf {
    exe.with_file_name(format!(".orbit-update-{mark}"))
}

impl Prepared {
    pub(super) fn stage(bytes: &[u8]) -> io::Result<Self> {
        Self::beside(env::current_exe()?.canonicalize()?, bytes)
    }

    fn beside(exe: PathBuf, bytes: &[u8]) -> io::Result<Self> {
        let mark = Shelf::new_mark();
        let folder = folder(&exe, &mark);
        fs::create_dir(&folder)?;
        let mut prepared = Self { exe, folder, mark, guard: None };
        let next = prepared.folder.join("next.exe");
        let mut file = fs::File::create_new(&next)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        // Deny both modification and replacement while awaiting confirmation.
        let mut guard = fs::OpenOptions::new().read(true).share_mode(1).open(next)?;
        let mut remaining = bytes;
        let mut block = [0; 65536];
        while !remaining.is_empty() {
            let size = block.len().min(remaining.len());
            io::Read::read_exact(&mut guard, &mut block[..size])?;
            if block[..size] != remaining[..size] {
                return Err(io::Error::other("Update file changed"));
            }
            remaining = &remaining[size..];
        }
        if guard.metadata()?.len() != bytes.len() as u64 {
            return Err(io::Error::other("Unexpected update size"));
        }
        prepared.guard = Some(guard);
        Ok(prepared)
    }

    pub(super) fn restart(self) -> io::Result<()> {
        self.replace(|exe, parent| Command::new(exe).env(RESTART, parent).spawn().map(|_| ()))
    }

    fn replace(mut self, launch: impl FnOnce(&Path, &str) -> io::Result<()>) -> io::Result<()> {
        let old = self.folder.join("previous.exe");
        let next = self.folder.join("next.exe");
        let parent = format!("{}:{}", process::id(), self.mark);
        // Allow this rename, but keep the file write-protected through launch.
        let _read = fs::OpenOptions::new().read(true).share_mode(1 | 4).open(&next)?;
        fs::rename(&self.exe, &old)?;
        self.guard.take();
        if let Err(error) = fs::rename(&next, &self.exe) {
            fs::rename(old, &self.exe)?;
            return Err(error);
        }
        if let Err(error) = launch(&self.exe, &parent) {
            fs::rename(&self.exe, next)?;
            fs::rename(old, &self.exe)?;
            return Err(error);
        }
        Ok(())
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn WaitForSingleObject(handle: isize, timeout: u32) -> u32;
    fn CloseHandle(handle: isize) -> i32;
}

fn parent() -> Option<(u32, PathBuf)> {
    let value = env::var(RESTART).ok()?;
    let (pid, mark) = value.split_once(':')?;
    let pid = pid.parse().ok()?;
    if pid == process::id() || mark.len() != 32 || !mark.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some((pid, folder(&env::current_exe().ok()?.canonicalize().ok()?, mark)))
}

/// Wait before loading preferences or claiming the library: the previous
/// window can still be saving the session and completing cloud sync.
pub(crate) fn wait_for_previous() {
    let Some((pid, _)) = parent() else { return };
    // SAFETY: SYNCHRONIZE only, no pointers, and only a valid handle is closed.
    unsafe {
        let handle = OpenProcess(0x00100000, 0, pid);
        if handle != 0 {
            WaitForSingleObject(handle, 60_000);
            CloseHandle(handle);
        }
    }
}

/// Keep the old image until the new window actually exists.
pub(crate) fn started() {
    if let Some((_, folder)) = parent() {
        let _ = fs::remove_file(folder.join("previous.exe"));
        let _ = fs::remove_dir(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_or_failing_to_launch_preserves_the_original() {
        let dir = env::temp_dir().join(Shelf::new_mark());
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("My Reader.exe");
        fs::write(&exe, b"old").unwrap();
        drop(Prepared::beside(exe.clone(), b"discard").unwrap());
        let prepared = Prepared::beside(exe.clone(), b"new").unwrap();
        assert!(fs::write(prepared.folder.join("next.exe"), b"changed").is_err());
        assert!(fs::remove_file(prepared.folder.join("next.exe")).is_err());
        assert!(
            prepared
                .replace(|path, _| {
                    assert_eq!(fs::read(path)?, b"new");
                    Err(io::Error::other("launch refused"))
                })
                .is_err()
        );
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    // Run the real Windows handoff on a disposable copy of the test binary.
    #[test]
    fn running_copy_can_be_replaced_and_restarted() {
        const TEST: &str = "updates::install::tests::running_copy_can_be_replaced_and_restarted";
        const CHILD: &str = "ORBIT_UPDATE_TEST_CHILD";
        let exe = env::current_exe().unwrap();
        if let Some(dir) = env::var_os(CHILD) {
            let dir = PathBuf::from(dir);
            assert_eq!(exe, dir.join("Reader test.exe"));
            if parent().is_some() {
                wait_for_previous();
                started();
                fs::write(dir.join("done"), b"ok").unwrap();
            } else {
                let prepared = Prepared::stage(&fs::read(&exe).unwrap()).unwrap();
                prepared
                    .replace(|path, parent| Command::new(path).env(RESTART, parent).args(["--exact", TEST]).spawn().map(|_| ()))
                    .unwrap();
            }
            return;
        }
        let dir = env::temp_dir().join(Shelf::new_mark());
        fs::create_dir(&dir).unwrap();
        let copy = dir.join("Reader test.exe");
        fs::copy(exe, &copy).unwrap();
        let result = Command::new(&copy).args(["--exact", TEST]).env(CHILD, &dir).env_remove(RESTART).output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
        assert!(dir.join("done").is_file(), "{result:?}");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        // The child's output pipe can close just before Windows releases
        // the mapped executable. Use the same cleanup as the other app tests.
        crate::samples::clear(&dir);
    }
}
