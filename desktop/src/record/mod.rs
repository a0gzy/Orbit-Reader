//! A film of the window, as smooth as it can be: it is not taken from the screen. The clock of the program is held (`ui::clock`), every
//! picture is drawn for its own sixtieth of a second, taken from the graphics card (`tap`), laid on its ground by the crate `orbit_film`
//! and given to `ffmpeg`. How long that takes does not matter. `play` holds the hand and says when; its steps stand there.
pub mod stage;
mod tap;
mod words;

use crate::ui::{self, clock, win32};
use gpui::App;
use orbit_film::{Ground, Picture, Shadow, Shape, lay, melt, ring, shade};
use stage::{Shot, Stage, Words, soft};
use std::{
    fs::File,
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// What one picture is made of, on its way to another thread.
struct Work {
    window: Picture,
    shot: Shot,
    /// How much of it is seen already over the last picture before a cut.
    share: f32,
}

/// Lays the pictures together. Each worker takes every n-th picture, so their order is known without a word.
fn worker(
    work: Receiver<Work>,
    done: SyncSender<(Vec<u8>, f32)>,
    used: SyncSender<Vec<u8>>,
    back: Receiver<Vec<u8>>,
    ground: Arc<Ground>,
    size: (usize, usize),
    colour: u32,
) {
    let mut room = Vec::new();
    for Work { window, shot, share } in work {
        let mut film = Picture { w: size.0, h: size.1, bytes: back.try_recv().unwrap_or_else(|_| vec![0; size.0 * size.1 * 4]) };
        let (soft, down, dark) = shot.shadow;
        ground.paint(&mut film, shot.place.map(|(_, edges, seen)| (edges, seen)), Shadow { soft, down, dark });
        if let Some((place, _, seen)) = shot.place {
            lay(&mut film, &window, place, seen, Shape::Round(shot.corner), &mut room);
        }
        let _ = used.try_send(window.bytes);
        for (from, to, dark) in &shot.shades {
            shade(&mut film, *from, *to, *dark);
        }
        for (middle, radius, wide, seen) in &shot.rings {
            ring(&mut film, *middle, *radius, *wide, colour, *seen);
        }
        for (picture, place, seen) in &shot.sprites {
            lay(&mut film, picture, *place, *seen, Shape::Own, &mut room);
        }
        if done.send((film.bytes, share)).is_err() {
            return;
        }
    }
}

const WORKERS: usize = 3;

/// Where the time of a recording goes, in seconds.
#[derive(Default)]
struct Spent {
    draw: f32,
    take: f32,
    hand: f32,
    /// Pictures that waited for something to load, and for how long.
    loads: u32,
    loading: f32,
}

/// What the film shall be: its file, its size, pictures a second, and the quality that `x264` calls crf.
pub struct Wish {
    pub file: PathBuf,
    pub size: (usize, usize),
    pub fps: u32,
    pub quality: f32,
}

pub struct Film {
    file: PathBuf,
    size: (usize, usize),
    fps: u32,
    pub stage: Stage,
    arrow: Arc<Picture>,
    window: win32::Hwnd,
    /// Pictures that came from the window when the last one was drawn.
    came: u64,
    /// Pictures of the clock, and those that went into the film.
    ticks: u64,
    pictures: u64,
    paused: bool,
    /// The first picture after a cut, and in how many the one before melts away.
    cut: (u64, u64),
    works: Vec<SyncSender<Work>>,
    /// Buffers that were used and may be filled again.
    empty: Vec<Receiver<Vec<u8>>>,
    writer: Option<JoinHandle<Result<(), String>>>,
    began: Instant,
    spent: Spent,
}

/// `ffmpeg` quietly behind everything else, reading pictures from us.
fn encoder(file: &Path, (w, h): (usize, usize), fps: u32, quality: f32) -> Result<Child, String> {
    const NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL: u32 = 0x4000;
    let log = File::create(file.with_extension("log")).map_err(|error| format!("{}: {error}", file.display()))?;
    let mut ffmpeg = Command::new(std::env::var_os("FFMPEG").unwrap_or_else(|| "ffmpeg".into()));
    ffmpeg.args(["-hide_banner", "-loglevel", "warning", "-y", "-f", "rawvideo", "-pix_fmt", "bgra"]);
    ffmpeg.args(["-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-", "-an"]);
    // The colours of television, and said so in the file: otherwise every player guesses.
    ffmpeg.args(["-vf", "scale=in_range=pc:out_range=tv:out_color_matrix=bt709:flags=accurate_rnd+full_chroma_int+bicubic,format=yuv420p"]);
    ffmpeg.args(["-c:v", "libx264", "-preset", "slow", "-crf", &quality.to_string(), "-profile:v", "high", "-level", "4.2"]);
    // Dark, slow gradients get more of the bits, or they fall into steps.
    ffmpeg.args([
        "-x264-params",
        "aq-mode=3:aq-strength=0.9:deblock=-1,-1:keyint=900:bframes=5:colorprim=bt709:transfer=bt709:colormatrix=bt709",
    ]);
    ffmpeg.args(["-colorspace", "bt709", "-color_range", "tv"]);
    ffmpeg.args(["-threads", "5", "-movflags", "+faststart"]).arg(file);
    ffmpeg.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(log).creation_flags(NO_WINDOW | BELOW_NORMAL);
    ffmpeg.spawn().map_err(|error| format!("ffmpeg: {error}"))
}

/// Takes the pictures in their order and writes them into the pipe.
fn write(mut ffmpeg: Child, done: Vec<Receiver<(Vec<u8>, f32)>>, back: Vec<SyncSender<Vec<u8>>>) -> Result<(), String> {
    let mut pipe = ffmpeg.stdin.take().ok_or("ffmpeg: no pipe")?;
    let mut written = Ok(());
    // The picture before this one, and the one before a cut as long as it is still seen.
    let (mut last, mut cut): (Vec<u8>, Option<Vec<u8>>) = (Vec::new(), None);
    'all: loop {
        for (done, back) in done.iter().zip(&back) {
            let Ok((mut picture, share)) = done.recv() else { break 'all };
            if share < 1. {
                melt(&mut picture, cut.get_or_insert_with(|| last.clone()), share);
            } else {
                cut = None;
            }
            if let Err(error) = pipe.write_all(&picture) {
                written = Err(format!("ffmpeg takes no more: {error}"));
                break 'all;
            }
            let used = std::mem::replace(&mut last, picture);
            if !used.is_empty() {
                let _ = back.try_send(used);
            }
        }
    }
    drop(pipe);
    let status = ffmpeg.wait().map_err(|error| error.to_string())?;
    written.and(if status.success() { Ok(()) } else { Err(format!("ffmpeg: {status}")) })
}

impl Film {
    /// Begins a film; from now on the clock goes only with `next`. `unit`: pixels of the window for one design unit.
    pub fn begin(wish: Wish, window: win32::Hwnd, unit: f32, cx: &mut App) -> Result<Self, String> {
        let Wish { file, size, fps, quality } = wish;
        // Whatever may fail comes first: then nothing has to be undone.
        let (arrow, ffmpeg) = (words::arrow()?, encoder(&file, size, fps, quality)?);
        tap::open(true)?;
        win32::filmed(window, true);
        let (w, h) = win32::client(window);
        let ground = Arc::new(Ground::new(size.0, size.1, words::EDGE, words::LIGHT, (0.5, 0.36), 0.95));
        let (mut works, mut empty, mut dones, mut backs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for _ in 0..WORKERS {
            let (work, works_on) = sync_channel(1);
            let (done, finished) = sync_channel(1);
            let (used, unused) = sync_channel(3);
            let (back, backed) = sync_channel(3);
            let ground = ground.clone();
            std::thread::spawn(move || worker(works_on, done, used, backed, ground, size, words::RING));
            works.push(work);
            empty.push(unused);
            dones.push(finished);
            backs.push(back);
        }
        let writer = std::thread::spawn(move || write(ffmpeg, dones, backs));
        ui::fonts::set_grey(true, cx);
        clock::hold();
        let film = Self {
            size,
            fps,
            stage: Stage::new((size.0 as f32, size.1 as f32), (w as f32, h as f32), unit),
            arrow,
            window,
            came: 0,
            ticks: 0,
            pictures: 0,
            paused: false,
            cut: (0, 0),
            works,
            empty,
            writer: Some(writer),
            began: Instant::now(),
            spent: Spent::default(),
            file,
        };
        println!("record: the window has {w}x{h} pixels, sharp up to a zoom of {:.2}", film.stage.sharp());
        Ok(film)
    }

    /// Seconds since the beginning, by the clock of the film.
    pub fn time(&self) -> f64 {
        self.ticks as f64 / f64::from(self.fps)
    }

    pub fn frame(&self) -> Duration {
        Duration::from_secs(1) / self.fps
    }

    /// While it is paused the program goes on, but no picture is taken. It goes on with a cut, or the last picture melts into the next
    /// ones for so many seconds.
    pub fn pause(&mut self, on: bool, melts: f64) {
        if self.paused && !on {
            self.cut = (self.pictures, (melts * f64::from(self.fps)).round() as u64);
        }
        self.paused = on;
    }

    pub fn drew(&mut self, time: Duration) {
        self.spent.draw += time.as_secs_f32();
    }

    pub fn loaded(&mut self, time: Duration) {
        self.spent.loads += 1;
        self.spent.loading += time.as_secs_f32();
    }

    /// Whether the window has drawn a picture since the last question.
    pub fn came(&mut self) -> bool {
        let count = tap::count();
        std::mem::replace(&mut self.came, count) != count
    }

    /// Gives the last picture on, with everything that is seen at this moment. `mouse`: its place in pixels of the window.
    pub fn give(&mut self, mouse: Option<(f32, f32)>) -> Result<(), String> {
        if self.paused {
            return Ok(());
        }
        let begun = Instant::now();
        let to = (self.pictures % WORKERS as u64) as usize;
        let mut bytes = self.empty[to].try_recv().unwrap_or_default();
        let (w, h) = tap::read(&mut bytes)?;
        let copied = Instant::now();
        let shot = self.stage.shot(self.time(), mouse, &self.arrow);
        let (from, long) = self.cut;
        let share = if self.pictures < from + long { soft((self.pictures - from + 1) as f32 / (long + 1) as f32) } else { 1. };
        let sent = self.works[to].send(Work { window: Picture { w, h, bytes }, shot, share });
        self.spent.take += (copied - begun).as_secs_f32();
        self.spent.hand += copied.elapsed().as_secs_f32();
        self.pictures += 1;
        sent.map_err(|_| "the film has broken off".to_owned())
    }

    /// The clock goes to the next picture.
    pub fn next(&mut self) {
        // Counted from the beginning, so that nothing adds up.
        let at = |tick: u64| Duration::from_nanos(tick * 1_000_000_000 / u64::from(self.fps));
        clock::forward(at(self.ticks + 1) - at(self.ticks));
        self.ticks += 1;
    }

    /// One line of words, below or above.
    pub fn caption(&mut self, text: &str, lasts: f64, above: bool) -> Result<(), String> {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let unit = h / 1080.;
        let picture = words::line(text, w, unit)?;
        let at = |y: f32| if above { y * unit } else { h - y * unit };
        let (t, short) = (self.time(), (lasts / 4.).min(0.35));
        let shade = Some((at(330.), at(60.)));
        self.stage.say(
            Words { picture, at: (w / 2., at(66.)), begun: t, lasts, comes: short, goes: short, shade, room: if above { -1. } else { 1. } },
            t,
        );
        Ok(())
    }

    /// The name in the middle. `first`: it is there when the film begins; `last`: it stays until it ends.
    pub fn title(&mut self, name: &str, under: &str, lasts: f64, first: bool, last: bool) -> Result<(), String> {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let picture = words::title(name, under, w, h / 1080.)?;
        let t = self.time();
        let (comes, goes) = (if first { 0. } else { 0.6 }, if last { 0. } else { 0.5 });
        self.stage.say(
            Words { picture, at: (w / 2., h / 2.), begun: t, lasts: if last { 1e6 } else { lasts }, comes, goes, shade: None, room: 0. },
            t,
        );
        Ok(())
    }

    /// The film is ready; the clock runs again by itself.
    pub fn end(mut self, cx: &mut App) -> Result<(), String> {
        tap::open(false)?;
        clock::release();
        ui::fonts::set_grey(false, cx);
        win32::filmed(self.window, false);
        self.works.clear();
        let written = self.writer.take().map_or(Ok(()), |writer| writer.join().unwrap_or_else(|_| Err("the writer broke off".into())));
        let Spent { draw, take, hand, loads, loading } = self.spent;
        let (all, count) = (self.began.elapsed().as_secs_f32(), self.pictures.max(1) as f32);
        let one = |seconds: f32| seconds * 1000. / count;
        println!(
            "record: {} pictures, {:.1} s of film in {all:.0} s, {:.0} ms each: draw {:.1}, take {:.1}, hand on {:.1}",
            self.pictures,
            count / self.fps as f32,
            one(all),
            one(draw),
            one(take),
            one(hand)
        );
        println!("record: {loads} pictures waited {loading:.1} s together for something to load");
        let bytes = std::fs::metadata(&self.file).map_or(0, |file| file.len());
        println!("record: {} has {:.1} MB", self.file.file_name().unwrap_or_default().to_string_lossy(), bytes as f32 / 1e6);
        if written.is_ok() {
            let _ = std::fs::remove_file(self.file.with_extension("log"));
        }
        written
    }
}
