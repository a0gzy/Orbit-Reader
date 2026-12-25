//! Plays the program from inside, for tests and pictures: `--play "wait 300; click 700,400; key ctrl-f; shot a.png; quit"`.
//! No real mouse and no real keyboard is touched, the window may lie behind all others. Places are design units.
//!
//! | Step | What it does |
//! |---|---|
//! | `wait 300` | milliseconds |
//! | `move x,y` `down x,y` `up x,y` `click x,y` `double x,y` `right x,y` | the mouse; `leave` takes it out of the window |
//! | `drag x,y x,y 300` | press, move in small steps for this time, release |
//! | `wheel x,y,-2` | notches, down is negative; `shift-wheel` turns it sideways |
//! | `key ctrl-f` | a key; after `layout ru` letters come as the Russian layout gives them |
//! | `over x,y file` `drop x,y file` | a file held above the window; let go there; several with a `\|` between them |
//! | `answer file` | the file that the next dialog gives back |
//! | `still on` | as if animations were switched off in Windows |
//! | `type words` | letters with the keys they lie on, up to the next `;` |
//! | `size 1920x1032` | the content of the window; `resize 1080x675 1920x1032 900` changes it smoothly |
//! | `max` `restore` | maximised without coming to the front; `place x,y` puts the window somewhere else on the screen |
//! | `shot a.png` | picture of the window, into `--out` |
//! | `part x,y,w,h` | keeps a part of the window; `film 8 x,y,w,h` one after the other while something moves |
//! | `sheet b.png 3` | the kept parts under each other in one picture, three times as large |
//! | `measure on` `measure off` | times of the frames between the two |
//! | `state` | for the log: shelf, book, chapter, page, screen, scale, where the keys go |
//! | `frames` `memory` `say words` | frames since the last question, megabytes, a line; `hit x,y` asks what Windows would grab |
//! | `close` | the window goes as by its button; the program may still have something to send, and the steps after it go on until its end |
//! | `quit` | the end; without it the window stays |
//!
//! What a play cannot wait for is made by hand:
//!
//! | Step | What it does |
//! |---|---|
//! | `pretend account in` | Dropbox at once in a state: `out`, `asked`, `checking`, `in`, `refused`, `lost` (no network to it) |
//! | `pretend account google in` | the same with Google Drive; `none`: a program that was built without the ids of Google |
//! | `pretend elsewhere 47` | as if the tablet had read the open book up to 47 % |
//! | `pretend moving 2 4` | as if two of four books of the old library had been taken over; `pretend moving off` |
//! | `pretend release 9.0.0` | as if this version had been found |
//! | `pretend fall window` | the thread of the window falls, or one of the `pool` of Windows; `held` and `aside`: only a piece of work does. See `fell` |
//!
//! A hand, for films and also without one:
//!
//! | Step | What it does |
//! |---|---|
//! | `glide x,y 700` | the mouse goes there in 700 ms like a hand; through several places: `glide 200,300 400,320 600,300 1500` |
//! | `circle x,y,r 0 120 2000` | along a circle around x,y, from one angle to another: 0 is the top, with the clock |
//! | `press` `press twice` `hold` `release` | the left button where the mouse is |
//! | `pull x,y 700` | goes there with the button held, in a straight line; also through several places |
//! | `scroll 5 1200` | five notches down as one soft stroke, for lists and shelves; `wheel -1` is one hard notch where the mouse is |
//! | `@file` | the steps of a file: one or more in a line, `#` begins a remark |
//!
//! A film (`record`, more in README-RECORD.md). While it is recorded the clock of the program goes from picture to picture:
//!
//! | Step | What it does |
//! |---|---|
//! | `record a.mp4 1920x1080 60` | begins; a fourth number is the quality, 20 unless said, less is better |
//! | `record pause` `record on` `record off` | the program goes on unseen; a cut, `record on 500` a soft one; the film is ready |
//! | `camera x,y,zoom 900` `camera whole 900` | goes there while the next steps run; `camera wait` waits until it has arrived |
//! | `caption "words" 2500` | a line below, `caption above "words" 2500` one above, while the next steps run |
//! | `title "Orbit" "words" 2500` | the name in the middle; `title first ..` is there from the start, `title last ..` stays to the end |
//! | `hush` | the words go now |
//! | `fade out 600` `fade in 900` | the window goes into the ground and comes out of it, while the next steps run |
//! | `arrow off` `arrow on` | whether the arrow of the mouse is seen |
use crate::{
    app::Orbit,
    cloud::{Account, Kind},
    model::aside,
    record::{
        Film, Wish,
        stage::{Path as Way, View, soft},
    },
    ui::{self, design, px, room, scale, text, win32},
};
use gpui::*;
use image::RgbaImage;
use std::{
    cell::Cell,
    future::poll_fn,
    path::PathBuf,
    task::Poll,
    time::{Duration, Instant},
};

