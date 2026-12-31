//! orbit-desktop [<book files>] [--data <folder>] [--shelf mine|example] [--screen library|reader|stats|settings]
//!               [--size 1440x900] [--at x,y] [--background] [--play "<steps>"] [--out <folder>]
//!               [--now 20261222,20:14] [--plain-fonts] [--fonts] [--server http://127.0.0.1:8791] [--language en]
//! What is not said is as it was when the program was closed, see `session`; where the library lies tells `start`.
//! orbit-desktop --fill <folder>
//! orbit-desktop --moon-check <report.txt> [--cloud] [<place of Moon+ Reader> ...] [--data <folder>]
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod app;
mod book;
mod cloud;
mod disk;
mod fell;
mod keys;
mod link;
mod look;
mod model;
mod play;
mod prefs;
mod reader;
mod record;
#[cfg(test)]
mod samples;
mod session;
mod start;
mod told;
mod ui;
mod updates;

use app::{Orbit, Screen};
use gpui::*;
use model::clock::{self, Moment};
use session::{Session, Stand};
use start::Claim;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use ui::{fonts, scale, t, win32};

fn option(name: &str) -> Option<String> {
    std::env::args().skip_while(|arg| arg != name).nth(1)
}

fn has(name: &str) -> bool {
    std::env::args().any(|arg| arg == name)
}

fn numbers(name: &str, between: char) -> Option<(f32, f32)> {
    let text = option(name)?;
    let pair = text.split_once(between).and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
    if pair.is_none() {
        eprintln!("{name} {text}: two numbers with a {between:?} between them are expected");
    }
    pair
}

/// `--fill` makes the invented library in a folder and needs no window.
fn fill() -> Option<Result<String, String>> {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|arg| arg == "--fill")?;
    Some(args.get(at + 1).ok_or_else(|| "--fill <folder>".to_owned()).and_then(|folder| Ok(model::fill::fill(folder.as_ref())?)))
}

/// The library of this person, or the folder of `--data`. Plays and windows in the background are tests: they never touch a library.
fn data_folder() -> PathBuf {
    let asked = option("--data").map(PathBuf::from);
    if asked.is_none() && ["--play", "--background"].into_iter().any(has) {
        eprintln!("--play and --background need --data <folder>: a test does not touch the library of a person");
        std::process::exit(2);
    }
    asked.unwrap_or_else(start::library)
}

/// `--now 20261222,20:14`: a known evening, for pictures. The invented reading always goes up to this hour.
fn pretend() {
    let Some(text) = option("--now") else { return };
    let moment = text.split_once(',').and_then(|(date, time)| {
        let (hours, minutes) = time.split_once(':')?;
        Some(Moment { date: date.parse().ok()?, seconds: hours.parse::<u32>().ok()? * 3600 + minutes.parse::<u32>().ok()? * 60 })
    });
    match moment {
        Some(moment) => clock::pretend(moment),
        None => eprintln!("--now {text}: a day and a time are expected, 20261222,20:14"),
    }
}

