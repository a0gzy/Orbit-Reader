//! Pictures of the covers, cut and scaled off the main thread to exactly the pixels they are shown on.
//!
//! A screen asks for a picture in every frame it is seen in; what nobody asked for lately makes room for others. The pictures of
//! the last time lie ready on the disk (`pictures/` of the data folder): reading one takes a fraction of a millisecond, so the
//! first frame of the program already has its covers.
use super::{Event, Model};
use crate::{
    disk::name,
    ui::{filled, open_picture, picture_scale, to_render},
};
use gpui::{App, AppContext as _, Context, Entity, RenderImage, Subscription, Window};
use image::{Frame, RgbaImage};
use std::{
    collections::{HashMap, HashSet},
    fs,
    hash::Hash,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

/// Pixels kept in the memory. A screen shows a few megabytes of them; one that shows more than this keeps all it shows.
const MEMORY: usize = 64 << 20;
/// Pixels kept on the disk.
const DISK: u64 = 96 << 20;
/// Time a frame may spend on pictures that lie ready on the disk, and the first frame of a shelf.
const FRAME: Duration = Duration::from_millis(2);
const FIRST_FRAME: Duration = Duration::from_millis(100);
/// A picture nobody has asked for again in this time is not begun any more: it was scrolled past.
const FORGOTTEN: Duration = Duration::from_secs(1);
/// Pictures made at the same time. Every one needs the whole cover in the memory for a moment.
const HANDS: usize = 6;

/// What a picture is drawn on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    /// Size in pixels of the screen.
    pub w: u32,
    pub h: u32,
    /// Pixels of the screen for one unit of the design.
    pub scale: f32,
}

type Work = Box<dyn FnOnce(Paper) -> Result<RgbaImage, String> + Send>;

#[derive(PartialEq, Clone, Copy)]
enum Making {
    No,
    /// Waits or is being made for this scale.
    For(f32),
    /// Could not be made; it is not tried again at this scale.
    Failed(f32),
}

struct Kept {
    picture: Option<Arc<RenderImage>>,
    /// The scale of the picture that is there.
    scale: f32,
    making: Making,
    /// The same cover in other sizes has the same family.
    family: u64,
    w: f32,
    h: f32,
    asked: Instant,
}

pub struct Pictures {
    model: Entity<Model>,
    data: PathBuf,
    kept: HashMap<u64, Kept>,
    /// The family that a book was seen with last: when its cover becomes another file, the old picture stays until the new one is made.
    shown: HashMap<usize, u64>,
    /// Families of covers that could not be opened: asked for every cover in every frame.
    broken: HashSet<u64>,
    waiting: Vec<(u64, Work)>,
    busy: usize,
    bytes: usize,
    /// The scale of the last frame.
    scale: f32,
    /// None: the next one that is asked for belongs to the first frame of a shelf.
    time: Option<Time>,
    /// Another build of the program may draw its own pictures differently: they are not taken from the disk then.
    build: u64,
    _swapped: Subscription,
}

/// What a frame has left for pictures from the disk.
struct Time {
    since: Instant,
    lasts: Duration,
    left: Duration,
}

fn paper(w: f32, h: f32, scale: f32) -> Paper {
    let pixels = |units: f32| ((units * scale).round() as u32).clamp(1, 8192);
    Paper { w: pixels(w), h: pixels(h), scale }
}

fn file_name(key: u64, paper: Paper) -> String {
    format!("{key:016x}-{}x{}", paper.w, paper.h)
}

/// A picture as it was shown the last time: nothing but its pixels, blue first.
fn from_disk(folder: &Path, key: u64, paper: Paper) -> Option<Arc<RenderImage>> {
    let bytes = fs::read(folder.join(file_name(key, paper))).ok()?;
    let picture = RgbaImage::from_raw(paper.w, paper.h, bytes)?;
    // `from_raw` takes a longer buffer too.
    (picture.as_raw().len() == paper.w as usize * paper.h as usize * 4).then(|| Arc::new(RenderImage::new(vec![Frame::new(picture)])))
}

