//! The program: one window, four screens, the way between them, keys that mean the same everywhere.
use crate::{
    book::Place,
    cloud::{Cloud, Kind},
    keys, link, look,
    model::{self, Book, Model, Pictures},
    play,
    prefs::{self, Prefs},
    reader::{PageStyle, Reader},
    session::{self, Session},
    start,
    ui::{self, layer, meter::Meter, motion, prelude::*, scale, win32},
    updates::Updates,
};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Screen {
    Library,
    Reader,
    Stats,
    Settings,
}

/// The groups of the settings. Whoever leads there says which one is meant: `Kit::settings`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Topic {
    /// Themes.
    #[default]
    Look,
    Page,
    Reading,
    Clouds,
    Books,
    About,
}

impl Screen {
    fn context(self) -> &'static str {
        match self {
            Screen::Library => "Library",
            Screen::Reader => "Reader",
            Screen::Stats => "Stats",
            Screen::Settings => "Settings",
        }
    }
}

/// What every screen gets.
#[derive(Clone)]
pub struct Kit {
    pub app: Entity<Orbit>,
    pub model: Entity<Model>,
    pub reader: Entity<Reader>,
    pub pictures: Entity<Pictures>,
    /// Dropbox, Google Drive and the books folder.
    pub cloud: Entity<Cloud>,
    /// New versions of the program.
    pub updates: Entity<Updates>,
    /// The book that is chosen, the same on every screen; `look::Arranged` keeps it.
    pub chosen: Rc<Cell<usize>>,
    /// Words that the library shall look for when it is seen next.
    pub asked: Rc<RefCell<Option<SharedString>>>,
    /// The group of the settings that is shown, and the cloud that is meant there, when somebody has come for one.
    pub topic: Rc<Cell<Topic>>,
    pub wanted: Rc<Cell<Option<Kind>>>,
    /// The screen this kit belongs to.
    pub screen: Screen,
    /// Who has it gets the keys of the screen; `page` puts it into place.
    pub focus: FocusHandle,
}

impl Kit {
    /// The root element of a screen: fills the window and takes the keys. Every screen begins with it, adds its ground,
    /// its type and the actions it answers.
    pub fn page(&self) -> Stateful<Div> {
        div().id(self.screen.context()).key_context(self.screen.context()).track_focus(&self.focus).relative().size_full().overflow_hidden()
    }

    /// Shows another screen.
    pub fn go(&self, screen: Screen, window: &mut Window, cx: &mut App) {
        show(&self.app, screen, window, cx);
    }

    /// Shows a group of the settings. `back` leads to the screen where one was.
    pub fn settings(&self, topic: Topic, window: &mut Window, cx: &mut App) {
        self.topic.set(topic);
        self.go(Screen::Settings, window, cx);
    }

    /// The same for the clouds. `wanted`: the one that has to know who asks.
    pub fn clouds(&self, wanted: Option<Kind>, window: &mut Window, cx: &mut App) {
        self.wanted.set(wanted);
        self.settings(Topic::Clouds, window, cx);
    }

    /// From the settings to the screen where one was before.
    pub fn back(&self, window: &mut Window, cx: &mut App) {
        let before = self.app.read(cx).before;
        self.go(before, window, cx);
    }

    /// Whether this screen is the one before somebody's eyes. It is also drawn while it goes, and once to be ready.
    pub fn is_shown(&self, cx: &App) -> bool {
        self.app.read(cx).screen == self.screen
    }

    /// Opens a book, at a place or where it was left, and shows the reader. False for a book that has no text here: `fetch` brings it.
    pub fn read(&self, book: usize, at: Option<Place>, window: &mut Window, cx: &mut App) -> bool {
        if !self.model.read(cx).shelf().books.get(book).is_some_and(Book::here) {
            return false;
        }
        self.chosen.set(book);
        self.model.update(cx, |model, cx| model.open(book, cx));
        self.reader.update(cx, |reader, cx| reader.open(book, at, cx));
        self.go(Screen::Reader, window, cx);
        true
    }

