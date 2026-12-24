//! Large pictures. A cover of fifty megapixels takes 160 MB while it is opened, a shelf asks for it in four sizes, and a program that finds no
//! memory ends without a word: at every start again, for the cover is still there. So large pictures are opened one after the other and only when
//! there is room for them, and a cover only once: a smaller copy beside its file stands for it from then on.
use super::pixels::{open_picture, scaled};
use image::{DynamicImage, ImageFormat, codecs::jpeg::JpegEncoder};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

/// Pictures with more pixels are large. The covers of the shops are smaller, those of scanners are not.
const USUAL: u64 = 6_000_000;
/// The longest side of the copy. On no screen a cover is shown larger.
const COPY: u32 = 1600;
/// So often a program may have ended while it opened a cover, before nobody tries that one any more.
const TRIES: usize = 2;

static ONE: Mutex<()> = Mutex::new(());
/// The cover that is being opened now.
static OPENING: Mutex<Option<Note>> = Mutex::new(None);
static ENDS: AtomicBool = AtomicBool::new(false);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn is_large((w, h): (u32, u32)) -> bool {
    u64::from(w) * u64::from(h) > USUAL
}

/// Whoever opens a large picture holds this as long as its pixels are in the memory.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    lock(&ONE)
}

fn beside(file: &Path, what: &str) -> PathBuf {
    let mut name = file.file_name().unwrap_or_default().to_owned();
    name.push(what);
    file.with_file_name(name)
}

/// Lies beside a cover as long as it is being opened, and counts how often that was begun and came to no end: then the program has ended over it.
struct Note(PathBuf);

impl Note {
    fn lay(file: &Path) -> Result<Self, String> {
        let note = beside(file, ".tries");
        let before = fs::read(&note).map_or(0, |tries| tries.len());
        if before >= TRIES {
            return Err(format!("the program has ended {before} times while it was opened"));
        }
        // On a full disk it is opened without a note.
        let _ = fs::write(&note, ".".repeat(before + 1));
        Ok(Self(note))
    }
}

impl Drop for Note {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// The program ends as somebody wanted it: the cover that is just being opened is not to blame, and no other one is begun.
pub fn forgive() {
    // The tests end many programs in one process.
    ENDS.store(!cfg!(test), Ordering::Relaxed);
    drop(lock(&OPENING).take());
}

/// A large cover as its smaller copy, which is made when it is not there yet.
pub fn copy_of(file: &Path, open: impl FnOnce() -> Result<DynamicImage, String>) -> Result<DynamicImage, String> {
    let copy = beside(file, ".small");
    if let Ok(picture) = open_picture(&copy) {
        return Ok(picture);
    }
    let _one = one_at_a_time();
    // Somebody else may have made it while this one waited.
    if let Ok(picture) = open_picture(&copy) {
        return Ok(picture);
    }
    let note = Note::lay(file)?;
    let mut opening = lock(&OPENING);
    if ENDS.load(Ordering::Relaxed) {
        return Err("the program ends".to_owned());
    }
    *opening = Some(note);
    drop(opening);
    let made = open().map(|whole| {
        let (w, h) = (whole.width(), whole.height());
        let share = (COPY as f32 / w.max(h) as f32).min(1.);
        let size = |side: u32| ((side as f32 * share).round() as u32).max(1);
        DynamicImage::ImageRgba8(scaled(&whole, size(w), size(h)))
    });
    drop(lock(&OPENING).take());
    let made = made?;
    if let Err(error) = keep(&copy, &made) {
        eprintln!("{}: {error}", copy.display());
    }
    Ok(made)
}

fn keep(copy: &Path, picture: &DynamicImage) -> Result<(), String> {
    let mut bytes = Vec::new();
    // Only a picture that is clear somewhere needs the larger kind of file.
    let clear = picture.as_rgba8().is_some_and(|picture| picture.pixels().any(|pixel| pixel.0[3] < 255));
    let written = if clear {
        picture.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
    } else {
        JpegEncoder::new_with_quality(&mut bytes, 92).encode_image(&picture.to_rgb8())
    };
    written.map_err(|error| error.to_string())?;
    let new = beside(copy, ".new");
    fs::write(&new, bytes).and_then(|()| fs::rename(&new, copy)).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};
    use std::sync::atomic::AtomicUsize;

    /// A folder with one cover of 9 megapixels, blue above and red below.
    fn cover(name: &str) -> (PathBuf, PathBuf) {
        let folder = std::env::temp_dir().join(format!("orbit-large-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let picture = RgbImage::from_fn(2500, 3600, |_, y| Rgb(if y < 1800 { [20, 40, 200] } else { [200, 30, 20] }));
        let file = folder.join("cover");
        picture.save_with_format(&file, ImageFormat::Jpeg).unwrap();
        (folder, file)
    }

    #[test]
    fn a_large_cover_is_opened_once_and_its_copy_stands_for_it() {
        let (folder, file) = cover("copy");
        let first = open_picture(&file).unwrap();
        assert_eq!((first.width(), first.height()), (1111, 1600));
        assert!(folder.join("cover.small").is_file() && !folder.join("cover.tries").exists(), "a copy, and no note any more");
        // Many ask at the same time, and nobody opens the large one again.
        let opened = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    let again = copy_of(&file, || Err(opened.fetch_add(1, Ordering::Relaxed).to_string())).unwrap().to_rgb8();
                    let (above, below) = (again.get_pixel(500, 300).0, again.get_pixel(500, 1300).0);
                    assert!(above[2] > 180 && above[0] < 50 && below[0] > 180 && below[2] < 50, "{above:?} {below:?}");
                });
            }
        });
        assert_eq!(opened.load(Ordering::Relaxed), 0);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_cover_that_ended_the_program_twice_is_left_alone() {
        let (folder, file) = cover("tries");
        let note = folder.join("cover.tries");
        // The program was killed in the middle, once, and then a second time.
        fs::write(&note, ".").unwrap();
        assert!(Note::lay(&file).is_ok() && !note.exists());
        fs::write(&note, "..").unwrap();
        assert!(open_picture(&file).unwrap_err().contains("ended 2 times") && note.exists());
        // One that was closed by somebody leaves no note, and one that cannot be opened neither.
        fs::remove_file(&note).unwrap();
        {
            let _one = one_at_a_time();
            *lock(&OPENING) = Some(Note::lay(&file).unwrap());
            assert!(note.exists());
            forgive();
            assert!(!note.exists());
        }
        assert!(copy_of(&file, || Err("broken".to_owned())).is_err() && !note.exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