fn to_disk(folder: &Path, key: u64, paper: Paper, picture: &RenderImage) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let file = folder.join(file_name(key, paper));
    let Some(bytes) = picture.as_bytes(0).filter(|_| !file.exists()) else { return };
    let new = folder.join(format!("{}-{}.new", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let written = fs::create_dir_all(folder).and_then(|()| fs::write(&new, bytes)).and_then(|()| fs::rename(&new, &file));
    if let Err(error) = written {
        let _ = fs::remove_file(&new);
        eprintln!("{}: {error}", file.display());
    }
}

/// When this program was built, as its file says.
fn built() -> Option<Duration> {
    let written = fs::metadata(std::env::current_exe().ok()?).ok()?.modified().ok()?;
    written.duration_since(std::time::UNIX_EPOCH).ok()
}

/// Throws away the oldest pictures of the disk when there are too many.
fn sweep(folder: &Path) {
    let Ok(files) = fs::read_dir(folder) else { return };
    let mut files: Vec<_> = files
        .flatten()
        .filter_map(|file| {
            let about = file.metadata().ok()?;
            Some((about.modified().ok()?, about.len(), file.path()))
        })
        .collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    let mut sum = 0;
    for (_, size, path) in files {
        sum += size;
        if sum > DISK {
            let _ = fs::remove_file(path);
        }
    }
}

impl Pictures {
    pub fn new(model: &Entity<Model>, cx: &mut Context<Self>) -> Self {
        let swapped = cx.subscribe(model, |this: &mut Self, _, event: &Event, cx| {
            if *event == Event::Swapped {
                this.forget(cx);
            }
        });
        let data = model.read(cx).desk.folder().to_owned();
        let folder = data.join("pictures");
        cx.background_spawn(async move { sweep(&folder) }).detach();
        Self {
            model: model.clone(),
            data,
            kept: HashMap::new(),
            shown: HashMap::new(),
            broken: HashSet::new(),
            waiting: Vec::new(),
            busy: 0,
            bytes: 0,
            scale: 1.,
            time: None,
            build: name(&built()),
            _swapped: swapped,
        }
    }

    /// Another shelf: other covers.
    fn forget(&mut self, cx: &mut Context<Self>) {
        self.waiting.clear();
        self.shown.clear();
        self.broken.clear();
        for kept in std::mem::take(&mut self.kept).into_values() {
            if let Some(picture) = kept.picture {
                cx.drop_image(picture, None);
            }
        }
        self.bytes = 0;
        self.data = self.model.read(cx).desk.folder().to_owned();
        self.time = None;
        cx.notify();
    }

    /// The file a cover comes from: for those who want to know its colours.
    pub fn file(&self, book: usize, cx: &App) -> Option<PathBuf> {
        self.model.read(cx).shelf().books.get(book)?.cover.clone()
    }

    /// The cover of a book, `w` x `h` units of the design, filled from its middle. None while it is made and for a book without
    /// one (`exists` tells the two apart). Meanwhile the same cover in another size comes back, to be stretched. Something that
    /// grows asks for its last size all the way. While the window is resized the pictures of the old size are stretched too
    /// (`ui::picture_scale`).
    pub fn get(&mut self, book: usize, w: f32, h: f32, window: &Window, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let file = self.file(book, cx)?;
        let family = self.family(&file);
        let work = move |paper: Paper| open_picture(&file).map(|picture| filled(&picture, paper.w, paper.h));
        let picture = self.ask(name(&(family, w.to_bits(), h.to_bits())), family, (w, h), Box::new(work), window, cx);
        if picture.is_some() {
            self.shown.insert(book, family);
            return picture;
        }
        self.shown.get(&book).and_then(|&before| self.alike(before, w, h))
    }

    /// Copies of a data folder share the names of its pictures.
    fn family(&self, file: &Path) -> u64 {
        name(&file.strip_prefix(&self.data).unwrap_or(file).to_string_lossy().replace('\\', "/"))
    }

    /// Whether there is or will be a cover. False for a book without one, or with one that cannot be read.
    pub fn exists(&self, book: usize, cx: &App) -> bool {
        self.file(book, cx).is_some_and(|file| !self.broken.contains(&self.family(&file)))
    }

    /// A picture that the program draws itself: a spine, a turned title. `what` names it and everything it depends on (book id, words,
    /// colours, sizes): another name is another picture. `make` runs in the background and only when the picture is not there.
    pub fn made(
        &mut self,
        what: &impl Hash,
        w: f32,
        h: f32,
        make: impl FnOnce(Paper) -> Result<RgbaImage, String> + Send + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let key = name(&("made", self.build, name(what), w.to_bits(), h.to_bits()));
        self.ask(key, key, (w, h), Box::new(make), window, cx)
    }

    /// Nothing that was asked for is missing.
    pub fn ready(&self) -> bool {
        self.waiting.is_empty() && self.busy == 0
    }

    /// Bytes of all pictures that are kept.
    pub fn memory(&self) -> usize {
        self.bytes
    }

    fn ask(
        &mut self,
        key: u64,
        family: u64,
        (w, h): (f32, f32),
        work: Work,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let (now, scale) = (Instant::now(), picture_scale() * window.scale_factor());
        self.scale = scale;
        let kept = self.kept.entry(key).or_insert(Kept { picture: None, scale: 0., making: Making::No, family, w, h, asked: now });
        kept.asked = now;
        if kept.picture.is_some() && kept.scale == scale {
            return kept.picture.clone();
        }
        if kept.making != Making::For(scale) && kept.making != Making::Failed(scale) {
            if let Some(picture) = self.kept_on_disk(key, paper(w, h, scale), now) {
                self.keep(key, scale, picture.clone(), cx);
                return Some(picture);
            }
            if let Some(kept) = self.kept.get_mut(&key) {
                kept.making = Making::For(scale);
            }
            self.waiting.retain(|waiting| waiting.0 != key);
            self.waiting.push((key, work));
            self.begin(cx);
        }
        self.kept.get(&key).and_then(|kept| kept.picture.clone()).or_else(|| self.alike(family, w, h))
    }

    /// The picture from the disk, as long as the frame has time for it.
    fn kept_on_disk(&mut self, key: u64, paper: Paper, now: Instant) -> Option<Arc<RenderImage>> {
        let first = Time { since: now, lasts: FIRST_FRAME * 4, left: FIRST_FRAME };
        let mut time = self.time.take().unwrap_or(first);
        if now.duration_since(time.since) > time.lasts {
            time = Time { since: now, lasts: Duration::from_millis(12), left: FRAME };
        }
        let found = if time.left.is_zero() { None } else { from_disk(&self.data.join("pictures"), key, paper) };
        time.left = time.left.saturating_sub(now.elapsed());
        self.time = Some(time);
        found
    }

    /// The same cover in another size of the same shape: the next larger one, or the largest there is.
    fn alike(&self, family: u64, w: f32, h: f32) -> Option<Arc<RenderImage>> {
        let shape = |w: f32, h: f32| w / h.max(1.);
        let same =
            |kept: &&Kept| kept.family == family && kept.picture.is_some() && (shape(kept.w, kept.h) / shape(w, h) - 1.).abs() < 0.03;
        let found = self.kept.values().filter(same).min_by(|a, b| {
            let distance = |kept: &Kept| if kept.w >= w { kept.w - w } else { 1e6 - kept.w };
            distance(a).total_cmp(&distance(b))
        });
        found.and_then(|kept| kept.picture.clone())
    }

    /// Gives work to free hands, the last wish first: it is what the reader looks at now.
    fn begin(&mut self, cx: &mut Context<Self>) {
        while self.busy < HANDS {
            let Some((key, work)) = self.waiting.pop() else { break };
            let Some(kept) = self.kept.get_mut(&key) else { continue };
            let Making::For(scale) = kept.making else { continue };
            if kept.asked.elapsed() > FORGOTTEN {
                kept.making = Making::No;
                if kept.picture.is_none() {
                    self.kept.remove(&key);
                }
                continue;
            }
            let paper = paper(kept.w, kept.h, scale);
            let folder = self.data.join("pictures");
            self.busy += 1;
            cx.spawn(async move |this, cx| {
                let place = folder.clone();
                let made = cx.background_spawn(async move {
                    match from_disk(&place, key, paper) {
                        Some(picture) => Ok((picture, false)),
                        // A drawing that goes wrong is a picture that is missing, not the end of the program.
                        None => catch_unwind(AssertUnwindSafe(|| work(paper)))
                            .unwrap_or_else(|_| Err("it could not be drawn".to_owned()))
                            .map(|picture| (to_render(picture), true)),
                    }
                });
                let made = made.await;
                this.update(cx, |this, cx| {
                    this.busy -= 1;
                    // The shelf may be another one by now.
                    let ours = this.data.join("pictures") == folder;
                    match made {
                        Ok((picture, new)) if ours => {
                            this.keep(key, scale, picture.clone(), cx);
                            if new {
                                cx.background_spawn(async move { to_disk(&folder, key, paper, &picture) }).detach();
                            }
                        }
                        Ok(_) => {}
                        Err(error) => {
                            eprintln!("picture: {error}");
                            if let Some(kept) = this.kept.get_mut(&key) {
                                kept.making = Making::Failed(scale);
                                this.broken.insert(kept.family);
                            }
                        }
                    }
                    this.begin(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    fn keep(&mut self, key: u64, scale: f32, picture: Arc<RenderImage>, cx: &mut Context<Self>) {
        let size = |picture: &Arc<RenderImage>| picture.as_bytes(0).map_or(0, <[u8]>::len);
        let Some(kept) = self.kept.get_mut(&key) else { return };
        self.broken.remove(&kept.family);
        if kept.making == Making::For(scale) {
            kept.making = Making::No;
        }
        if kept.scale == self.scale && scale != self.scale && kept.picture.is_some() {
            // Late: the window has another size, and its picture was quicker.
            return;
        }
        self.bytes += size(&picture);
        kept.scale = scale;
        if let Some(old) = kept.picture.replace(picture) {
            self.bytes -= size(&old);
            cx.drop_image(old, None);
        }
        while self.bytes > MEMORY {
            let old = self
                .kept
                .iter()
                .filter(|(_, kept)| kept.picture.is_some() && kept.asked.elapsed() > FORGOTTEN)
                .min_by_key(|(_, kept)| kept.asked);
            let Some(old) = old.map(|(key, _)| *key) else { break };
            if let Some(picture) = self.kept.remove(&old).and_then(|kept| kept.picture) {
                self.bytes -= size(&picture);
                cx.drop_image(picture, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn a_picture_comes_back_from_the_disk() {
        let folder = std::env::temp_dir().join(format!("orbit-pictures-{}", std::process::id()));
        let paper = Paper { w: 3, h: 2, scale: 1. };
        let picture = to_render(RgbaImage::from_fn(3, 2, |x, y| Rgba([x as u8, y as u8, 9, 255])));
        assert!(from_disk(&folder, 7, paper).is_none());
        assert_eq!(file_name(0xab, paper), "00000000000000ab-3x2");
        to_disk(&folder, 7, paper, &picture);
        assert_eq!(from_disk(&folder, 7, paper).unwrap().as_bytes(0), picture.as_bytes(0));
        // Half of a file, or one of another size, is no picture.
        fs::write(folder.join(file_name(8, paper)), [0; 5]).unwrap();
        fs::write(folder.join(file_name(9, paper)), [0; 50]).unwrap();
        assert!(from_disk(&folder, 8, paper).is_none() && from_disk(&folder, 9, paper).is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