    /// Brings a book here that lies in a cloud or in the books folder. `cloud` tells how it goes.
    pub fn fetch(&self, book: usize, cx: &mut App) {
        self.cloud.update(cx, |cloud, cx| cloud.fetch(book, cx));
    }

    /// Like `read`, and shows the contents of the book there.
    pub fn read_contents(&self, book: usize, window: &mut Window, cx: &mut App) -> bool {
        // An action finds its screen when that was drawn once.
        let read = self.read(book, None, window, cx);
        if read {
            window.on_next_frame(|window, _| window.on_next_frame(|window, cx| window.dispatch_action(Box::new(keys::ShowContents), cx)));
        }
        read
    }

    /// Shows the library with all books that have these words.
    pub fn find(&self, words: &SharedString, window: &mut Window, cx: &mut App) {
        self.asked.replace(Some(words.clone()));
        self.go(Screen::Library, window, cx);
    }

    /// The book that the statistics tell about: the chosen one as soon as something was read in it, otherwise the one that is being
    /// read.
    pub fn told_book(&self, cx: &App) -> usize {
        let (model, chosen) = (self.model.read(cx), self.chosen.get());
        if model.book_days(chosen).minutes > 0 { chosen } else { model.shelf().current }
    }

    /// Tells the reader how its pages shall be; in every `render` of the screen. The same style again costs nothing.
    pub fn set_style(&self, style: PageStyle, cx: &mut App) {
        self.reader.update(cx, |reader, cx| reader.set_style(style, cx));
    }

    /// Shows the invented books or the own ones. The invented ones are made when somebody wants to see them for the first time: that takes
    /// some seconds in the background.
    pub fn show_shelf(&self, example: bool, window: &mut Window, cx: &mut App) {
        let (model, app) = (self.model.read(cx), self.app.clone());
        if model.example() == example {
            return;
        }
        let folder = model.example_folder();
        if !example || folder.is_dir() {
            return Orbit::other_shelf(&app, window, cx);
        }
        if model.makes_example() {
            return;
        }
        let made = self.model.update(cx, |model, cx| model.make_example(cx));
        window
            .spawn(cx, async move |cx| {
                if made.await {
                    let _ = cx.update(|window, cx| Orbit::other_shelf(&app, window, cx));
                }
            })
            .detach();
    }

    /// Asks for files with the dialog of Windows and adds them.
    pub fn add(&self, window: &mut Window, cx: &mut App) {
        if play::playing() {
            if let Some(path) = play::answer() {
                bring(&self.app, &[path], window, cx).into_iter().for_each(Task::detach);
            }
            return;
        }
        let options = PathPromptOptions { files: true, directories: false, multiple: true, prompt: None };
        let (paths, app) = (cx.prompt_for_paths(options), self.app.clone());
        window
            .spawn(cx, async move |cx| {
                if let Ok(Ok(Some(paths))) = paths.await {
                    let _ = cx.update(|window, cx| bring(&app, &paths, window, cx).into_iter().for_each(Task::detach));
                }
            })
            .detach();
    }
}

/// How one screen gives way to the next: the old one stays as it is, its last picture is used again, and the new one comes over it, at first
/// nothing but its sky. So the old one is gone before anything of the new one is seen; what goes from one to the other itself is drawn over
/// both (`look::Passage`).
struct Change {
    from: Screen,
    share: Ease,
}

/// What the hand at the mouse and at the keys did last.
struct Hand {
    moved: Cell<Instant>,
    /// A button of the mouse is down.
    pressed: Cell<bool>,
    /// Files from a folder that are held above the window.
    files: RefCell<Vec<PathBuf>>,
}

/// Somebody is there. Whoever comes back after a while wants to see what the other devices have done meanwhile, and the light of the automatic
/// reading waits for one that has not touched anything for long.
fn felt(hand: &Hand, app: &Entity<Orbit>, cx: &mut App) {
    const REST: Duration = Duration::from_secs(1);
    const LONG: Duration = Duration::from_secs(20);
    let rested = since(hand.moved.replace(now()));
    if rested < REST {
        return;
    }
    let app = app.clone();
    // Not every movement, and not inside of what it leads to.
    cx.defer(move |cx| {
        let (reader, cloud) = (app.read(cx).reader.clone(), app.read(cx).cloud.clone());
        reader.update(cx, |reader, _| reader.touched());
        if rested >= LONG {
            cloud.update(cx, |cloud, cx| cloud.touched(cx));
        }
    });
}