thread_local! {
    static PLAYING: Cell<bool> = const { Cell::new(false) };
    static ANSWER: Cell<Option<PathBuf>> = const { Cell::new(None) };
}

/// The file that is "chosen" when the program would open the dialog of Windows, which would stand in front of somebody
/// else's work.
pub fn answer() -> Option<PathBuf> {
    ANSWER.take()
}

/// Whether nobody sits before the window: it is never the active one then, but shall look like that.
pub fn playing() -> bool {
    PLAYING.get()
}

/// Whether the arrow of the mouse is this window's own: then it may hide it. In a play it always is, though Windows knows nothing of it.
pub fn has_mouse(window: &Window) -> bool {
    playing() || window.is_window_hovered()
}

/// Two numbers with a sign between them.
fn pair(text: &str, between: char) -> Option<(f32, f32)> {
    let (a, b) = text.trim().split_once(between)?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

struct Player {
    /// Where our own mouse is. gpui looks for the real one whenever the window changes, so it is told again then.
    mouse: Cell<Point<Pixels>>,
    window: AnyWindowHandle,
    hwnd: win32::Hwnd,
    app: Entity<Orbit>,
    out: PathBuf,
    russian: bool,
    normal: win32::Rect,
    frames: u64,
    parts: Vec<RgbaImage>,
    /// The button is held down.
    held: bool,
    /// The arrow of the mouse is not wanted in the film.
    unseen: bool,
    film: Option<Film>,
    /// Time that passed in the film without a whole picture.
    owed: Duration,
}

/// Outside of every window.
const AWAY: Point<Pixels> = Point { x: gpui::px(-1e4), y: gpui::px(-1e4) };
const FRAME: Duration = Duration::from_millis(17);
/// Two frames, then the last one has surely come through.
const LAG: Duration = Duration::from_millis(34);

impl Player {
    fn input(&self, event: PlatformInput, cx: &mut AsyncApp) -> bool {
        let sent = self.window.update(cx, |_, window, cx| window.dispatch_event(event, cx));
        sent.is_ok_and(|result| !result.propagate)
    }

    fn at(&self, text: &str) -> Option<Point<Pixels>> {
        pair(text, ',').map(|(x, y)| point(px(x), px(y)))
    }

    fn mouse(&self, position: Point<Pixels>, pressed: bool, cx: &mut AsyncApp) {
        if self.mouse.replace(position) != position {
            win32::arrow_hidden(true);
        }
        let pressed_button = pressed.then_some(MouseButton::Left);
        self.input(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button, modifiers: Modifiers::default() }), cx);
    }

    fn down(&self, position: Point<Pixels>, button: MouseButton, click_count: usize, cx: &mut AsyncApp) {
        self.input(
            PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers: Modifiers::default(), click_count, first_mouse: false }),
            cx,
        );
    }

    fn up(&self, position: Point<Pixels>, button: MouseButton, click_count: usize, cx: &mut AsyncApp) {
        self.input(PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers: Modifiers::default(), click_count }), cx);
    }

    /// The Russian layout: the letter on the same key as a Latin one, and back.
    fn other_letter(&self, letter: char, to_russian: bool) -> Option<char> {
        let (latin, russian) = (text::plain("books.keys.latin"), text::plain("books.keys.russian"));
        let (from, to) = if to_russian { (latin, russian) } else { (russian, latin) };
        let lower = letter.to_lowercase().next()?;
        from.chars().position(|c| c == lower).and_then(|i| to.chars().nth(i))
    }

    fn key(&self, name: &str, cx: &mut AsyncApp) -> Result<(), String> {
        let mut stroke = Keystroke::parse_with_os(name, OperatingSystem::Windows).map_err(|e| e.to_string())?;
        let plain = !stroke.modifiers.control && !stroke.modifiers.alt;
        let mut letters = stroke.key.chars();
        if let (true, true, Some(letter), None) = (self.russian, plain, letters.next(), letters.next()) {
            stroke.key_char = self.other_letter(letter, true).map(String::from);
        }
        self.window.update(cx, |_, window, cx| window.dispatch_keystroke(stroke, cx)).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn letter(&self, letter: char, cx: &mut AsyncApp) {
        let key = match letter {
            ' ' => "space".to_owned(),
            other => self.other_letter(other, false).unwrap_or(other).to_lowercase().to_string(),
        };
        let modifiers = Modifiers { shift: letter.is_uppercase(), ..Default::default() };
        let stroke = Keystroke { modifiers, key, key_char: Some(letter.to_string()) };
        let _ = self.window.update(cx, |_, window, cx| window.dispatch_keystroke(stroke, cx));
    }

    /// The scale factor of the screen: 1 for 100 %.
    fn device(&self, cx: &mut AsyncApp) -> f32 {
        self.window.update(cx, |_, window, _| window.scale_factor()).unwrap_or(1.)
    }

    fn size(&self, w: f32, h: f32, cx: &mut AsyncApp) {
        let device = self.device(cx);
        // Not inside of an update: Windows answers with messages that gpui handles at once.
        win32::resize(self.hwnd, (w * device).round() as i32, (h * device).round() as i32);
        self.mouse(self.mouse.get(), false, cx);
    }

    fn picture(&self) -> Result<RgbaImage, String> {
        let (w, h, mut pixels) = win32::picture(self.hwnd).ok_or("no picture")?;
        for p in pixels.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        RgbaImage::from_raw(w, h, pixels).ok_or("a picture of another size".to_owned())
    }

    /// A part of the window: left, top, width, height in design units.
    fn part(&self, text: &str) -> Result<RgbaImage, String> {
        let numbers: Vec<f32> = text.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        let [x, y, w, h] = numbers[..] else { return Err(format!("{text}: left,top,width,height")) };
        let whole = self.picture()?;
        let device = win32::screen_scale();
        let unit = |v: f32| (v * scale() * device).max(0.) as u32;
        Ok(image::imageops::crop_imm(&whole, unit(x), unit(y), unit(w), unit(h)).to_image())
    }

    fn save(&self, name: &str, picture: &RgbaImage) -> Result<(), String> {
        let file = self.out.join(name);
        picture.save(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        println!("{name}: {}x{}", picture.width(), picture.height());
        Ok(())
    }

    /// The collected parts under each other, enlarged.
    fn sheet(&mut self, name: &str, times: u32) -> Result<(), String> {
        let parts = std::mem::take(&mut self.parts);
        let (w, h) = (parts.iter().map(|p| p.width()).max().unwrap_or(1), parts.iter().map(|p| p.height() * times + 6).sum::<u32>().max(1));
        let mut sheet = RgbaImage::from_pixel(w * times, h, image::Rgba([90, 90, 90, 255]));
        let mut y = 0;
        for part in &parts {
            let large = image::imageops::resize(part, part.width() * times, part.height() * times, image::imageops::FilterType::Nearest);
            image::imageops::replace(&mut sheet, &large, 0, y);
            y += large.height() as i64 + 6;
        }
        self.save(name, &sheet)
    }

    async fn step(&mut self, step: &str, cx: &mut AsyncApp) -> Result<(), String> {
        let (name, rest) = step.split_once(char::is_whitespace).unwrap_or((step, ""));
        let rest = rest.trim();
        let place = || self.at(rest).ok_or_else(|| format!("{step}: no place"));
        let left = MouseButton::Left;
        match name {
            "wait" => self.pass(Duration::from_millis(rest.parse().unwrap_or(100)), cx).await?,
            "move" => self.mouse(place()?, false, cx),
            "glide" | "circle" | "pull" => self.go(name, rest, cx).await?,
            "press" if rest.is_empty() || rest == "twice" => {
                for count in 1..=if rest == "twice" { 2 } else { 1 } {
                    self.hold(count, cx);
                    self.pass(Duration::from_millis(90), cx).await?;
                    self.release(count, cx);
                    self.pass(Duration::from_millis(if count == 1 && rest == "twice" { 90 } else { 0 }), cx).await?;
                }
            }
            "hold" => self.hold(1, cx),
            "release" => self.release(1, cx),
            "scroll" => self.scroll(rest, cx).await?,
            "record" | "camera" | "caption" | "title" | "hush" | "fade" | "arrow" => self.direct(name, rest, cx).await?,
            "down" => {
                self.mouse(place()?, false, cx);
                self.down(place()?, left, 1, cx);
            }
            "up" => self.up(place()?, left, 1, cx),
            "click" | "double" | "right" => {
                let at = place()?;
                let button = if name == "right" { MouseButton::Right } else { left };
                self.mouse(at, false, cx);
                for count in 1..=if name == "double" { 2 } else { 1 } {
                    self.down(at, button, count, cx);
                    self.pass(FRAME, cx).await?;
                    self.up(at, button, count, cx);
                }
            }
            "drag" => {
                let mut parts = rest.split_whitespace();
                let (from, to) = (parts.next().and_then(|p| self.at(p)), parts.next().and_then(|p| self.at(p)));
                let (from, to) = from.zip(to).ok_or_else(|| format!("{step}: two places"))?;
                let time = parts.next().and_then(|p| p.parse().ok()).unwrap_or(200_u64);
                self.mouse(from, false, cx);
                self.down(from, left, 1, cx);
                let steps = (time / 16).max(2);
                for i in 1..=steps {
                    self.pass(Duration::from_millis(time / steps), cx).await?;
                    self.mouse(from + (to - from) * (i as f32 / steps as f32), true, cx);
                }
                self.up(to, left, 1, cx);
            }
            "over" | "drop" => {
                let (at, file) = rest.split_once(char::is_whitespace).ok_or("a place and a file")?;
                let position = self.at(at).ok_or("a place and a file")?;
                let paths = ExternalPaths(file.split('|').map(|file| PathBuf::from(file.trim())).collect());
                self.input(PlatformInput::FileDrop(FileDropEvent::Entered { position, paths }), cx);
                if name == "drop" {
                    self.pass(FRAME, cx).await?;
                    self.input(PlatformInput::FileDrop(FileDropEvent::Submit { position }), cx);
                }
            }
            "answer" => ANSWER.set(Some(rest.into())),
            "still" => {
                let on = rest == "on";
                cx.update(|cx| {
                    crate::ui::motion::set_still(on);
                    cx.set_reduce_motion(on);
                });
            }
            "leave" => self.mouse(AWAY, false, cx),
            "wheel" | "shift-wheel" => {
                let (at, notches) = rest.rsplit_once(',').unwrap_or(("", rest));
                let position = if at.is_empty() { self.mouse.get() } else { self.at(at).ok_or("wheel x,y,notches")? };
                let lines = notches.trim().parse::<f32>().unwrap_or(0.) * 3.;
                let delta = ScrollDelta::Lines(if name == "wheel" { point(0., lines) } else { point(lines, 0.) });
                self.mouse(position, false, cx);
                self.input(PlatformInput::Scroll(ScrollEvent { position, delta, ..Default::default() }), cx);
            }
            "key" => self.key(rest, cx)?,
            "layout" => self.russian = rest == "ru",
            "type" => {
                for letter in rest.chars() {
                    self.letter(letter, cx);
                    // Somebody who types quickly; in a test there is no need to wait.
                    self.pass(if self.film.is_some() { Duration::from_millis(95) } else { FRAME }, cx).await?;
                }
            }
            "size" => {
                let (w, h) = pair(rest, 'x').ok_or("size 1920x1032")?;
                self.size(w, h, cx);
            }
            "resize" => {
                let mut parts = rest.split_whitespace();
                let from = parts.next().and_then(|p| pair(p, 'x')).ok_or("resize 1080x675 1920x1032 900")?;
                let to = parts.next().and_then(|p| pair(p, 'x')).ok_or("resize 1080x675 1920x1032 900")?;
                let time = parts.next().and_then(|p| p.parse().ok()).unwrap_or(600_f32) / 1000.;
                let begun = ui::now();
                loop {
                    let share = (ui::since(begun).as_secs_f32() / time).min(1.);
                    let part = |a: f32, b: f32| (a + (b - a) * share).round();
                    self.size(part(from.0, to.0), part(from.1, to.1), cx);
                    if share >= 1. {
                        break;
                    }
                    self.pass(Duration::from_millis(15), cx).await?;
                }
            }
            "max" | "restore" => {
                if name == "max" {
                    self.normal = win32::outer(self.hwnd);
                }
                win32::maximised(self.hwnd, name == "max", self.normal);
                self.mouse(self.mouse.get(), false, cx);
            }
            "place" => {
                let (x, y) = pair(rest, ',').ok_or("place 100,50")?;
                win32::place(self.hwnd, x as i32, y as i32);
            }
            "shot" => {
                cx.background_executor().timer(LAG).await;
                self.save(rest, &self.picture()?)?;
            }
            "part" => {
                cx.background_executor().timer(LAG).await;
                self.parts.push(self.part(rest)?);
            }
            "film" => {
                let (count, place) = rest.split_once(char::is_whitespace).ok_or("film 8 left,top,width,height")?;
                for _ in 0..count.parse().unwrap_or(8) {
                    self.parts.push(self.part(place)?);
                    self.pass(FRAME, cx).await?;
                }
            }
            "sheet" => {
                let (name, times) = rest.split_once(char::is_whitespace).unwrap_or((rest, "2"));
                self.sheet(name, times.trim().parse().unwrap_or(2))?;
            }
            "measure" => {
                let meter = cx.update(|cx| self.app.read(cx).meter.clone());
                if rest == "on" { meter.start() } else { println!("measured: {}", meter.stop()) }
            }
            "frames" => {
                let now = cx.update(|cx| self.app.read(cx).meter.frames());
                println!("frames since the last question: {}", now - std::mem::replace(&mut self.frames, now));
            }
            // How many frames Windows asks for in this time, whether something is drawn or not.
            "pulse" => {
                let count = std::rc::Rc::new(Cell::new(0));
                fn again(count: std::rc::Rc<Cell<u32>>, until: Instant, window: &Window) {
                    window.on_next_frame(move |window, _| {
                        count.set(count.get() + 1);
                        if Instant::now() < until {
                            again(count, until, window);
                        }
                    });
                }
                let time = Duration::from_millis(rest.parse().unwrap_or(1000));
                let _ = self.window.update(cx, |_, window, _| again(count.clone(), Instant::now() + time, window));
                cx.background_executor().timer(time).await;
                println!(
                    "pulse: {} frames in {} ms, animations {}",
                    count.get(),
                    time.as_millis(),
                    if crate::ui::still() { "off" } else { "on" }
                );
            }
            "memory" => {
                let (now, peak, private) = win32::memory();
                println!("memory: {now:.0} MB in RAM, at most {peak:.0}, private {private:.0}");
                println!("  of it {}", cx.update(|cx| self.app.read(cx).weight(cx)));
            }
            "pretend" => cx.update(|cx| self.pretend(rest, cx)).ok_or_else(|| format!("{step}: see the table in play.rs"))?,
            "state" => {
                let screen = cx.update(|cx| self.app.read(cx).screen());
                // No titles: the books may be private.
                println!("state: {}", cx.update(|cx| self.app.read(cx).place(cx)));
                let keys = self.window.update(cx, |_, window, _| {
                    window.context_stack().iter().filter_map(|c| c.primary().map(|c| c.key.to_string())).collect::<Vec<_>>().join(" > ")
                });
                println!("state: {screen:?}, scale {:.3}, keys go to {}", scale(), keys.unwrap_or_default());
                let (outer, client) = (win32::outer(self.hwnd), win32::client(self.hwnd));
                println!("state: window at {},{} shows {}x{}, {:?}", outer.left, outer.top, client.0, client.1, win32::state(self.hwnd));
                if !win32::is_movable(self.hwnd) {
                    println!("state: Windows may not resize or maximise the window");
                }
            }
            "say" => println!("{rest}"),
            "hit" => {
                const HIT_TEST: u32 = 0x84;
                let (at, device) = (place()?, self.device(cx));
                self.mouse(at, false, cx);
                cx.background_executor().timer(FRAME).await;
                let (x, y) = win32::to_screen(self.hwnd, (f32::from(at.x) * device) as i32, (f32::from(at.y) * device) as i32);
                let code = win32::send(self.hwnd, HIT_TEST, 0, ((y as isize & 0xffff) << 16) | (x as isize & 0xffff));
                let what = match code {
                    1 => "content",
                    2 => "title bar",
                    8 => "minimise",
                    9 => "maximise",
                    20 => "close",
                    10..=17 => "an edge to resize",
                    _ => "something else",
                };
                println!("hit {rest}: {what} ({code})");
            }
            // A real message of Windows, with the layout that is chosen now: `press 66` is the key B.
            "press" => {
                const KEY_DOWN: u32 = 0x100;
                const KEY_UP: u32 = 0x101;
                let key: usize = rest.parse().map_err(|_| "press 66")?;
                win32::post(self.hwnd, KEY_DOWN, key, 1);
                win32::post(self.hwnd, KEY_UP, key, 0xC000_0001);
            }
            "close" => win32::close(self.hwnd),
            "quit" => {
                if self.film.is_some() {
                    self.direct("record", "off", cx).await?;
                }
                cx.update(|cx| cx.quit())
            }
            other => return Err(format!("unknown step {other}")),
        }
        Ok(())
    }
}

impl Player {
    /// What would need Dropbox, another device or a new version; None when the words are not understood.
    fn pretend(&self, words: &str, cx: &mut App) -> Option<()> {
        let (what, rest) = words.split_once(char::is_whitespace)?;
        let (app, rest) = (self.app.read(cx), rest.trim());
        let (model, cloud, updates) = (app.model().clone(), app.cloud().clone(), app.updates().clone());
        match what {
            "account" => {
                let (which, rest) = match rest.split_once(' ') {
                    Some(("google", rest)) => (Kind::Drive, rest.trim()),
                    Some(("dropbox", rest)) => (Kind::Dropbox, rest.trim()),
                    _ => (Kind::Dropbox, rest),
                };
                let account = match rest {
                    "none" | "lost" => {
                        cloud.update(cx, |cloud, cx| match rest {
                            "none" => cloud.pretend_none(which, cx),
                            _ => cloud.pretend_lost(which, cx),
                        });
                        return Some(());
                    }
                    "out" => Account::Out,
                    "asked" => Account::Asked,
                    "checking" => Account::Checking,
                    "in" => Account::In,
                    "refused" => Account::Refused,
                    _ => return None,
                };
                cloud.update(cx, |cloud, cx| cloud.pretend(which, account, cx));
            }
            "elsewhere" => {
                let share = rest.parse::<f32>().ok()? / 100.;
                model.update(cx, |model, cx| model.pretend_elsewhere(share, cx));
            }
            "moving" => {
                let moving = rest.split_once(' ').and_then(|(done, all)| Some((done.parse().ok()?, all.parse().ok()?)));
                model.update(cx, |model, cx| model.pretend_moving(moving, cx));
            }
            "release" => updates.update(cx, |updates, cx| updates.pretend(rest, cx)),
            "fall" => match rest {
                "window" => fall(),
                "pool" => cx.background_spawn(async { fall() }).detach(),
                "held" => cx.background_spawn(async { drop(std::panic::catch_unwind(fall)) }).detach(),
                "aside" => drop(aside("fall", fall)),
                _ => return None,
            },
            _ => return None,
        }
        Some(())
    }
}

fn fall() {
    panic!("a fall for a trial");
}

/// The steps one by one. `@file` stands for those of a file; there every line may have several, and `#` begins a remark.
fn script(text: &str) -> Vec<String> {
    let mut steps = Vec::new();
    for step in text.split([';', '\n']).map(str::trim).filter(|step| !step.is_empty()) {
        let Some(file) = step.strip_prefix('@') else {
            steps.push(step.to_owned());
            continue;
        };
        match std::fs::read_to_string(file) {
            Ok(text) => {
                let lines: Vec<&str> = text.lines().map(|line| line.split_once('#').map_or(line, |(line, _)| line)).collect();
                steps.extend(script(&lines.join("\n")));
            }
            Err(error) => println!("play: {file}: {error}"),
        }
    }
    steps
}

/// Lets everything else that is ready have its turn.
async fn breathe() {
    let mut waited = false;
    poll_fn(|context| {
        if std::mem::replace(&mut waited, true) {
            return Poll::Ready(());
        }
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await
}

/// Words in quotes, and what stands around them.
fn quoted(text: &str) -> (Vec<&str>, Vec<&str>) {
    let (mut words, mut rest) = (Vec::new(), Vec::new());
    for (n, part) in text.split('"').enumerate() {
        if n % 2 == 1 { words.push(part) } else { rest.extend(part.split_whitespace()) }
    }
    (words, rest)
}

/// The hand and the film.
impl Player {
    /// Time passes: by itself, or picture by picture while a film is recorded.
    async fn pass(&mut self, time: Duration, cx: &mut AsyncApp) -> Result<(), String> {
        let Some(frame) = self.film.as_ref().map(Film::frame) else {
            cx.background_executor().timer(time).await;
            return Ok(());
        };
        self.owed += time;
        // A little less than a whole one is one: times are given in milliseconds.
        while self.film.is_some() && self.owed + frame / 50 >= frame {
            self.owed = self.owed.saturating_sub(frame);
            self.shoot(cx).await?;
        }
        Ok(())
    }

    /// One picture of the film: what is due happens, the window is drawn, its picture is taken, and the clock goes on.
    async fn shoot(&mut self, cx: &mut AsyncApp) -> Result<(), String> {
        /// Longer than this nobody waits for a cover or a page.
        const PATIENCE: Duration = Duration::from_secs(5);
        let Some(mut film) = self.film.take() else { return Ok(()) };
        // Those who waited for this moment come first.
        breathe().await;
        breathe().await;
        let (begun, app) = (Instant::now(), self.app.clone());
        let complete = |cx: &mut AsyncApp| cx.update(|cx| app.read(cx).complete(cx));
        loop {
            let drawn = Instant::now();
            // It may happen that gpui does not draw at once, when it is just doing something else for the window.
            for _ in 0..50 {
                cx.update(|cx| app.update(cx, |_, cx| cx.notify()));
                win32::paint(self.hwnd);
                if film.came() {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(2)).await;
            }
            film.drew(drawn.elapsed());

            breathe().await;

            if complete(cx) || begun.elapsed() > PATIENCE {
                break;
            }
            // Something is still on its way: the clock stands until it is there, and nobody sees that it was late.
            let waits = Instant::now();
            while !complete(cx) && begun.elapsed() <= PATIENCE {
                cx.background_executor().timer(Duration::from_millis(2)).await;
            }
            film.loaded(waits.elapsed());
        }
        let time = film.time();
        film.stage.arrow(!self.unseen && !win32::arrow_hidden(false), time);
        let (at, device) = (self.mouse.get(), self.device(cx));
        let given = film.give((at != AWAY).then(|| (f32::from(at.x) * device, f32::from(at.y) * device)));
        film.next();
        self.film = Some(film);
        given
    }

    /// `glide`, `circle` and `pull`: places, then the time.
    async fn go(&mut self, how: &str, text: &str, cx: &mut AsyncApp) -> Result<(), String> {
        let parts: Vec<&str> = text.split_whitespace().collect();
        let time = |at: usize| parts.get(at).and_then(|part| part.parse::<f32>().ok());
        let (path, time) = if how == "circle" {
            let numbers: Vec<f32> = parts.first().into_iter().flat_map(|p| p.split(',')).filter_map(|n| n.trim().parse().ok()).collect();
            let ([x, y, r], Some(from), Some(to)) = (&numbers[..], time(1), time(2)) else { return Err("circle x,y,r 0 120 2000".into()) };
            (Way::circle((*x, *y), *r, from, to), time(3))
        } else {
            let mut places: Vec<(f32, f32)> = parts.iter().map_while(|part| pair(part, ',')).collect();
            let last = *places.last().ok_or("a place is missing")?;
            let time = time(places.len());
            // `pull x,y` without a time jumps there, as it always did.
            if how == "pull" && time.is_none() {
                self.mouse(point(px(last.0), px(last.1)), true, cx);
                return Ok(());
            }
            let at = self.mouse.get();
            // Out of nowhere it comes from below.
            let first = if at == AWAY { (places[0].0 + 150., room().h + 70.) } else { (design(at.x), design(at.y)) };
            places.insert(0, first);
            (Way::new(&places, how == "glide" && !self.held), time)
        };
        let time = time.unwrap_or(700.) / 1000.;
        let begun = ui::now();
        let pressed = self.held || how == "pull";
        loop {
            let share = (ui::since(begun).as_secs_f32() / time.max(0.001)).min(1.);
            let (x, y) = if share >= 1. { path.end() } else { path.at(soft(share)) };
            self.mouse(point(px(x), px(y)), pressed, cx);
            if share >= 1. {
                return Ok(());
            }
            self.pass(self.film.as_ref().map_or(FRAME, Film::frame), cx).await?;
        }
    }

    fn hold(&mut self, count: usize, cx: &mut AsyncApp) {
        self.held = true;
        self.film.iter_mut().for_each(|film| film.stage.press(film.time()));
        self.down(self.mouse.get(), MouseButton::Left, count, cx);
    }

    fn release(&mut self, count: usize, cx: &mut AsyncApp) {
        self.held = false;
        self.film.iter_mut().for_each(|film| film.stage.release(film.time()));
        self.up(self.mouse.get(), MouseButton::Left, count, cx);
    }

    /// Notches down, or up below 0, spread over a time like a stroke of the finger. A little of a notch comes with every picture: for
    /// what glides. Where a notch is a step, a page or a period, `wheel` is right.
    async fn scroll(&mut self, text: &str, cx: &mut AsyncApp) -> Result<(), String> {
        let (notches, time) = text.split_once(char::is_whitespace).unwrap_or((text, "900"));
        let notches: f32 = notches.parse().map_err(|_| "scroll 5 1200")?;
        let time = time.trim().parse::<f32>().map_err(|_| "scroll 5 1200")? / 1000.;
        let (begun, mut gone) = (ui::now(), 0.);
        loop {
            let share = (ui::since(begun).as_secs_f32() / time.max(0.001)).min(1.);
            let there = soft(share) * notches;
            let delta = ScrollDelta::Lines(point(0., (gone - there) * 3.));
            self.input(PlatformInput::Scroll(ScrollEvent { position: self.mouse.get(), delta, ..Default::default() }), cx);
            gone = there;
            if share >= 1. {
                return Ok(());
            }
            self.pass(self.film.as_ref().map_or(FRAME, Film::frame), cx).await?;
        }
    }

    /// What concerns only the film. Without one these steps do nothing, so a script can be tried before.
    async fn direct(&mut self, name: &str, rest: &str, cx: &mut AsyncApp) -> Result<(), String> {
        let (words, parts) = quoted(rest);
        let time = parts.last().and_then(|part| part.parse::<f64>().ok()).map(|time| time / 1000.);
        if name == "record" && !matches!(parts.first(), Some(&("on" | "off" | "pause"))) {
            let file = self.out.join(parts.first().ok_or("record a.mp4 1920x1080 60")?);
            let (w, h) = parts.get(1).and_then(|part| pair(part, 'x')).unwrap_or((1920., 1080.));
            let number = |at: usize, or: f32| parts.get(at).and_then(|part| part.parse().ok()).unwrap_or(or);
            let (fps, quality) = (number(2, 60.) as u32, number(3, 20.));
            let (hwnd, unit) = (self.hwnd, scale() * self.device(cx));
            let size = (w as usize & !1, h as usize & !1);
            self.owed = Duration::ZERO;
            let wish = Wish { file, size, fps: fps.max(1), quality };
            self.film = Some(cx.update(|cx| Film::begin(wish, hwnd, unit, cx))?);
            return Ok(());
        }
        if name == "camera" && parts[..] == ["wait"] {
            let left = self.film.as_ref().map_or(0., |film| film.stage.looks_for(film.time()));
            return self.pass(Duration::from_secs_f64(left), cx).await;
        }
        if name == "arrow" {
            self.unseen = rest == "off";
        }
        let Some(film) = &mut self.film else { return Ok(()) };
        let t = film.time();
        match name {
            "record" if rest == "off" => {
                let film = self.film.take().ok_or("no film")?;
                return cx.update(|cx| film.end(cx));
            }
            "record" => film.pause(rest == "pause", time.unwrap_or(0.)),
            "camera" => {
                let view = match parts.first() {
                    Some(&"whole") => film.stage.whole(),
                    Some(place) => {
                        let numbers: Vec<f32> = place.split(',').filter_map(|n| n.parse().ok()).collect();
                        let [x, y, zoom] = numbers[..] else { return Err("camera x,y,zoom 900".into()) };
                        View { x, y, zoom: zoom.clamp(0.3, 6.) }
                    }
                    None => return Err("camera x,y,zoom 900".into()),
                };
                film.stage.look(view, if parts.len() > 1 { time.unwrap_or(0.9) } else { 0.9 }, t);
            }
            "caption" => {
                film.caption(words.first().ok_or("words in quotes are missing")?, time.unwrap_or(2.5), parts.contains(&"above"))?
            }
            "title" => {
                let (name, under) = (words.first().ok_or("words in quotes are missing")?, words.get(1).unwrap_or(&""));
                film.title(name, under, time.unwrap_or(2.5), parts.contains(&"first"), parts.contains(&"last"))?;
            }
            "hush" => film.stage.hush(t),
            "fade" => film.stage.fade(parts.first() != Some(&"out"), time.unwrap_or(0.8), t),
            _ => {}
        }
        Ok(())
    }
}

pub fn play(steps: String, out: PathBuf, window: AnyWindowHandle, hwnd: win32::Hwnd, app: Entity<Orbit>, cx: &mut App) {
    PLAYING.set(true);
    // The window lies behind all others: a reader that is its first screen did not know until now that somebody is there.
    let told = window.update(cx, |_, window, cx| app.update(cx, |app, cx| app.tell_reader(window, cx)));
    if let Err(error) = told {
        eprintln!("play: {error}");
    }
    // As often as Windows would ask a window that is seen.
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(8)).await;
            // A film draws its pictures itself.
            if !ui::clock::is_held() {
                win32::paint(hwnd);
            }
        }
    })
    .detach();
    let mut player = Player {
        mouse: Cell::new(AWAY),
        window,
        hwnd,
        app,
        out,
        russian: false,
        normal: win32::outer(hwnd),
        frames: 0,
        parts: Vec::new(),
        held: false,
        unseen: false,
        film: None,
        owed: Duration::ZERO,
    };
    cx.spawn(async move |cx| {
        player.mouse(AWAY, false, cx);
        for step in script(&steps) {
            if let Err(error) = player.step(&step, cx).await {
                println!("play: {step}: {error}");
            }
            // One frame for everything that a step sets going. In a film only what the hand does takes one: the rest begins together.
            let hand = ["key", "click", "double", "right", "press", "hold", "release", "down", "up", "wheel", "shift-wheel", "move"];
            let frame = player.film.as_ref().map(Film::frame);
            if frame.is_none_or(|_| hand.contains(&step.split_whitespace().next().unwrap_or_default())) {
                let _ = player.pass(frame.unwrap_or(FRAME), cx).await;
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn places_and_sizes() {
        assert_eq!(pair("700,400", ','), Some((700., 400.)));
        assert_eq!(pair(" 1920x1032 ", 'x'), Some((1920., 1032.)));
        assert_eq!(pair("700", ','), None);
    }

    #[test]
    fn a_script_has_lines_remarks_and_words_in_quotes() {
        let file = std::env::temp_dir().join(format!("orbit-script-{}.txt", std::process::id()));
        std::fs::write(&file, "# a film\nglide 1,2 300; press  # there\n\nwait 5\n").unwrap();
        let steps = script(&format!("wait 1; @{}; quit", file.display()));
        std::fs::remove_file(file).unwrap();
        assert_eq!(steps, ["wait 1", "glide 1,2 300", "press", "wait 5", "quit"]);
        assert_eq!(quoted("above \"one two\" \"three\" 2500"), (vec!["one two", "three"], vec!["above", "2500"]));
    }

    #[test]
    fn both_layouts_have_the_same_keys() {
        let [latin, russian] = ["books.keys.latin", "books.keys.russian"].map(|key| text::plain(key).chars().count());
        assert!(latin > 30 && latin == russian);
    }
}