fn main() {
    updates::install::wait_for_previous();
    win32::console();
    if let Some(filled) = fill() {
        match filled {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        }
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let data = data_folder();
    let set = prefs::recall(&data);
    // Before the first word is said, and before anything is made in the folder.
    let tongue = start::tongue(&set, &model::shelf_folder(&data, false), &data);
    prefs::speak(tongue.or(set.language));
    if let Some(checked) = cloud::check::asked(&args, &model::shelf_folder(&data, false), &set) {
        match checked {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        }
        return;
    }
    if let Err(error) = std::fs::create_dir_all(&data) {
        eprintln!("{}: {error}", data.display());
    }
    let _watch = fell::watch(&data, has("--background"));
    let last: Session = model::recall(&data, session::KEY).unwrap_or_default();
    let screen = match option("--screen").as_deref() {
        Some("library") => Screen::Library,
        Some("reader") => Screen::Reader,
        Some("stats") => Screen::Stats,
        Some("settings") => Screen::Settings,
        _ => last.screen.unwrap_or(Screen::Library),
    };
    // Somebody's own books come first, also when there are none yet. The invented ones are looked at once, not every day.
    let example = start::wants_example();
    let files = start::files(&args);
    let Some(claim) = start::claim(&data, &files, !has("--background")) else {
        eprintln!("{}: another window has this folder open", data.display());
        return;
    };
    pretend();
    if has("--play") {
        ui::clock::watch();
    }
    // After its window was closed the program may still have something to send, see `Cloud::goodbye`.
    gpui_platform::application().with_quit_mode(QuitMode::Explicit).run(move |cx: &mut App| {
        cx.set_app_identity("OrbitReader", &t("ui.title"));
        fonts::load(has("--plain-fonts"), cx);
        if has("--fonts") {
            fonts::report(cx);
            cx.quit();
            return;
        }
        keys::bind(cx);
        open(screen, data, claim, example, last, files, tongue, cx);
    });
}

/// Files of this start and of every later one come to the window that is there; it shows itself for them.
fn listen(data: &Path, files: Vec<PathBuf>, window: AnyWindowHandle, app: Entity<Orbit>, cx: &mut App) {
    let (bell, data, mut files) = (start::hear(data), data.to_owned(), files);
    cx.spawn(async move |cx| {
        loop {
            bell.rung().await;
            files.extend(start::given(&data));
            let files = std::mem::take(&mut files);
            if !files.is_empty() && window.update(cx, |_, window, cx| app::receive(&app, &files, window, cx)).is_err() {
                return;
            }
        }
    })
    .detach();
}

/// Where the window begins, and whether it is maximised from there.
struct Start {
    stand: Stand,
    maximised: bool,
}

/// As it was when the program was closed. The first time: the size of the sketch if the screen has room for it, otherwise the largest
/// that fits, in the middle of what the task bar leaves free.
fn begin(last: Session) -> Start {
    let (area, device) = (win32::work_area(), win32::screen_scale());
    let whole = |v: f32| (v * device).round() as i32;
    let (known, asked, place) = (last.stand.and_then(Stand::seen), numbers("--size", 'x'), numbers("--at", ','));
    let sketch = (ui::scale::SKETCH.w, ui::scale::SKETCH.h);
    let (aw, ah) = match ((area.right - area.left) as f32 / device, (area.bottom - area.top) as f32 / device) {
        // Windows answers with nothing while the screen is locked or changes.
        (w, h) if w < 1. || h < 1. => sketch,
        area => area,
    };
    let (w, h) = match (asked, known) {
        (Some((w, h)), _) => (whole(w), whole(h)),
        (None, Some(known)) => (known.w, known.h),
        (None, None) => {
            let share = (aw / sketch.0).min(ah / sketch.1).min(1.);
            (whole(sketch.0 * share), whole(sketch.1 * share))
        }
    };
    let (x, y) = match (place, known) {
        (Some((x, y)), _) => (whole(x), whole(y)),
        (None, Some(known)) => (known.x, known.y),
        // A window that is larger than its screen begins at the corner: its bar must be there for the hand.
        (None, None) => (((whole(aw) - w) / 2).max(0), ((whole(ah) - h) / 2).max(0)),
    };
    Start { stand: Stand { x, y, w, h }, maximised: last.maximised && asked.is_none() && place.is_none() }
}

#[allow(clippy::too_many_arguments)]
fn open(
    screen: Screen,
    data: PathBuf,
    claim: Claim,
    example: bool,
    last: Session,
    files: Vec<PathBuf>,
    tongue: Option<prefs::Tongue>,
    cx: &mut App,
) {
    let background = has("--background");
    let Start { stand, maximised } = begin(last);
    // A maximised window has the size of its screen already before it is shown: its first picture is the right one.
    let area = maximised.then_some(stand).and_then(|stand| win32::free_area(win32::Rect::at(stand.x, stand.y, stand.w, stand.h)));
    let first = area.map_or(stand, |area| Stand { x: area.left, y: area.top, w: area.right - area.left, h: area.bottom - area.top });
    let device = win32::screen_scale();
    let part = |v: i32| gpui::px(v as f32 / device);
    let bounds = Bounds::new(point(part(first.x), part(first.y)), size(part(first.w), part(first.h)));
    // The first layout is already made for this size, though the window gets it a little later.
    scale::follow(part(stand.w).into(), part(stand.h).into(), false, false, false);
    if area.is_some() {
        scale::follow(bounds.size.width.into(), bounds.size.height.into(), false, true, screen == Screen::Reader);
    }
    scale::settle();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some(t("ui.title")), appears_transparent: true, traffic_light_position: None }),
        window_min_size: Some(size(gpui::px(ui::scale::LEAST.w), gpui::px(ui::scale::LEAST.h))),
        focus: !background,
        // Shown when the first picture of it is complete.
        show: false,
        inactive_frame_interval: None,
        ..Default::default()
    };
    let folder = data.clone();
    let opening = cx.open_window(options, move |window, cx| {
        let model = cx.new(|cx| model::Model::new(data, example, cx));
        Orbit::open(model, screen, tongue, window, cx)
    });
    cx.spawn(async move |cx| {
        let window = match opening.await {
            Ok(window) => window,
            Err(error) => {
                eprintln!("no window: {error:#}");
                fell::without_window(&error);
                cx.update(|cx| cx.quit());
                return;
            }
        };
        let Ok((app, Some(hwnd))) = window.update(cx, |_, window, cx| (cx.entity(), win32::hwnd(window))) else { return };
        // Windows gives it back at the end of the program, however that comes.
        claim.tell(hwnd);
        updates::install::started();
        // gpui gives a hidden window its place only when it is activated, which takes the keyboard from everybody.
        win32::place(hwnd, first.x, first.y);
        win32::resize(hwnd, first.w, first.h);
        // The covers of the first screen, but nobody waits longer than this for a slow disk.
        for _ in 0..60 {
            if cx.update(|cx| app.read(cx).ready(cx)) {
                break;
            }
            cx.background_executor().timer(Duration::from_millis(10)).await;
        }
        // Not inside of an update: Windows asks for the first frame at once.
        let (outer, (w, h)) = (win32::outer(hwnd), win32::client(hwnd));
        let normal = win32::Rect::at(stand.x, stand.y, stand.w + outer.right - outer.left - w, stand.h + outer.bottom - outer.top - h);
        match area {
            Some(_) if !background => win32::show_maximised(hwnd, normal),
            Some(_) => {
                win32::maximised(hwnd, true, normal);
                win32::show(hwnd, true);
            }
            None => win32::show(hwnd, background),
        }
        cx.update(|cx| app::warm(&app, cx));
        cx.update(|cx| listen(&folder, files, window.into(), app.clone(), cx));
        if has("--play") {
            println!("window after {:.0} ms", win32::process_times().0);
        }
        if let Some(steps) = option("--play") {
            let out = PathBuf::from(option("--out").unwrap_or_else(|| ".".into()));
            cx.update(|cx| play::play(steps, out, window.into(), hwnd, app, cx));
        }
    })
    .detach();
}