/// The root of the window.
pub struct Orbit {
    model: Entity<Model>,
    reader: Entity<Reader>,
    pictures: Entity<Pictures>,
    cloud: Entity<Cloud>,
    updates: Entity<Updates>,
    chosen: Rc<Cell<usize>>,
    asked: Rc<RefCell<Option<SharedString>>>,
    topic: Rc<Cell<Topic>>,
    wanted: Rc<Cell<Option<Kind>>>,
    screen: Screen,
    /// Where one was before the settings.
    before: Screen,
    /// Every screen that was seen once stays alive and comes back as it was left.
    pages: HashMap<Screen, (AnyView, FocusHandle)>,
    change: Option<Change>,
    /// The screen one came from, and how much was still seen of the present one when somebody turned round and came back to it.
    came: Option<Screen>,
    returns: f32,
    focus: FocusHandle,
    pub meter: Meter,
    /// Writes down where the window stands, a moment after it was moved.
    keeping: Option<Task<()>>,
    settling: Option<Task<()>>,
    /// When the size changed last, and whether it does so again and again.
    resized: Instant,
    dragged: bool,
    /// Prepares the other screens, and the one that is drawn once under the present one, where nobody sees it.
    warm: Option<Task<()>>,
    warming: Option<Screen>,
    hand: Rc<Hand>,
    hovered: bool,
    subscriptions: Vec<Subscription>,
}

/// The window keeps its size for this long: now pictures are made for it.
const SETTLED: Duration = Duration::from_millis(160);

/// Shows a screen. A free function, because a screen may ask the program things while it is made.
pub fn show(app: &Entity<Orbit>, screen: Screen, window: &mut Window, cx: &mut App) {
    make(app, screen, window, cx);
    app.update(cx, |app, cx| app.turn(screen, window, cx));
}

/// What a screen gets.
fn kit(app: &Entity<Orbit>, screen: Screen, focus: FocusHandle, cx: &App) -> Kit {
    let known = app.read(cx);
    Kit {
        app: app.clone(),
        model: known.model.clone(),
        reader: known.reader.clone(),
        pictures: known.pictures.clone(),
        cloud: known.cloud.clone(),
        updates: known.updates.clone(),
        chosen: known.chosen.clone(),
        asked: known.asked.clone(),
        topic: known.topic.clone(),
        wanted: known.wanted.clone(),
        screen,
        focus,
    }
}

/// Puts files on the shelf; every answer is the index of a book. A real book does not belong among the invented ones, so the own shelf
/// comes back first. In a trial the invented shelf takes it, for films.
fn bring(app: &Entity<Orbit>, files: &[PathBuf], window: &mut Window, cx: &mut App) -> Vec<Task<Option<usize>>> {
    let model = app.read(cx).model.clone();
    if model.read(cx).example() && !start::is_trial() {
        Orbit::other_shelf(app, window, cx);
    }
    files.iter().map(|file| model.update(cx, |model, cx| model.bring(file, cx))).collect()
}

/// Files from outside: the command line, "Open with", a second start. The first of them is opened as soon as it is here.
pub fn receive(app: &Entity<Orbit>, files: &[PathBuf], window: &mut Window, cx: &mut App) {
    let mut coming = bring(app, files, window, cx).into_iter();
    let (Some(first), app) = (coming.next(), app.clone()) else { return };
    coming.for_each(Task::detach);
    window
        .spawn(cx, async move |cx| {
            if let Some(book) = first.await {
                let _ = cx.update(|window, cx| {
                    // Not before: another shelf may have come meanwhile, and with it another reader.
                    let (screen, focus) = (app.read(cx).screen, app.read(cx).focus.clone());
                    // A finished book begins anew, as everywhere.
                    let from = app.read(cx).model.read(cx).shelf().books.get(book).and_then(look::again);
                    kit(&app, screen, focus, cx).read(book, from, window, cx)
                });
            }
        })
        .detach();
}

/// Makes a screen without showing it.
pub fn make(app: &Entity<Orbit>, screen: Screen, window: &mut Window, cx: &mut App) {
    if app.read(cx).pages.contains_key(&screen) {
        return;
    }
    let focus = cx.focus_handle();
    let kit = kit(app, screen, focus.clone(), cx);
    // The screen of the reader has a book, also when somebody comes without choosing one; only an empty shelf has none.
    if screen == Screen::Reader && kit.reader.read(cx).book().is_none() {
        let current = kit.model.read(cx).shelf().current;
        kit.reader.update(cx, |reader, cx| reader.open(current, None, cx));
    }
    let view = look::screen(screen, kit, window, cx);
    app.update(cx, |app, _| app.pages.insert(screen, (view, focus)));
}

/// Draws the other screens once, under the present one, when nobody does anything: letters and covers are ready then, and the first
/// change of the screen is as smooth as the tenth.
pub fn warm(app: &Entity<Orbit>, cx: &mut App) {
    const REST: Duration = Duration::from_millis(500);
    let weak = app.downgrade();
    let Some(window) = cx.windows().first().copied() else { return };
    let task = cx.spawn(async move |cx| {
        for screen in [Screen::Reader, Screen::Stats, Screen::Library, Screen::Settings] {
            loop {
                rest(REST, cx).await;
                let Some(app) = weak.upgrade() else { return };
                let calm = app.read_with(cx, |app, _| {
                    since(app.hand.moved.get()) >= REST && app.change.is_none() && app.settling.is_none() && !layer::is_any_open()
                });
                if calm {
                    break;
                }
            }
            let drawn = window.update(cx, |_, window, cx| {
                let Some(app) = weak.upgrade() else { return };
                if app.read(cx).screen != screen {
                    make(&app, screen, window, cx);
                    app.update(cx, |app, cx| {
                        app.warming = Some(screen);
                        cx.notify();
                    });
                }
            });
            if drawn.is_err() {
                return;
            }
        }
    });
    app.update(cx, |app, _| app.warm = Some(task));
}

impl Orbit {
    /// The root of the window with its first screen. `tongue`: what this start has settled about the language, see `start::tongue`.
    pub fn open(
        model: Entity<Model>,
        screen: Screen,
        tongue: Option<prefs::Tongue>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        prefs::load(&model, cx);
        if tongue.is_some() {
            // It holds for the next starts too.
            prefs::change(cx, |prefs| prefs.language = tongue);
        }
        let (reader, current) = (link::reader(&model, cx), model.read(cx).shelf().current);
        let (pictures, cloud) = (cx.new(|cx| Pictures::new(&model, cx)), cx.new(|cx| Cloud::new(&model, cx)));
        let updates = cx.new(Updates::new);
        let app = cx.new(|cx| Self {
            model,
            reader,
            pictures,
            cloud,
            updates,
            chosen: Rc::new(Cell::new(current)),
            asked: Rc::default(),
            topic: Rc::default(),
            wanted: Rc::default(),
            screen,
            before: Screen::Library,
            pages: HashMap::new(),
            change: None,
            came: None,
            returns: 0.,
            focus: cx.focus_handle(),
            meter: Meter::default(),
            keeping: None,
            settling: None,
            resized: now(),
            dragged: false,
            warm: None,
            warming: None,
            hand: Rc::new(Hand { moved: Cell::new(now()), pressed: Cell::new(false), files: RefCell::default() }),
            hovered: false,
            subscriptions: Vec::new(),
        });
        app.update(cx, |app, cx| {
            app.subscriptions = vec![
                cx.observe_window_bounds(window, |app, window, cx| {
                    app.keep_soon(window, cx);
                    app.settle(window, cx);
                }),
                cx.observe_window_activation(window, |app, window, cx| {
                    heed_motion(cx);
                    app.tell_reader(window, cx);
                }),
                // Whoever had the keyboard is gone: the screen gets it.
                cx.on_focus_lost(window, |app, window, cx| app.focus_page(window, cx)),
                cx.observe_global_in::<Prefs>(window, |_, window, cx| {
                    ui::chrome::edge(window, look::edge());
                    if prefs::speak(prefs::prefs(cx).language) {
                        let app = cx.entity();
                        window.defer(cx, move |window, cx| Orbit::speak(&app, window, cx));
                    }
                }),
                // The example or the own books, or the library of the old program has come over: every index means another book.
                cx.subscribe_in(&app.model.clone(), window, |_, _, event: &model::Event, window, cx| {
                    if *event == model::Event::Swapped {
                        let app = cx.entity();
                        window.defer(cx, move |window, cx| Orbit::renew(&app, window, cx));
                    }
                }),
            ];
            heed_motion(cx);
        });
        let weak = app.downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            // What was read since the last page is told before the model writes everything down.
            if let Some(app) = weak.upgrade() {
                app.update(cx, |app, cx| app.keep(window, cx));
                let (reader, cloud) = (app.read(cx).reader.clone(), app.read(cx).cloud.clone());
                reader.update(cx, |reader, cx| reader.present(false, cx));
                // The window goes now. What the other devices do not know yet gets a few seconds, then the program ends.
                let goodbye = cloud.update(cx, |cloud, cx| cloud.goodbye(cx));
                cx.spawn(async move |cx| {
                    goodbye.await;
                    cx.update(|cx| cx.quit());
                })
                .detach();
            }
            true
        });
        ui::chrome::edge(window, look::edge());
        make(&app, screen, window, cx);
        app.update(cx, |app, cx| app.arrive(window, cx));
        app
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn model(&self) -> &Entity<Model> {
        &self.model
    }

    pub fn cloud(&self) -> &Entity<Cloud> {
        &self.cloud
    }

    pub fn updates(&self) -> &Entity<Updates> {
        &self.updates
    }

    /// The screen that gave way to the present one; none for the first one.
    pub fn leaves(&self) -> Option<Screen> {
        self.came
    }

    /// How much was still seen of the present screen when somebody came back to it, before it had gone.
    pub fn returns(&self) -> f32 {
        self.returns
    }

    /// Which shelf, which book, where in it: numbers only, for the log.
    pub fn place(&self, cx: &App) -> String {
        let (model, reader) = (self.model.read(cx), self.reader.read(cx));
        let (shelf, left) = (if model.example() { "example" } else { "mine" }, reader.left());
        let Some(book) = reader.book() else { return format!("shelf {shelf}, no open book") };
        let Place { chapter, offset } = left.place;
        format!("shelf {shelf}, book {book}, chapter {chapter} at {offset}, page {} of {}", left.page, left.pages)
    }

    /// What books and pictures take of the memory, for the log.
    pub fn weight(&self, cx: &App) -> String {
        let mb = |bytes: usize| bytes as f32 / 1_048_576.;
        let covers = self.pictures.read(cx).memory();
        let (pages, texts, pictures) = self.reader.read(cx).weight();
        let (covers, pages, texts, pictures) = (mb(covers), mb(pages), mb(texts), mb(pictures));
        format!("covers {covers:.1}, set pages {pages:.1}, texts {texts:.1}, pictures in the book {pictures:.1} MB")
    }

    /// No cover is missing that a screen asked for, and nobody still looks for its colours.
    pub fn ready(&self, cx: &App) -> bool {
        self.pictures.read(cx).ready() && look::palette::is_ready()
    }

    /// Nothing that shall be seen is still on its way: covers, spines, the page of the book.
    pub fn complete(&self, cx: &App) -> bool {
        self.ready(cx) && (self.screen != Screen::Reader || self.reader.read(cx).is_there())
    }

    fn focus_page(&self, window: &mut Window, cx: &mut App) {
        if let Some((_, focus)) = self.pages.get(&self.screen) {
            window.focus(focus, cx);
        }
    }

    fn turn(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.screen;
        if from == screen {
            return;
        }
        if screen == Screen::Settings {
            self.before = from;
        }
        // Nothing was seen yet of a screen that is left as long as it covers the one before: that one goes on going, or comes back.
        let before = self.change.take().filter(|change| change.share.at < 1.);
        self.returns = 0.;
        self.change = match before {
            Some(change) if change.from == screen => {
                self.returns = 1. - change.share.at;
                None
            }
            Some(change) => Some(change),
            None => {
                let mut share = Ease::new(0.).time(Duration::from_secs_f32(look::VEIL));
                share.to(1.);
                Some(Change { from, share })
            }
        };
        (self.came, self.screen) = (Some(from), screen);
        self.arrive(window, cx);
        cx.notify();
    }

    /// What a new screen needs: the keyboard, a reader that knows whether it is seen.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_page(window, cx);
        self.tell_reader(window, cx);
        self.keep_soon(window, cx);
    }

    /// The place of the window, the screen and the shelf are found again at the next start.
    fn keep(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(hwnd) = win32::hwnd(window) else { return };
        // Nobody wants to begin with the settings, and after a look at the invented books the next start begins with the own ones.
        let screen = match self.screen {
            _ if self.model.read(cx).is_visited() => Screen::Library,
            Screen::Settings => self.before,
            screen => screen,
        };
        self.model.update(cx, |model, _| {
            let known: Session = model.recall(session::KEY).unwrap_or_default();
            model.remember(session::KEY, &known.of(hwnd, screen));
        });
    }

    /// The same when the window has come to rest.
    fn keep_soon(&mut self, window: &Window, cx: &mut Context<Self>) {
        const RESTS: Duration = Duration::from_millis(300);
        self.keeping = Some(cx.spawn_in(window, async move |app, cx| {
            cx.background_executor().timer(RESTS).await;
            let _ = app.update_in(cx, |app, window, cx| app.keep(window, cx));
        }));
    }

    /// Reading counts only while the book is before somebody's eyes.
    pub fn tell_reader(&self, window: &Window, cx: &mut Context<Self>) {
        let (shown, active) = (self.screen == Screen::Reader, window.is_window_active() || play::playing());
        let (reader, cloud) = (self.reader.clone(), self.cloud.clone());
        // After this update: the reader may ask the program or the model. Its last seconds are counted before the exchange hears of it.
        cx.defer(move |cx| {
            reader.update(cx, |reader, cx| reader.present(shown && active, cx));
            cloud.update(cx, |cloud, cx| cloud.present(shown, active, cx));
        });
    }

    /// From the own books to the invented ones and back.
    fn other_shelf(app: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let (model, reader) = (app.read(cx).model.clone(), app.read(cx).reader.clone());
        // What was read until now belongs to a book of the old shelf.
        reader.update(cx, |reader, cx| reader.present(false, cx));
        // The rest follows when the model tells of it: `renew`.
        if !model.update(cx, |model, cx| model.other_shelf(cx)) {
            app.update(cx, |app, cx| app.tell_reader(window, cx));
        }
    }

    /// Other books are in the model now: every screen and the reader are made anew.
    fn renew(app: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let model = app.read(cx).model.clone();
        let (reader, current) = (link::reader(&model, cx), model.read(cx).shelf().current);
        let screen = app.update(cx, |app, _| {
            app.reader = reader;
            app.chosen.set(current);
            app.pages.clear();
            (app.change, app.came, app.before) = (None, None, Screen::Library);
            if app.screen == Screen::Reader { Screen::Library } else { app.screen }
        });
        make(app, screen, window, cx);
        app.update(cx, |app, cx| {
            app.screen = screen;
            app.arrive(window, cx);
            cx.notify();
        });
        warm(app, cx);
    }

    /// Another language is chosen. Words that were measured and hints of fields are made once, so every screen is made anew; the reader, the
    /// model and what the settings show stay, and the screen stands there at once.
    fn speak(app: &Entity<Self>, window: &mut Window, cx: &mut App) {
        ui::fonts::forget_widths();
        let screen = app.update(cx, |app, _| {
            app.pages.clear();
            (app.change, app.came, app.returns) = (None, None, 0.);
            app.screen
        });
        make(app, screen, window, cx);
        app.update(cx, |app, cx| {
            app.arrive(window, cx);
            cx.notify();
        });
        warm(app, cx);
    }

    fn fit_window(&self, window: &Window) {
        let size = window.viewport_size();
        let expanded = window.is_fullscreen() || window.is_maximized() || win32::hwnd(window).is_some_and(|hwnd| !win32::ordinary(hwnd));
        scale::follow(size.width.into(), size.height.into(), self.dragged, expanded, self.screen == Screen::Reader);
    }

    /// The size of the window changed. A moment after the last change everything is made exactly for it.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let size = window.viewport_size();
        // Moving the window and coming to the front are told in the same way.
        if ui::scale::fit(size.width.into(), size.height.into()).0 == picture_scale() && self.settling.is_none() {
            return;
        }
        // A single change, like maximising, is exact at once; the second in a row means that an edge is dragged.
        self.dragged = since(self.resized) < SETTLED;
        self.resized = now();
        self.settling = Some(cx.spawn_in(window, async move |app, cx| {
            rest(SETTLED, cx).await;
            let _ = app.update_in(cx, |app, window, cx| {
                (app.dragged, app.settling) = (false, None);
                app.fit_window(window);
                scale::settle();
                window.refresh();
                feel(window);
                let app = cx.entity();
                cx.defer(move |cx| warm(&app, cx));
            });
        }));
    }

    /// Windows tells when the mouse leaves the window, gpui keeps its last place: things would stay lit. Whoever is pulled
    /// out of the window with a pressed button is still held. While somebody plays the program its mouse is where the player put it.
    fn follow_mouse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hovered = window.is_window_hovered() || self.hand.pressed.get() || play::playing();
        if std::mem::replace(&mut self.hovered, hovered) && !hovered {
            window.defer(cx, |window, cx| {
                let position = point(gpui::px(-1e4), gpui::px(-1e4));
                window.dispatch_event(
                    PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::default() }),
                    cx,
                );
            });
        }
    }
}

/// Something else lies under the mouse now without a movement of it. gpui would light it up with the next one; here it is,
/// after the coming frame.
fn feel(window: &Window) {
    window.on_next_frame(|window, _| {
        window.on_next_frame(|window, cx| {
            let (position, modifiers) = (window.mouse_position(), window.modifiers());
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers }), cx);
        });
    });
}

/// Follows "Animation effects" in the settings of Windows, also when it changes while the program runs.
fn heed_motion(cx: &mut App) {
    let still = !win32::animations();
    motion::set_still(still);
    cx.set_reduce_motion(still);
}

impl Render for Orbit {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.meter.begin();
        self.fit_window(window);
        if self.settling.is_none() {
            scale::settle();
        }
        // For the shorthands of gpui that count in rem.
        window.set_rem_size(px(16.));
        self.follow_mouse(window, cx);

        let share = self.change.as_mut().map(|change| {
            ui::step(window, &mut [&mut change.share]);
            change.share.at
        });
        if share.is_some_and(|share| share >= 1.) {
            self.change = None;
            if !self.hand.pressed.get() {
                feel(window);
            }
        }
        let warming = self.warming.take();
        layer::begin(self.change.is_some() || warming.is_some());
        let warming = warming.filter(|_| self.change.is_none()).and_then(|page| self.pages.get(&page)).map(|page| page.0.clone());
        fn whole(view: AnyView) -> Div {
            div().absolute().top_0().left_0().size_full().child(view)
        }
        let old = self.change.as_ref().and_then(|change| self.pages.get(&change.from)).map(|page| {
            let mut style = StyleRefinement::default();
            (style.size.width, style.size.height) = (Some(relative(1.).into()), Some(relative(1.).into()));
            // Nothing in it changes any more: its last picture is used again.
            div().absolute().top_0().left_0().size_full().child(page.0.clone().cached(style))
        });
        let share = share.unwrap_or(1.);
        let new = self.pages.get(&self.screen).map(|page| {
            let page = whole(page.0.clone()).occlude();
            if share < 1. { page.opacity(share) } else { page }
        });

        let app = cx.entity();
        let to = |screen: Screen| {
            let app = app.clone();
            move |window: &mut Window, cx: &mut App| show(&app, screen, window, cx)
        };
        let (library, reader, stats, settings) = (to(Screen::Library), to(Screen::Reader), to(Screen::Stats), to(Screen::Settings));
        let back = to(if self.screen == Screen::Settings { self.before } else { Screen::Library });
        let (arrived, taker) = (to(Screen::Library), app.clone());
        let (hand, keys, held) = (self.hand.clone(), self.hand.clone(), self.hand.clone());
        let (typist, mouse) = (app.clone(), app.clone());
        let page = div()
            .id("orbit")
            .capture_key_down(move |_, _, cx| felt(&keys, &typist, cx))
            .key_context("Orbit")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(look::edge()))
            .on_action(move |_: &keys::ToLibrary, window, cx| library(window, cx))
            .on_action(move |_: &keys::ToReader, window, cx| reader(window, cx))
            .on_action(move |_: &keys::ToStats, window, cx| stats(window, cx))
            .on_action(move |_: &keys::ToSettings, window, cx| settings(window, cx))
            .on_action(|_: &keys::WholeScreen, window, _| window.toggle_fullscreen())
            .on_action(move |_: &keys::Back, window, cx| back(window, cx))
            // The button "back" at the side of a mouse does what Escape does.
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Back), |_, window, cx| {
                window.dispatch_action(Box::new(keys::Back), cx)
            })
            // `on_drop` hears nothing when a part of a page lies under the mouse; the whole window takes files.
            .on_drag_move(move |event: &DragMoveEvent<ExternalPaths>, _, cx| {
                held.files.replace(event.drag(cx).paths().to_vec());
            })
            // First of all listeners, so every layer knows which press it sees.
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        let (down, up) = (hand.clone(), hand.clone());
                        let presser = mouse.clone();
                        window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                layer::count_press();
                                down.pressed.set(true);
                                felt(&down, &presser, cx);
                            }
                        });
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                            if phase == DispatchPhase::Capture {
                                up.pressed.set(false);
                                if !window.is_window_hovered() {
                                    window.refresh();
                                }
                                let files = up.files.take();
                                if cx.has_active_drag() && !files.is_empty() {
                                    // The library tells what became of them.
                                    bring(&taker, &files, window, cx).into_iter().for_each(Task::detach);
                                    arrived(window, cx);
                                }
                            }
                        });
                        window.on_mouse_event(move |_: &MouseMoveEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                felt(&hand, &mouse, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            );
        let files = cx.has_active_drag().then(|| look::files(self.chosen.get()));
        // Over the layers of the page too.
        let files = files.map(|files| deferred(files.absolute().top_0().left_0().size_full()).with_priority(usize::MAX));
        self.answer_reader(page).children(warming.map(whole)).children(old).children(new).children(files).child(self.meter.end())
    }
}

impl Orbit {
    /// Keys of the reader that need nothing of a screen. One that answers one of them itself is asked first.
    fn answer_reader(&self, page: Stateful<Div>) -> Stateful<Div> {
        macro_rules! answer {
            ($page:expr, $($action:ident => |$reader:ident, $cx:ident| $does:expr),+ $(,)?) => {{
                let mut page = $page;
                $(
                    let reader = self.reader.clone();
                    page = page.on_action(move |_: &keys::$action, _, cx| reader.update(cx, |$reader, $cx| { $does; }));
                )+
                page
            }};
        }
        answer!(page,
            Next => |reader, cx| reader.next(cx),
            Previous => |reader, cx| reader.prev(cx),
            NextChapter => |reader, cx| reader.go_chapter(true, cx),
            PreviousChapter => |reader, cx| reader.go_chapter(false, cx),
            ChapterStart => |reader, cx| reader.go_edge(false, cx),
            ChapterEnd => |reader, cx| reader.go_edge(true, cx),
            Bookmark => |reader, cx| reader.toggle_mark(cx),
            Auto => |reader, cx| reader.toggle_auto(cx),
        )
    }
}
