#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod cloud_ui;
mod diagnose;
mod icon;
mod dropbox;
mod reading;
mod storage;
mod sync;
mod turn;
use books::Book;
// Book parsing, progress and the Moon+ bridge are shared with the Android app.
use orbit_core::{books, catalog, history, marks, moon, statistics};
pub use orbit_core::{Progress, Snapshot};
use eframe::egui::{self, Color32, RichText, Vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const GREEN: Color32 = Color32::from_rgb(47, 102, 82);
const INK: Color32 = Color32::from_rgb(41, 49, 44);
const MUTED: Color32 = Color32::from_rgb(100, 109, 101);
const PAPER: Color32 = Color32::from_rgb(248, 247, 242);

/// Whole percent for the cover badge; never shows 100% before the very end.
fn badge_percent(percent: f32) -> String {
    let p = percent.clamp(0., 1.) * 100.;
    let whole = if p >= 99.95 { 100 } else { (p.floor() as u32).min(99) };
    format!("{whole}%")
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    folder: String,
    /// Where books downloaded from a storage are kept; empty until chosen.
    books_dir: String,
    folder_enabled: bool,
    drive_enabled: bool,
    client_id: String,
    client_secret: String,
    post_enabled: bool,
    post_url: String,
    get_url: String,
    auto: bool,
    dropbox: dropbox::Config,
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Store {
    books: Vec<Book>,
    progress: BTreeMap<String, Progress>,
    settings: Settings,
    device: String,
    font: f32,
    dark: bool,
    dirty: bool,
    log: Vec<String>,
    last_published: String,
    last_published_at: u64,
    conflict_archive: Vec<Progress>,
    last_book: Option<String>,
    spread: bool,
    turn_style: turn::Style,
    reading_seconds: BTreeMap<String, f64>,
    reading_words: BTreeMap<String, usize>,
    peer_statistics: statistics::ByBook,
    /// Hours of reading of every device, this one included.
    #[serde(deserialize_with = "history::lenient")]
    reading_history: history::History,
    /// Bookmarks of every device, with the time each was set or taken away.
    #[serde(deserialize_with = "marks::lenient")]
    reading_marks: marks::Marks,
    #[serde(default)]
    moon_links: BTreeMap<String, moon::Link>,
    dropbox_names: BTreeMap<String, String>,
    generation: u64,
    hints: u32,
    /// What the reader changed in the descriptions of books, by book id.
    edits: BTreeMap<String, catalog::Edits>,
    /// Grouping, order and filter of the shelf.
    shelf: catalog::View,
    /// No look for new versions on GitHub at start.
    updates_off: bool,
    /// A version the reader chose not to hear about again.
    skipped_version: String,
    /// Unix seconds of the last check for a new version.
    last_update_check: u64,
}

/// Text fields of the information window while it is open.
#[derive(Default)]
struct InfoForm {
    title: String,
    author: String,
    series: String,
    index: String,
    tags: String,
    favorite: bool,
    category: String,
    rating: u8,
    error: Option<String>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            books: vec![books::sample()],
            progress: BTreeMap::new(),
            settings: Settings::default(),
            device: format!("desktop-{:x}", rand::random::<u64>()),
            font: 21.,
            dark: false,
            dirty: false,
            log: vec!["Локальное хранилище готово. Облако ещё не подключено.".into()],
            last_published: String::new(),
            last_published_at: 0,
            conflict_archive: vec![],
            last_book: None,
            spread: true,
            turn_style: turn::Style::default(),
            reading_seconds: BTreeMap::new(),
            reading_words: BTreeMap::new(),
            peer_statistics: BTreeMap::new(),
            reading_history: BTreeMap::new(),
            reading_marks: BTreeMap::new(),
            moon_links: BTreeMap::new(),
            dropbox_names: BTreeMap::new(),
            generation: 0,
            hints: 0,
            edits: BTreeMap::new(),
            shelf: catalog::View::default(),
            updates_off: false,
            skipped_version: String::new(),
            last_update_check: 0,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct ReadingState {
    device: String,
    generation: u64,
    progress: BTreeMap<String, Progress>,
    reading_seconds: BTreeMap<String, f64>,
    reading_words: BTreeMap<String, usize>,
    peer_statistics: statistics::ByBook,
    #[serde(default, deserialize_with = "history::lenient")]
    reading_history: history::History,
    #[serde(default, deserialize_with = "marks::lenient")]
    reading_marks: marks::Marks,
    conflict_archive: Vec<Progress>,
    #[serde(default)]
    moon_links: BTreeMap<String, moon::Link>,
    last_book: Option<String>,
    dirty: bool,
    last_published: String,
    last_published_at: u64,
    log: Vec<String>,
    spread: bool,
    turn_style: turn::Style,
}

impl ReadingState {
    fn capture(store: &Store) -> Self {
        Self {
            device: store.device.clone(), generation: store.generation,
            progress: store.progress.clone(), reading_seconds: store.reading_seconds.clone(),
            reading_words: store.reading_words.clone(), peer_statistics: store.peer_statistics.clone(),
            reading_history: store.reading_history.clone(),
            reading_marks: store.reading_marks.clone(),
            conflict_archive: store.conflict_archive.clone(),
            moon_links: store.moon_links.clone(),
            last_book: store.last_book.clone(), dirty: store.dirty,
            last_published: store.last_published.clone(), last_published_at: store.last_published_at,
            log: store.log.clone(), spread: store.spread, turn_style: store.turn_style,
        }
    }

    fn restore(self, store: &mut Store) {
        if self.generation == store.generation && self.device == store.device {
            store.progress = self.progress;
            store.reading_seconds = self.reading_seconds;
            store.reading_words = self.reading_words;
            store.peer_statistics = self.peer_statistics;
            store.reading_history = self.reading_history;
            store.reading_marks = self.reading_marks;
            store.conflict_archive = self.conflict_archive;
            store.moon_links = self.moon_links;
            store.last_book = self.last_book;
            store.dirty = self.dirty;
            store.last_published = self.last_published;
            store.last_published_at = self.last_published_at;
            store.log = self.log;
            store.spread = self.spread;
            store.turn_style = self.turn_style;
        }
    }
}
pub fn atomic<T: Serialize>(p: &Path, v: &T) -> Result<(), String> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    let temp = p.with_extension(format!("{}.tmp", rand::random::<u64>()));
    {
        use std::io::Write;
        let mut f = fs::File::create(&temp).map_err(|e| e.to_string())?;
        f.write_all(&bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    fs::rename(&temp, p).map_err(|e| e.to_string())
}
enum Message {
    Pulled(Result<sync::Channels, String>),
    Pushed(sync::Published, String, u64),
    Login(Result<String, String>),
    DropboxLogin(Result<(), String>),
    StorageListed(storage::Source, Result<Vec<dropbox::File>, String>),
    StorageDownloaded(storage::Source, Result<storage::Download, String>),
    StorageUploaded(Result<Vec<(String, String, Result<(), String>)>, String>),
    /// Title, series and cover (base64) of a book in Dropbox, by file name.
    StoragePeek(String, orbit_core::cloud::Peek, Option<String>),
    /// The newest release on GitHub when it is newer; true for a check asked by hand.
    Update(Result<Option<orbit_core::updates::Release>, String>, bool),
}

#[derive(Default)]
struct StorageDialog {
    source: Option<storage::Source>,
    files: Vec<dropbox::File>,
    selected: BTreeSet<String>,
    query: String,
    status: String,
    /// What the files are, read from Dropbox in the background.
    peeks: BTreeMap<String, (orbit_core::cloud::Peek, Option<String>)>,
}
struct App {
    store: Store,
    path: PathBuf,
    tab: usize,
    search: String,
    /// The information window being edited: title, author, series, number,
    /// tags, favourite, category, rating.
    info_form: InfoForm,
    selected: Option<usize>,
    status: String,
    busy: bool,
    tx: mpsc::Sender<Message>,
    rx: mpsc::Receiver<Message>,
    pending_push: bool,
    sync_settings: Option<Settings>,
    last_sync: Instant,
    last_dropbox_poll: Instant,
    dropbox_due: Option<Instant>,
    close_deadline: Option<Instant>,
    sync_epoch: u64,
    frames: u32,
    shot: Option<PathBuf>,
    shot_requested: bool,
    /// `--view dropbox`: the download window opens with the first frame.
    start_dropbox: bool,
    api_token: String,
    po: Option<String>,
    find: String,
    load_blocked: bool,
    auto_attempt: bool,
    remote_signature: Option<String>,
    dropbox_revision: Result<Option<String>, String>,
    moon_readable: bool,
    moon_target: Option<String>,
    moon_unreadable: BTreeMap<String, (String, u64)>,
    moon_refused: Option<(String, usize, usize)>,
    toast: Option<(String, Instant)>,
    wheel: Instant,
    settings_open: bool,
    dropbox_verifier: Option<(String, String)>,
    dropbox_code: String,
    storage: Option<StorageDialog>,
    add_dialog: bool,
    add_upload: bool,
    focus: bool,
    info: Option<usize>,
    delete: Option<usize>,
    delete_source: bool,
    textures: BTreeMap<String, Option<egui::TextureHandle>>,
    history: Vec<(usize, usize)>,
    transition: Option<turn::Transition>,
    pagination: turn::Pagination,
    resume_previous: bool,
    drag_start: Option<egui::Pos2>,
    drag_previous: Option<turn::Location>,
    eta_cache: Option<(String, usize, usize, usize, usize)>,
    tick: Instant,
    /// A newer version to tell about, and what the last check found.
    update: Option<orbit_core::updates::Release>,
    update_status: String,
    update_checking: bool,
    idle: Instant,
    last_stats_save: Instant,
    /// Reading time under a tenth of a second, not counted yet: frames are
    /// shorter than the precision of the history.
    reading_rest: f64,
    /// Reading time since the last page was turned, and the book it belongs to.
    page_time: (usize, f64),
    refresh: Option<(Book, String)>,
    text_revisions: BTreeMap<String, String>,
    chapter_offsets: BTreeMap<String, Vec<usize>>,
    book_words_after: BTreeMap<String, Vec<usize>>,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>, shot: Option<PathBuf>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        if let Ok(bytes) = fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
            fonts
                .font_data
                .insert("ui".into(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap()
                .insert(0, "ui".into());
        }
        if let Ok(bytes) = fs::read("C:\\Windows\\Fonts\\georgia.ttf") {
            fonts
                .font_data
                .insert("reading".into(), egui::FontData::from_owned(bytes).into());
            fonts.families.insert(
                egui::FontFamily::Name("reading".into()),
                vec!["reading".into(), "ui".into()],
            );
        }
        cc.egui_ctx.set_fonts(fonts);
        let path = data_file();
        let (mut store, status): (Store, String) = if path.exists() {
            match fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Store>(&b).ok())
            {
                Some(s) => (s, "Локально сохранено".into()),
                None => (
                    Store::default(),
                    "Хранилище повреждено: исходный файл сохранён, автозапись заблокирована".into(),
                ),
            }
        } else {
            (Store::default(), "Готово к чтению".into())
        };
        if let Ok(bytes) = fs::read(path.with_file_name("reading.json")) {
            if let Ok(reading) = serde_json::from_slice::<ReadingState>(&bytes) {
                reading.restore(&mut store);
            }
        }
        let load_blocked = status.starts_with("Хранилище повреждено");
        let recorded: Vec<_> = store.books.iter().map(|b| (b.source.clone(), b.parser)).collect();
        if let Some(folder) = path.parent() {
            repair_sources(&mut store, &folder.join("books"));
        }
        let upgraded = if load_blocked { vec![] } else { upgrade_library(&mut store) };
        let filled = if load_blocked || shot.is_some() { 0 } else { fill_meta(&mut store) };
        let changed = filled > 0
            || recorded != store.books.iter().map(|b| (b.source.clone(), b.parser)).collect::<Vec<_>>();
        for note in upgraded.iter().rev() {
            store.log.insert(0, format!("{} · {note}", now()));
        }
        let (tx, rx) = mpsc::channel();
        // Old imports retained their text but used generic chapter labels.
        // Recover labels without changing a single progress coordinate.
        for book in &mut store.books {
            for chapter in &mut book.chapters {
                if chapter.title.starts_with("Глава ") || chapter.title.starts_with("Часть ")
                {
                    if let Some(first) = chapter.text.lines().find(|s| !s.trim().is_empty()) {
                        let first = first.trim().trim_start_matches('#').trim();
                        if first.chars().count() <= 140 && !first.is_empty() {
                            chapter.title = first.into();
                        }
                    }
                }
            }
        }
        let initial_view = std::env::args()
            .skip_while(|a| a != "--view")
            .nth(1)
            .unwrap_or_default();
        let tab = match initial_view.as_str() {
            "reader" => 1,
            "sync" => 2,
            "settings" => 3,
            _ => 0,
        };
        let selected = store
            .last_book
            .as_ref()
            .and_then(|id| store.books.iter().position(|b| &b.id == id));
        let mut selected = if tab == 1 && selected.is_none() && !store.books.is_empty() {
            Some(0)
        } else {
            selected
        };
        if shot.is_some() {
            // A visual check must never publish progress or mutate the person's library.
            store.settings.auto = false;
            if std::env::args().any(|a|a=="--light") {store.dark=false;}
            if let Some(path) = std::env::args()
                .skip_while(|a| a != "--preview-book")
                .nth(1)
            {
                if let Ok(book) = books::import(Path::new(&path)) {
                    store.books.push(book);
                    selected = Some(store.books.len() - 1);
                }
            }
        }
        let dropbox_due = (store.settings.dropbox.enabled && shot.is_none())
            .then(|| Instant::now() + Duration::from_secs(1));
        let text_revisions: BTreeMap<String, String> = store
            .books
            .iter()
            .map(|b| (b.id.clone(), text_revision(b)))
            .collect();
        for (id, revision) in &text_revisions {
            if let Some(p) = store.progress.get_mut(id) {
                if p.text_revision.is_none() {
                    p.text_revision = Some(revision.clone());
                }
            }
        }
        let mut app = Self {
            store,
            path,
            tab,
            info_form: InfoForm::default(),
            search: String::new(),
            selected,
            status,
            busy: false,
            tx,
            rx,
            pending_push: false,
            sync_settings: None,
            last_sync: Instant::now(),
            last_dropbox_poll: Instant::now(),
            dropbox_due,
            close_deadline: None,
            sync_epoch: 0,
            frames: 0,
            shot,
            shot_requested: false,
            start_dropbox: initial_view == "dropbox",
            api_token: sync::api_token(),
            po: None,
            find: String::new(),
            load_blocked,
            auto_attempt: false,
            remote_signature: None,
            dropbox_revision: Ok(None),
            moon_readable: false,
            moon_target: None,
            moon_unreadable: BTreeMap::new(),
            moon_refused: None,
            toast: None,
            wheel: Instant::now(),
            settings_open: false,
            dropbox_verifier: None,
            dropbox_code: String::new(),
            storage: None,
            add_dialog: false,
            add_upload: false,
            focus: (tab == 1 || std::env::args().any(|a| a == "--focus"))
                && !std::env::args().any(|a| a == "--panels"),
            info: None,
            delete: None,
            delete_source: false,
            textures: BTreeMap::new(),
            history: vec![],
            transition: None,
            pagination: turn::Pagination::default(),
            resume_previous: false,
            drag_start: None,
            drag_previous: None,
            eta_cache: None,
            tick: Instant::now(),
            update: None,
            update_status: String::new(),
            update_checking: false,
            idle: Instant::now(),
            last_stats_save: Instant::now(),
            reading_rest: 0.,
            page_time: (0, 0.),
            refresh: None,
            text_revisions,
            chapter_offsets: BTreeMap::new(),
            book_words_after: BTreeMap::new(),
        };
        if changed {
            app.save();
            app.save_reading();
        }
        if app.shot.is_none() && !app.store.updates_off && now().saturating_sub(app.store.last_update_check) > 12 * 3600 {
            app.check_update(false);
        }
        if let Some(note) = upgraded.first() {
            app.status = note.clone();
        }
        app
    }
    fn save(&mut self) {
        if self.load_blocked || self.shot.is_some() {
            return;
        }
        if self.path.exists() {
            let _ = fs::copy(&self.path, self.path.with_extension("backup.json"));
        }
        let generation = self.store.generation;
        self.store.generation = generation.saturating_add(1);
        if let Err(e) = atomic(&self.path, &self.store) {
            self.store.generation = generation;
            self.status = format!("Не удалось сохранить: {e}");
        }
    }
    fn save_reading(&mut self) {
        if self.load_blocked || self.shot.is_some() {
            return;
        }
        if !self.path.is_file() {
            self.save();
            return;
        }
        let path = self.path.with_file_name("reading.json");
        if let Err(e) = atomic(&path, &ReadingState::capture(&self.store)) {
            self.status = format!("Не удалось сохранить позицию: {e}");
        }
    }
    fn cloud_log(&mut self, logs: Vec<String>) {
        for line in logs {
            self.status = if line == "OK: Dropbox" {
                "Прогресс сохранён в Dropbox".into()
            } else {
                line.clone()
            };
            if self.tab == 1 && line.starts_with("Moon+ Reader ·") {
                self.show_toast(line.clone());
            }
            // Routine lines repeat after every page turn: keep one, with the latest time.
            let suffix = format!(" · {line}");
            if let Some(same) = self.store.log.iter().take(6).position(|old| old.ends_with(&suffix)) {
                self.store.log.remove(same);
            }
            self.store.log.insert(0, format!("{}{suffix}", now()));
        }
        self.store.log.truncate(100);
        self.save_reading();
    }
    fn show_toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }
    fn dropbox_saved(&self) -> bool {
        self.store.settings.dropbox.enabled
            && self.store.log.iter().any(|line| line.ends_with(" · OK: Dropbox"))
    }
    fn schedule_dropbox(&mut self, delay: Duration) {
        if self.store.settings.dropbox.enabled && self.shot.is_none() && !self.load_blocked {
            self.dropbox_due = Some(Instant::now() + delay);
        }
    }
    fn default_books_dir(&self) -> PathBuf {
        self.path
            .parent()
            .and_then(Path::parent)
            .unwrap_or_else(|| Path::new("."))
            .join("Books")
    }
    /// Folder for books downloaded from a storage.
    pub(crate) fn books_dir(&self) -> PathBuf {
        let chosen = self.store.settings.books_dir.trim();
        if chosen.is_empty() {
            self.default_books_dir()
        } else {
            PathBuf::from(chosen)
        }
    }
    /// Remembers the chosen folder and moves books the app downloaded earlier
    /// (kept in its data folder under technical names) into it.
    fn set_books_dir(&mut self, dir: PathBuf) {
        if let Err(e) = fs::create_dir_all(&dir) {
            self.status = format!("Папка книг недоступна: {e}");
            return;
        }
        self.store.settings.books_dir = dir.to_string_lossy().into();
        for book in &mut self.store.books {
            let Some(source) = book.source.clone().map(PathBuf::from) else {
                continue;
            };
            let technical = source
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|folder| folder.to_string_lossy() == book.id);
            let Some(name) = book.filename.clone().filter(|n| technical && dropbox::filename(n)) else {
                continue;
            };
            let target = dir.join(name);
            let size = fs::metadata(&source).map(|m| m.len()).ok();
            if target.exists() || size.is_none() || fs::copy(&source, &target).ok() != size {
                continue;
            }
            book.source = Some(target.canonicalize().unwrap_or(target).to_string_lossy().into_owned());
            let _ = fs::remove_file(&source);
            if let Some(folder) = source.parent() {
                let _ = fs::remove_dir(folder);
            }
        }
        self.save();
        self.status = format!("Книги хранятся в папке {}", dir.display());
    }
    fn books_folder_dialog(&mut self, ctx: &egui::Context) {
        if !self.store.settings.books_dir.is_empty() || self.shot.is_some() || self.load_blocked {
            return;
        }
        let default = self.default_books_dir();
        let mut chosen = None;
        egui::Window::new("Где хранить книги?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("В эту папку сохраняются книги, скачанные из Dropbox.");
                ui.label("Сменить её можно позже в настройках.");
                ui.add_space(6.);
                ui.monospace(default.display().to_string());
                ui.add_space(10.);
                ui.horizontal(|ui| {
                    if ui.button("Оставить эту папку").clicked() {
                        chosen = Some(default.clone());
                    }
                    if ui.button("Выбрать другую…").clicked() {
                        chosen = rfd::FileDialog::new().pick_folder();
                    }
                });
            });
        if let Some(dir) = chosen {
            self.set_books_dir(dir);
        }
    }
    fn archive(&mut self, old: Progress) {
        orbit_core::progress::archive(&mut self.store.conflict_archive, old);
    }
    fn log(&mut self, s: String) {
        self.status = s.clone();
        self.store.log.insert(0, format!("{} · {s}", now()));
        self.store.log.truncate(100);
        self.save();
    }
    fn snapshot(&self) -> Snapshot {
        let mut snapshot = orbit_core::progress::snapshot(
            &self.store.device,
            &self.store.progress,
            &self.store.reading_seconds,
            &self.store.reading_words,
            &self.store.peer_statistics,
            &self.store.reading_history,
            &self.store.reading_marks,
        );
        // Edits made before they were timestamped stay on this computer.
        snapshot.edits = self
            .store
            .edits
            .iter()
            .filter(|(_, e)| e.updated_at > 0)
            .map(|(id, e)| (id.clone(), e.clone()))
            .collect();
        snapshot
    }
    fn local_reading_stats(&self, book_id: &str) -> statistics::Counters {
        statistics::Counters {
            seconds: self.store.reading_seconds.get(book_id).copied().unwrap_or_default(),
            words: self.store.reading_words.get(book_id).copied().unwrap_or_default(),
        }
    }
    fn reading_stats(&self, book_id: &str) -> statistics::Counters {
        let mut total = self.local_reading_stats(book_id);
        if let Some(devices) = self.store.peer_statistics.get(book_id) {
            for &other in devices.values() {
                total.add(other);
            }
        }
        total
    }
    fn progress(&mut self, i: usize) -> &mut Progress {
        let b = &self.store.books[i];
        let id = b.id.clone();
        let title = b.title.clone();
        let device = self.store.device.clone();
        let revision = self
            .text_revisions
            .entry(id.clone())
            .or_insert_with(|| text_revision(b))
            .clone();
        if self
            .store
            .progress
            .get(&id)
            .is_some_and(|p| p.text_revision.as_ref() != Some(&revision))
        {
            if let Some(old) = self.store.progress.remove(&id) {
                self.store.conflict_archive.push(old);
            }
            self.status="Разбивка полученной позиции не совпадает с книгой; позиция архивирована, книга открыта с начала".into();
        }
        self.store
            .progress
            .entry(id.clone())
            .or_insert_with(|| Progress {
                book_id: id,
                title,
                chapter: 0,
                offset: 0,
                percent: 0.,
                // Merely opening a book is not reading it: whatever another device
                // knows about it is newer. The first page turned sets the time.
                updated_at: 0,
                device,
                bookmarks: vec![],
                moon_raw: None,
                text_revision: Some(revision),
                timed: true,
            })
    }
    /// Sets a bookmark, or takes it away. It tells its own time and is no reading: a
    /// place that was read elsewhere since must not lose to it.
    fn mark(&mut self, i: usize, place: marks::Place, on: bool) {
        let record = self.progress(i).clone();
        let known = &mut self.store.reading_marks;
        // Listed here before bookmarks had times of their own.
        marks::learn(known, &record.book_id, record.text(), &record.bookmarks);
        marks::set(known, &record.book_id, record.text(), place, on, now());
        let list = marks::list(known, &record.book_id, record.text());
        self.progress(i).bookmarks = list;
        self.changed();
    }
    fn touch(&mut self, i: usize) {
        let device = self.store.device.clone();
        let b = &self.store.books[i];
        let id = b.id.clone();
        let offsets = self.chapter_offsets.entry(id.clone()).or_insert_with(|| chapter_offsets(b));
        let total = offsets.last().copied().unwrap_or(0);
        let p = &self.store.progress[&id];
        let before = offsets.get(p.chapter).copied().unwrap_or(total);
        let percent = (before + p.offset) as f32 / total.max(1) as f32;
        let p = self.store.progress.get_mut(&id).unwrap();
        p.percent = percent.clamp(0., 1.);
        // Later than the place it replaces, also when that comes from a device
        // whose clock runs ahead: an equal time would not win there.
        p.updated_at = now().max(p.updated_at + 1);
        p.timed = true;
        p.device = device;
        p.moon_raw = None;
        p.text_revision = self.text_revisions.get(&id).cloned();
        self.changed();
    }
    /// There is something to send to the other devices.
    fn changed(&mut self) {
        self.store.dirty = true;
        self.sync_epoch = self.sync_epoch.wrapping_add(1);
        self.schedule_dropbox(Duration::from_millis(1400));
        self.save_reading();
    }
    fn open(&mut self, i: usize) {
        self.history.clear();
        self.transition = None;
        self.resume_previous = false;
        self.drag_start = None;
        self.progress(i);
        self.store.last_book = Some(self.store.books[i].id.clone());
        self.selected = Some(i);
        self.tab = 1;
        self.focus = true;
        self.moon_unreadable.clear();
        self.moon_refused = None;
        if self.store.hints < 3 {
            self.store.hints += 1;
            self.show_toast("Края страницы, стрелки или колесо мыши — листать. Щелчок по центру или Esc — меню.");
        }
        self.schedule_dropbox(Duration::ZERO);
        self.save_reading();
    }
    fn refresh_moves_position(&self, book: &Book, revision: &str) -> bool {
        self.text_revisions.get(&book.id).map(String::as_str) != Some(revision)
            && self.store.progress.get(&book.id).is_some_and(|p| {
                p.chapter != 0 || p.offset != 0 || !p.bookmarks.is_empty() || p.moon_raw.is_some()
            })
    }
    fn replace_import(&mut self, i: usize, book: Book, revision: String) {
        let id = book.id.clone();
        let title = book.title.clone();
        let moved = self.refresh_moves_position(&book, &revision);
        let changed = self.text_revisions.get(&id) != Some(&revision);
        if moved {
            if let Some(p) = self.store.progress.remove(&id) {
                self.store.conflict_archive.push(p);
            }
        } else if changed {
            if let Some(p) = self.store.progress.get_mut(&id) {
                p.text_revision = Some(revision.clone());
            }
        }
        self.chapter_offsets.remove(&id);
        self.book_words_after.remove(&id);
        self.store.books[i] = book;
        self.pagination = turn::Pagination::default();
        if self.selected == Some(i) {
            self.history.clear();
            self.eta_cache = None;
        }
        self.text_revisions.insert(id, revision);
        if moved {
            // Begun anew with the new text; a place another device has in it is better.
            self.progress(i);
        }
        self.log(format!("Книга обновлена: {title}"));
    }
    fn add_import(&mut self, book: Book) {
        let Some(i) = self.store.books.iter().position(|old| old.id == book.id) else {
            let title = book.title.clone();
            self.text_revisions.insert(book.id.clone(), text_revision(&book));
            self.store.books.push(book);
            self.log(format!("Добавлена: {title}"));
            return;
        };
        let old = &self.store.books[i];
        let restores_art = (book.cover.is_some() && book.cover != old.cover)
            || book.chapters.iter().map(|c| c.images.len()).sum::<usize>()
                > old.chapters.iter().map(|c| c.images.len()).sum::<usize>();
        if restores_art || old.source.as_deref().is_none_or(|p| !Path::new(p).is_file()) {
            let revision = text_revision(&book);
            if self.refresh_moves_position(&book, &revision) {
                let old = &mut self.store.books[i];
                if book.cover.is_some() {
                    old.cover = book.cover;
                }
                if old.source.as_deref().is_none_or(|p| !Path::new(p).is_file()) {
                    old.source = book.source;
                    old.filename = book.filename;
                }
                self.log("Для обновления страниц откройте «О книге» и выберите «Прочитать исходный файл заново»".into());
            } else {
                self.replace_import(i, book, revision);
            }
        } else {
            self.log(format!("Уже в библиотеке: {}", book.title));
        }
    }
    fn import(&mut self, upload: bool) {
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("Книги", &["epub", "fb2", "txt", "md"])
            .pick_files() else { return; };
        self.add_dialog = false;
        let mut cloud = Vec::new();
        for path in paths {
            match books::import(&path) {
                Ok(book) => {
                    if upload {
                        if let Some(request) = self.upload_request(&book) {
                            cloud.push(request);
                        }
                    }
                    self.add_import(book);
                }
                Err(e) => self.log(format!("Не удалось открыть книгу: {e}")),
            }
        }
        if !cloud.is_empty() {
            self.upload_books(cloud);
        }
    }
    fn book_filename(book: &Book) -> Option<&str> {
        book.filename.as_deref().or_else(|| {
            Path::new(book.source.as_ref()?).file_name()?.to_str()
        })
    }
    fn upload_request(&self, book: &Book) -> Option<storage::Upload> {
        Some(storage::Upload {
            id: book.id.clone(),
            name: Self::book_filename(book)?.into(),
            source: PathBuf::from(book.source.as_ref()?),
        })
    }
    fn moon_names(&self) -> BTreeMap<String, moon::BookVersion> {
        let mut names = BTreeMap::new();
        let mut ambiguous = BTreeSet::new();
        for book in &self.store.books {
            let name = self.store.dropbox_names.get(&book.id).map(String::as_str)
                .or_else(|| Self::book_filename(book));
            if let Some(name) = name {
                let name = name.to_lowercase();
                let revision = self.text_revisions.get(&book.id).cloned().unwrap_or_else(|| text_revision(book));
                let spacing = self.store.moon_links.get(&book.id).map(|link| link.spacing);
                if names.insert(name.clone(), moon::BookVersion::new(book, revision, spacing)).is_some() {
                    ambiguous.insert(name);
                }
            }
        }
        names.retain(|name, _| !ambiguous.contains(name));
        names
    }
    fn merge(&mut self, mut snap: Snapshot) {
        // Series, tags and the rest of the descriptions: the later edit wins.
        let edits = std::mem::take(&mut snap.edits);
        if !orbit_core::catalog::merge_edits(&mut self.store.edits, &edits).is_empty() {
            self.save();
        }
        // The rule itself is shared with the Android app.
        let replaced = orbit_core::progress::Local {
            device: &self.store.device,
            progress: &mut self.store.progress,
            seconds: &mut self.store.reading_seconds,
            words: &mut self.store.reading_words,
            peers: &mut self.store.peer_statistics,
            history: &mut self.store.reading_history,
            marks: &mut self.store.reading_marks,
            archive: &mut self.store.conflict_archive,
        }
        .merge(&self.text_revisions, snap);
        if self.selected.is_some_and(|i| replaced.contains(&self.store.books[i].id)) {
            self.history.clear();
            self.transition = None;
        }
        self.save_reading();
    }
    fn start_sync(&mut self) {
        self.begin_sync(false);
    }
    fn begin_sync(&mut self, dropbox_only: bool) {
        if self.busy {
            return;
        }
        let mut s = self.store.settings.clone();
        if dropbox_only {
            s.folder_enabled = false;
            s.drive_enabled = false;
            s.post_enabled = false;
        }
        if !s.folder_enabled && !s.drive_enabled && !s.post_enabled && !s.dropbox.enabled {
            self.status = "Сначала подключите хранилище или свой API в настройках".into();
            self.last_sync = Instant::now();
            return;
        }
        self.auto_attempt = false;
        let tx = self.tx.clone();
        self.busy = true;
        self.status = "Проверяем удалённые позиции…".into();
        if !dropbox_only {
            self.last_sync = Instant::now();
        }
        self.dropbox_due = None;
        self.sync_settings = Some(s.clone());
        let names = self.moon_names();
        let seen = self.moon_seen();
        if s.dropbox.enabled {
            self.last_dropbox_poll = Instant::now();
        }
        std::thread::spawn(move || {
            let _ = tx.send(Message::Pulled(sync::read_channels(&s, &names, &seen)));
        });
    }
    fn push(&mut self) {
        let s = self.sync_settings.take().unwrap_or_else(|| self.store.settings.clone());
        let snap = self.snapshot();
        let moon = if s.dropbox.enabled && self.moon_readable {
            self.moon_write_request()
        } else {
            None
        };
        let signature = books::digest(&serde_json::to_vec(&(&snap, &s)).unwrap());
        if moon.is_none() && self.auto_attempt
            && signature == self.store.last_published
            && now().saturating_sub(self.store.last_published_at) < 300
        {
            self.pending_push = false;
            self.status = self.moon_status().unwrap_or("Изменений нет. Удалённые позиции проверены.").into();
            return;
        }
        let epoch = self.sync_epoch;
        let tx = self.tx.clone();
        self.busy = true;
        self.pending_push = false;
        self.dropbox_due = None;
        self.status = "Отправляем прогресс…".into();
        let expected_remote = self.remote_signature.clone();
        let dropbox_revision = std::mem::replace(&mut self.dropbox_revision, Ok(None));
        std::thread::spawn(move || {
            let published = sync::publish_channels(&s, &snap, expected_remote.as_deref(), dropbox_revision, moon);
            let _ = tx.send(Message::Pushed(published, signature, epoch));
        });
    }
    /// Looks for a newer release on GitHub in the background.
    fn check_update(&mut self, manual: bool) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let found = orbit_core::updates::check(env!("CARGO_PKG_VERSION"));
            let _ = tx.send(Message::Update(found, manual));
        });
    }

    /// "Есть новая версия" in the side panel: open GitHub, later, or skip it.
    fn update_notice(&mut self, ui: &mut egui::Ui) {
        let Some(release) = self.update.clone() else {
            return;
        };
        egui::Frame::new()
            .fill(if self.store.dark { Color32::from_rgb(38, 64, 54) } else { Color32::from_rgb(226, 238, 231) })
            .corner_radius(10.)
            .inner_margin(10.)
            .show(ui, |ui| {
                ui.set_max_width(174.);
                ui.label(RichText::new(format!("Доступна версия {}", release.version)).strong());
                ui.label(RichText::new(format!("Сейчас {}", env!("CARGO_PKG_VERSION"))).size(12.).color(MUTED));
                ui.add_space(6.);
                if ui.button("Открыть GitHub").clicked() {
                    let _ = webbrowser::open(&release.url);
                    self.update = None;
                }
                ui.horizontal(|ui| {
                    if ui.small_button("Позже").clicked() {
                        self.update = None;
                    }
                    if ui.small_button("Пропустить").on_hover_text("Не напоминать об этой версии").clicked() {
                        self.store.skipped_version = release.version.clone();
                        self.update = None;
                        self.save();
                    }
                });
            });
        ui.add_space(12.);
    }

    fn messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            let was_busy = self.busy;
            self.busy = false;
            match msg {
                Message::Pulled(Ok(data)) => {
                    self.remote_signature = data.regular_error.is_none()
                        .then(|| books::digest(&serde_json::to_vec(&data.regular).unwrap()));
                    self.dropbox_revision = data.metadata_error.map_or(Ok(data.dropbox_revision), Err);
                    self.moon_readable = data.moon_error.is_none();
                    for snap in data.regular {
                        self.merge(snap)
                    }
                    if let Some(mut snap) = data.dropbox {
                        // The rule of the Android app: the progress file moves a book,
                        // unless Moon+ Reader itself was read later.
                        if self.store.settings.dropbox.moon {
                            let told = moon::Link::told(&data.moon);
                            moon::Link::sift(&mut snap.progress, &told, &self.store.moon_links, &self.store.progress);
                        }
                        self.merge(snap);
                    }
                    self.apply_moon(data.moon);
                    if let Some(error) = data.moon_error {
                        self.cloud_log(vec![format!("Moon+ Reader · {error}")]);
                    }
                    self.pending_push = true;
                }
                Message::Pulled(Err(e)) => {
                    self.sync_settings = None;
                    self.schedule_dropbox(Duration::from_secs(25));
                    self.cloud_log(vec![format!("Синхронизация остановлена, очередь сохранена: {e}")]);
                }
                Message::Pushed(mut published, signature, epoch) => {
                    if !published.log.is_empty() && published.log.iter().all(|s| s.starts_with("OK:")) {
                        self.store.dirty = self.sync_epoch != epoch;
                        self.store.last_published = signature;
                        self.store.last_published_at = now();
                    } else {
                        self.schedule_dropbox(Duration::from_secs(25));
                    }
                    if let Some(written) = published.moon.take() {
                        match written.result {
                            // Not a book Moon+ Reader knows: asked again from another page,
                            // and until then the progress file alone decides about it.
                            Ok(moon::Offered::Nobody) => {
                                self.store.moon_links.remove(&written.book_id);
                                self.moon_refused = Some((written.book_id, written.chapter, written.offset));
                            }
                            Ok(moon::Offered::Saved { revision, modified }) => {
                                self.moon_refused = None;
                                self.store.moon_links.insert(written.book_id, moon::Link {
                                    revision,
                                    chapter: written.chapter,
                                    offset: written.offset,
                                    spacing: written.spacing,
                                    modified,
                                    by_orbit: true,
                                    agreed: Some(written.read_at),
                                    writer: self.store.device.clone(),
                                });
                                published.log.push("Позиция отправлена в Moon+ Reader".into());
                            }
                            Ok(moon::Offered::Refused(e)) => {
                                // Retried after the next page turn or a manual sync, not in a loop.
                                self.moon_refused = Some((written.book_id, written.chapter, written.offset));
                                self.schedule_dropbox(Duration::from_secs(20));
                                published.log.push(format!("Moon+ Reader · {e}"));
                            }
                            // It passes: the same page is offered again, or Moon+ Reader
                            // would open an older one and send that back here.
                            Err(e) => {
                                self.schedule_dropbox(Duration::from_secs(60));
                                published.log.push(format!("Moon+ Reader · {e}"));
                            }
                        }
                    }
                    self.cloud_log(published.log);
                }
                Message::Login(r) => match r {
                    Ok(s) => {
                        self.store.settings.drive_enabled = true;
                        self.log(s)
                    }
                    Err(e) => self.log(format!("Google: {e}")),
                },
                Message::DropboxLogin(result) => match result {
                    Ok(()) => {
                        self.store.settings.dropbox.enabled = true;
                        self.log("Dropbox подключён".into());
                        self.schedule_dropbox(Duration::from_millis(100));
                    }
                    Err(e) => self.log(e),
                },
                Message::StorageListed(source, result) => {
                    if let Some(dialog) = self.storage.as_mut().filter(|d| d.source == Some(source)) {
                        match result {
                            Ok(files) => {
                                dialog.files = files;
                                dialog.status = if dialog.files.is_empty() {
                                    "В хранилище нет поддерживаемых книг".into()
                                } else { String::new() };
                                if source == storage::Source::Dropbox {
                                    let files = dialog.files.clone();
                                    self.peek_storage(files);
                                }
                            }
                            Err(e) => dialog.status = e,
                        }
                    }
                }
                Message::Update(result, manual) => {
                    // A look at GitHub is not a sync round: nothing waits on it.
                    self.busy = was_busy;
                    self.update_checking = false;
                    let time = clock_text();
                    match result {
                        Ok(found) => {
                            self.store.last_update_check = now();
                            self.update_status = match &found {
                                Some(release) => format!("Доступна версия {} ({time})", release.version),
                                None => format!("Установлена последняя версия ({time})"),
                            };
                            self.update = found.filter(|r| manual || r.version != self.store.skipped_version);
                            self.save();
                        }
                        Err(error) => self.update_status = format!("Не удалось проверить: {error} ({time})"),
                    }
                }
                Message::StoragePeek(name, peek, cover) => {
                    // Not a network round of its own: the list stays usable.
                    self.busy = was_busy;
                    if let Some(dialog) = self.storage.as_mut() {
                        dialog.peeks.insert(name, (peek, cover));
                    }
                }
                Message::StorageDownloaded(source, result) => match result {
                    Ok(data) => {
                        if !data.books.is_empty() {
                            self.storage = None;
                        }
                        for book in data.books {
                            if source == storage::Source::Dropbox {
                                if let Some(name) = &book.filename {
                                    self.store.dropbox_names.insert(book.id.clone(), name.clone());
                                }
                            }
                            self.add_import(book);
                        }
                        self.apply_moon(data.positions);
                        for error in data.errors {
                            self.log(error);
                        }
                        if let Some(dialog) = &mut self.storage {
                            dialog.status = self.status.clone();
                        }
                    }
                    Err(e) => {
                        if let Some(dialog) = &mut self.storage {
                            dialog.status = e.clone();
                        }
                        self.log(e);
                    }
                },
                Message::StorageUploaded(result) => match result {
                    Ok(results) => {
                        for (id, name, outcome) in results {
                            match outcome {
                                Ok(()) => {
                                    self.store.dropbox_names.insert(id, name.clone());
                                    self.log(format!("Сохранена в Dropbox: {name}"));
                                }
                                Err(e) => self.log(format!("Не удалось сохранить «{name}»: {e}")),
                            }
                        }
                    }
                    Err(e) => self.log(e),
                },
            }
        }
        if self.pending_push && !self.busy {
            self.push();
        }
    }
    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("navigation")
            .exact_width(222.)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(if self.store.dark {
                        Color32::from_rgb(28, 36, 31)
                    } else {
                        Color32::from_rgb(234, 238, 229)
                    })
                    .inner_margin(24.),
            )
            .show(ctx, |ui| {
                ui.add_space(12.);
                ui.label(
                    RichText::new("ORBIT")
                        .size(26.)
                        .strong()
                        .color(if self.store.dark {
                            Color32::WHITE
                        } else {
                            GREEN
                        }),
                );
                ui.label(RichText::new("МЕСТО ДЛЯ ЧТЕНИЯ").size(10.).color(MUTED));
                ui.add_space(50.);
                for (i, text) in ["Библиотека", "Читать", "Синхронизация", "Настройки"]
                    .iter()
                    .enumerate()
                {
                    let selected = self.tab == i;
                    let b = egui::Button::new(RichText::new(*text).size(16.).color(if selected {
                        Color32::WHITE
                    } else if self.store.dark {
                        Color32::LIGHT_GRAY
                    } else {
                        INK
                    }))
                    .fill(if selected {
                        GREEN
                    } else {
                        Color32::TRANSPARENT
                    })
                    .min_size(Vec2::new(174., 44.));
                    if ui.add(b).clicked() {
                        if let Some(book) = self.selected.filter(|_| i == 1 && self.tab != 1) {
                            self.open(book);
                        } else {
                            self.tab = i;
                        }
                    }
                    ui.add_space(8.);
                }
                ui.add_space(30.);
                self.update_notice(ui);
                ui.separator();
                ui.add_space(15.);
                ui.label(RichText::new("ВАША БИБЛИОТЕКА").size(10.).color(MUTED));
                ui.add_space(10.);
                ui.label(plural(self.store.books.len(), ["книга на полке", "книги на полке", "книг на полке"]));
                let n = self
                    .store
                    .progress
                    .values()
                    .map(|p| p.bookmarks.len())
                    .sum::<usize>();
                ui.label(plural(n, ["закладка", "закладки", "закладок"]));
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(
                        RichText::new("Ваши книги. Ваше облако.")
                            .size(12.)
                            .color(MUTED),
                    );
                    ui.add_space(8.);
                    ui.label(if self.store.dirty {
                        "● Есть неотправленные изменения"
                    } else {
                        if self.dropbox_saved() {
                            if self.moon_status() == Some(cloud_ui::MOON_IN_SYNC) {
                                "● Совпадает с Moon+ Reader"
                            } else {
                                "● Метаданные в Dropbox"
                            }
                        } else {
                            "● Прогресс хранится локально"
                        }
                    });
                });
            });
    }
    fn library(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Ваша библиотека").size(32.).strong());
                ui.label(
                    RichText::new("Хорошая история всегда рядом.")
                        .color(MUTED)
                        .size(15.),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("+  Добавить книгу").color(Color32::WHITE))
                            .fill(GREEN)
                            .min_size(Vec2::new(164., 42.)),
                    )
                    .clicked()
                {
                    self.add_dialog = true;
                    self.add_upload = false;
                }
                if ui.button("Скачать из хранилища").clicked() {
                    self.storage = Some(StorageDialog::default());
                }
            });
        });
        ui.add_space(26.);
        let recent = self
            .selected
            .unwrap_or(0)
            .min(self.store.books.len().saturating_sub(1));
        if !self.store.books.is_empty() {
            egui::Frame::new()
                .fill(if self.store.dark {
                    Color32::from_rgb(38, 51, 44)
                } else {
                    Color32::from_rgb(229, 235, 223)
                })
                .corner_radius(8.)
                .inner_margin(24.)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let cover = self.cover(ui, recent, Vec2::new(92., 126.));
                        self.book_context_menu(&cover, recent);
                        ui.add_space(20.);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("ПРОДОЛЖИТЬ ЧТЕНИЕ")
                                    .size(10.)
                                    .color(GREEN)
                                    .strong(),
                            );
                            ui.add_space(10.);
                            let shown = self.shelf_card(recent);
                            ui.label(RichText::new(&shown.title).size(24.));
                            ui.label(RichText::new(&shown.author).color(MUTED));
                            ui.add_space(14.);
                            let p = self
                                .store
                                .progress
                                .get(&self.store.books[recent].id)
                                .map(|p| p.percent)
                                .unwrap_or(0.);
                            ui.add(
                                egui::ProgressBar::new(p)
                                    .desired_width(250.)
                                    .fill(GREEN)
                                    .text(format!("{:.0}% прочитано", p * 100.)),
                            );
                            ui.add_space(12.);
                            if ui.button("Открыть книгу  →").clicked() {
                                self.open(recent);
                            }
                        });
                    });
                });
        }
        ui.add_space(26.);
        let mut view = self.store.shelf.clone();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("shelf-group")
                .selected_text(RichText::new(view.group.label()).size(15.).strong())
                .width(170.)
                .show_ui(ui, |ui| {
                    for group in catalog::Group::ALL {
                        ui.selectable_value(&mut view.group, group, group.label());
                    }
                });
            egui::ComboBox::from_id_salt("shelf-sort")
                .selected_text(view.sort.label())
                .width(200.)
                .show_ui(ui, |ui| {
                    for sort in catalog::Sort::ALL {
                        ui.selectable_value(&mut view.sort, sort, sort.label());
                    }
                });
            ui.add_space(8.);
            ui.checkbox(&mut view.unread, "Непрочитанные");
            ui.checkbox(&mut view.reading, "Читаемые");
            ui.checkbox(&mut view.finished, "Прочитанные");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Название, автор, серия, тег…")
                        .desired_width(240.),
                );
            });
        });
        if view != self.store.shelf {
            self.store.shelf = view;
            self.save();
        }
        ui.add_space(18.);
        let cards: Vec<catalog::Card> = (0..self.store.books.len()).map(|i| self.shelf_card(i)).collect();
        let mut view = self.store.shelf.clone();
        view.query = self.search.clone();
        let sections = catalog::arrange(&cards, &view);
        let index: BTreeMap<&str, usize> = self
            .store
            .books
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.as_str(), i))
            .collect();
        let sections: Vec<(String, Vec<usize>)> = sections
            .into_iter()
            .map(|s| (s.title, s.ids.iter().filter_map(|id| index.get(id.as_str()).copied()).collect()))
            .collect();
        if sections.iter().all(|(_, books)| books.is_empty()) {
            ui.label(if self.store.books.is_empty() {
                "Книг пока нет. Добавьте файл."
            } else if self.store.shelf.group == catalog::Group::Favorites {
                "В избранном пока ничего нет. Отметьте книгу в окне «О книге»."
            } else {
                "Ни одна книга не подходит. Измените поиск или фильтр."
            });
        }
        let in_series = self.store.shelf.group == catalog::Group::Series;
        egui::ScrollArea::vertical().show(ui, |ui| {
            let cols = ((ui.available_width() + 20.) / 180.).floor().max(1.) as usize;
            for (title, books) in &sections {
                if !title.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(title).size(20.).strong());
                        ui.label(RichText::new(books.len().to_string()).size(14.).color(MUTED));
                    });
                    ui.separator();
                    ui.add_space(10.);
                }
                for row in books.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        for &i in row {
                            ui.vertical(|ui| {
                                ui.set_width(160.);
                                self.book_tile(ui, i, &cards[i], in_series);
                            });
                            ui.add_space(20.);
                        }
                    });
                    ui.add_space(24.);
                }
            }
        });
    }
    /// The book as the shelf shows it: the reader's edits over the file.
    fn shelf_card(&self, i: usize) -> catalog::Card {
        let b = &self.store.books[i];
        let mut card = catalog::Card::new(
            &b.id,
            &b.title,
            &b.author,
            &b.format,
            b.meta.as_ref().unwrap_or(&catalog::FileMeta::default()),
            self.store.edits.get(&b.id).unwrap_or(&catalog::Edits::default()),
        );
        // The library keeps books in the order they were added.
        card.added = i as u64;
        if let Some(p) = self.store.progress.get(&b.id) {
            card.read_at = p.updated_at;
            card.percent = p.percent;
            card.started = p.chapter != 0 || p.offset != 0;
        }
        card
    }
    fn book_tile(&mut self, ui: &mut egui::Ui, i: usize, card: &catalog::Card, in_series: bool) {
        let cover = self.cover(ui, i, Vec2::new(148., 190.));
        self.book_context_menu(&cover, i);
        if cover.clicked() {
            self.open(i);
        }
        ui.horizontal(|ui| {
            if ui.button("О книге").clicked() {
                self.open_info(i);
            }
            if ui.button("Удалить").clicked() {
                self.delete = Some(i);
                self.delete_source = false;
            }
        });
        ui.add_space(10.);
        let title = ui.add(
            egui::Label::new(RichText::new(&card.title).size(16.).strong())
                .wrap()
                .sense(egui::Sense::click()),
        );
        self.book_context_menu(&title, i);
        if title.clicked() {
            self.open(i);
        }
        let second = match (&card.series, card.series_index) {
            (Some(_), Some(n)) if in_series => format!("№ {} · {}", catalog::index_text(n), card.author),
            (Some(series), Some(n)) => format!("{series} · {}", catalog::index_text(n)),
            (Some(series), None) if !in_series => series.clone(),
            _ => card.author.clone(),
        };
        ui.label(RichText::new(second).size(12.).color(MUTED));
        let marks = format!(
            "{}{}",
            if card.favorite { "♥ " } else { "" },
            "★".repeat(card.rating as usize)
        );
        ui.label(
            RichText::new(format!(
                "{}  ·  {:.0}%{}",
                card.format,
                card.percent * 100.,
                if marks.is_empty() { String::new() } else { format!("  ·  {marks}") }
            ))
            .size(10.)
            .color(MUTED),
        );
    }
    fn cover(&mut self, ui: &mut egui::Ui, i: usize, size: Vec2) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        if let Some(data) = &self.store.books[i].cover {
            if let Some(t) = reading::texture(ui.ctx(), &mut self.textures, data) {
                let scale = (size.x / t.size_vec2().x).min(size.y / t.size_vec2().y);
                let r = egui::Rect::from_center_size(rect.center(), t.size_vec2() * scale);
                ui.painter().image(
                    t.id(),
                    r,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    Color32::WHITE,
                );
                self.progress_badge(ui, i, r);
                return response.on_hover_text("Открыть книгу");
            }
        }
        let colors = [
            Color32::from_rgb(64, 91, 75),
            Color32::from_rgb(151, 108, 75),
            Color32::from_rgb(76, 93, 110),
            Color32::from_rgb(129, 97, 100),
        ];
        let color = colors[i % colors.len()];
        let p = ui.painter();
        p.rect_filled(rect, 4., color);
        p.rect_filled(
            egui::Rect::from_min_size(rect.min + Vec2::new(6., 0.), Vec2::new(2., size.y)),
            0.,
            Color32::from_white_alpha(30),
        );
        p.circle_stroke(
            rect.center() + Vec2::new(size.x * 0.2, size.y * 0.13),
            size.x * 0.35,
            egui::Stroke::new(1.0_f32, Color32::from_white_alpha(65)),
        );
        p.line_segment(
            [
                rect.min + Vec2::new(18., size.y * 0.7),
                rect.min + Vec2::new(size.x - 16., size.y * 0.45),
            ],
            egui::Stroke::new(1.0_f32, Color32::from_white_alpha(80)),
        );
        let title = &self.store.books[i].title;
        let words = title
            .split_whitespace()
            .take(5)
            .collect::<Vec<_>>()
            .join("\n");
        p.text(
            rect.min + Vec2::new(18., 22.),
            egui::Align2::LEFT_TOP,
            words,
            egui::FontId::proportional(size.x / 9.),
            Color32::from_rgb(245, 239, 218),
        );
        p.text(
            rect.left_bottom() + Vec2::new(16., -16.),
            egui::Align2::LEFT_BOTTOM,
            "ЛИЧНАЯ КОЛЛЕКЦИЯ",
            egui::FontId::proportional((size.x / 17.).max(6.)),
            Color32::from_white_alpha(190),
        );
        self.progress_badge(ui, i, rect);
        response.on_hover_text("Открыть книгу")
    }
    /// Moon+ style reading badge: a translucent circle with the percent read in the
    /// bottom-right corner of the cover. Books never opened get no badge.
    fn progress_badge(&self, ui: &egui::Ui, i: usize, cover: egui::Rect) {
        let Some(p) = self.store.progress.get(&self.store.books[i].id) else {
            return;
        };
        let d = (cover.width() * 0.25).clamp(22., 42.);
        let center = cover.right_bottom() - Vec2::splat(d * 0.5 + d * 0.18);
        let painter = ui.painter();
        painter.circle(
            center,
            d * 0.5,
            Color32::from_black_alpha(130),
            egui::Stroke::new(1.0_f32, Color32::from_white_alpha(170)),
        );
        let text = badge_percent(p.percent);
        let size = if text.len() > 3 { d * 0.3 } else { d * 0.36 };
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(size),
            Color32::from_white_alpha(235),
        );
    }
    fn reader(&mut self, ui: &mut egui::Ui) {
        let muted=if self.store.dark {Color32::from_rgb(158,170,160)} else {MUTED};
        let Some(i) = self.selected else {
            ui.heading("Выберите книгу в библиотеке");
            if ui.button("Открыть библиотеку").clicked() {
                self.tab = 0;
            }
            return;
        };
        let p = self.progress(i).clone();
        let b = &self.store.books[i];
        let ch = p.chapter.min(b.chapters.len() - 1);
        let chapter_positions = self.chapter_offsets.entry(b.id.clone()).or_insert_with(|| chapter_offsets(b));
        let chapter_len = chapter_positions[ch + 1] - chapter_positions[ch];
        let start = p.offset.min(chapter_len);
        let chapters: Vec<String> = b.chapters.iter().map(|c| c.title.clone()).collect();
        let toc = if b.toc.is_empty() {
            b.chapters
                .iter()
                .enumerate()
                .map(|(chapter, c)| books::TocEntry {
                    title: c.title.clone(),
                    chapter,
                    offset: 0,
                })
                .collect::<Vec<_>>()
        } else {
            b.toc.clone()
        };
        let mut jump: Option<(usize, usize)> = None;
        if !self.focus {
            let mut add_bookmark = false;
            let mut drop_bookmark = None;
            let mut search = false;
            ui.horizontal(|ui| {
                if ui.button("← Библиотека").clicked() {
                    self.tab = 0;
                }
                let current = toc
                    .iter()
                    .filter(|t| t.chapter == ch && t.offset <= start)
                    .last()
                    .map(|t| t.title.as_str())
                    .unwrap_or(&chapters[ch]);
                egui::ComboBox::from_id_salt("chapters")
                    .width(260.)
                    .height(440.)
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for t in &toc {
                            if ui
                                .selectable_label(t.chapter == ch && t.title == current, &t.title)
                                .clicked()
                            {
                                jump = Some((t.chapter, t.offset));
                            }
                        }
                    });
                ui.menu_button(format!("Закладки · {}", p.bookmarks.len()), |ui| {
                    ui.set_min_width(340.);
                    if ui.button("+ Добавить эту страницу").clicked() {
                        add_bookmark = true;
                        ui.close_menu();
                    }
                    if !p.bookmarks.is_empty() {
                        ui.separator();
                    }
                    egui::ScrollArea::vertical().max_height(360.).show(ui, |ui| {
                        for (n, &(c, o)) in p.bookmarks.iter().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.small_button("×").on_hover_text("Удалить закладку").clicked() {
                                    drop_bookmark = Some(n);
                                }
                                let name = chapters.get(c).map_or("Глава недоступна", String::as_str);
                                let snippet: String = self.store.books[i].chapters.get(c)
                                    .map(|chapter| chapter.text.chars().skip(o).take(34)
                                        .map(|x| if x == '\n' { ' ' } else { x }).collect())
                                    .unwrap_or_default();
                                if ui.button(format!("{name} · «{}…»", snippet.trim())).clicked() {
                                    jump = Some((c, o));
                                    ui.close_menu();
                                }
                            });
                        }
                    });
                });
                ui.menu_button("Вид", |ui| {
                    ui.set_min_width(250.);
                    ui.label("Размер текста");
                    ui.add(egui::Slider::new(&mut self.store.font, 16.0..=30.0).step_by(1.));
                    ui.checkbox(&mut self.store.dark, "Тёмная тема");
                    if ui.button("Во весь экран · F11").clicked() {
                        let full = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
                        ui.close_menu();
                    }
                    ui.separator();
                    let before = (self.store.spread, self.store.turn_style);
                    ui.radio_value(&mut self.store.spread, false, "Одна страница");
                    ui.radio_value(&mut self.store.spread, true, "Разворот из двух страниц");
                    ui.separator();
                    ui.label("Перелистывание");
                    for style in turn::Style::OPTIONS {
                        ui.radio_value(&mut self.store.turn_style, style, style.label());
                    }
                    if before != (self.store.spread, self.store.turn_style) {
                        self.history.clear();
                        self.transition = None;
                        self.save_reading();
                    }
                });
                if ui.button("О книге").clicked() {
                    self.open_info(i);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("Скрыть меню")
                        .on_hover_text("Esc или щелчок по центру страницы")
                        .clicked()
                    {
                        self.focus = true;
                    }
                    search |= ui.button("Найти").clicked();
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.find)
                            .hint_text("Поиск в книге")
                            .desired_width(170.),
                    );
                    search |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
            });
            ui.add_space(4.);
            if search && !self.find.trim().is_empty() {
                let q = self.find.trim().to_lowercase();
                for (n, c) in self.store.books[i].chapters.iter().enumerate().skip(ch) {
                    let from = if n == ch { start + 1 } else { 0 };
                    let lowered = c.text.chars().skip(from).collect::<String>().to_lowercase();
                    if let Some(idx) = lowered.find(&q) {
                        jump = Some((n, from + lowered[..idx].chars().count()));
                        break;
                    }
                }
                if jump.is_none() {
                    self.show_toast("Дальше в книге совпадений нет");
                }
            }
            if add_bookmark {
                self.mark(i, (ch, start), true);
                self.show_toast("Закладка добавлена");
            }
            if let Some(n) = drop_bookmark {
                if let Some(place) = self.progress(i).bookmarks.get(n).copied() {
                    self.mark(i, place, false);
                }
            }
        }
        if let Some((c, o)) = jump {
            self.history.clear();
            self.transition = None;
            let p = self.progress(i);
            p.chapter = c;
            p.offset = o;
            self.touch(i);
            ui.ctx().request_repaint();
            return;
        }
        let book_stats = self.reading_stats(&self.store.books[i].id);
        let ids: BTreeSet<_> = self.store.reading_seconds.keys()
            .chain(self.store.reading_words.keys())
            .chain(self.store.peer_statistics.keys()).collect();
        let mut all_stats = statistics::Counters::default();
        for id in ids {
            all_stats.add(self.reading_stats(id));
        }
        let estimate = statistics::reading_speed(
            book_stats.seconds, book_stats.words, all_stats.seconds, all_stats.words, false,
        );
        let speed = estimate.words_per_minute;
        let book = &self.store.books[i];
        let (chapter_left, book_left) = match &self.eta_cache {
            Some((id, chapter, offset, chapter_words, book_words))
                if id == &book.id && *chapter == ch && *offset == start => (*chapter_words, *book_words),
            _ => {
                let segment_end = toc.iter().filter(|t| t.chapter == ch && t.offset > start)
                    .map(|t| t.offset).min().unwrap_or(chapter_len).min(chapter_len);
                let chapter_words = book.chapters[ch].text.chars().skip(start).take(segment_end - start).collect::<String>()
                    .split_whitespace().filter(|s| *s != "\u{fffc}").count();
                let suffix = self.book_words_after.entry(book.id.clone()).or_insert_with(|| {
                    let mut remaining = vec![0; book.chapters.len() + 1];
                    for (i, chapter) in book.chapters.iter().enumerate().rev() {
                        remaining[i] = remaining[i + 1] + reading::words(&chapter.text);
                    }
                    remaining
                });
                let book_words = reading::remaining_words(&book.chapters[ch], start) + suffix[ch + 1];
                self.eta_cache = Some((book.id.clone(), ch, start, chapter_words, book_words));
                (chapter_words, book_words)
            }
        };
        let mut prev = std::mem::take(&mut self.resume_previous);
        let mut next = false;
        let (keys_prev, keys_next) = ui.ctx().input(|i| {
            use egui::Key;
            if i.modifiers.any() {
                return (false, false);
            }
            (
                i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::PageUp),
                i.key_pressed(Key::ArrowRight)
                    || i.key_pressed(Key::ArrowDown)
                    || i.key_pressed(Key::PageDown)
                    || i.key_pressed(Key::Space),
            )
        });
        if !ui.ctx().wants_keyboard_input() {
            prev |= keys_prev;
            next |= keys_next;
        }
        let style = self.store.turn_style;
        let height = (ui.available_height() - 29.).max(100.);
        let (area, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        // Page edges turn the page, the middle shows or hides the menu.
        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                let x = (pos.x - area.left()) / area.width();
                if x < 0.25 {
                    prev = true;
                } else if x > 0.75 {
                    next = true;
                } else if !response.double_clicked() {
                    self.focus = !self.focus;
                }
            }
        }
        let wheel = ui.input(|i| i.raw_scroll_delta.y);
        if wheel != 0. && response.hovered() && self.wheel.elapsed() > Duration::from_millis(220) {
            self.wheel = Instant::now();
            prev |= wheel > 0.;
            next |= wheel < 0.;
        }
        let (pressed, released_at, pointer, held) = ui.input(|input| {
            let mut pressed = None;
            let mut released = None;
            for event in &input.events {
                if let egui::Event::PointerButton {pos, button: egui::PointerButton::Primary, pressed: down, ..} = event {
                    if *down { pressed = Some(*pos); } else { released = Some(*pos); }
                }
            }
            (pressed, released, input.pointer.interact_pos(), input.pointer.primary_down())
        });
        if let Some(pos) = pressed {
            self.drag_start = Some(pos).filter(|pos| {
                area.contains(*pos) && ui.ctx().layer_id_at(*pos) == Some(ui.layer_id())
            });
            self.drag_previous = None;
        }
        let released = released_at.is_some();
        let drag = self.drag_start.zip(released_at.or(pointer))
            .filter(|_| released || held)
            .map(|(origin, pos)| pos - origin)
            .filter(|d| d.length_sq() > 36.);
        if released || !held {
            self.drag_start = None;
        }
        if let Some(delta) = drag {
            self.transition = None;
            prev = released && delta.x > 0. && turn::drag_turns(delta.x, delta.y, area.width());
            next = released && delta.x < 0. && turn::drag_turns(delta.x, delta.y, area.width());
        }
        let family = egui::FontFamily::Name("reading".into());
        let font = egui::FontId::new(
            self.store.font,
            if ui.fonts(|f| f.families().contains(&family)) { family } else { egui::FontFamily::Proportional },
        );
        let painter = ui.painter().with_clip_rect(area);
        if !self.store.spread {
            painter.rect_filled(area, 4., if self.store.dark {
                Color32::from_rgb(31, 37, 33)
            } else { Color32::from_rgb(255, 253, 246) });
        }
        let position = (ch, start);
        let spread = turn::Spread {
            area,
            columns: if self.store.spread { 2 } else { 1 },
            font,
            ink: ui.visuals().text_color(),
            muted,
            book: &self.store.books[i],
            toc: &toc,
        };
        let completed = ch + 1 == chapters.len() && start == chapter_len;
        let from = if completed {
            next = false;
            spread.previous(ui, &mut self.pagination, position, &mut self.textures).unwrap_or(position)
        } else {
            position
        };
        let horizontal_drag = drag.filter(|d| d.x.abs() > d.y.abs() && (!completed || d.x > 0.));
        let finishes_book = |location: turn::Location| {
            ch + 1 == chapters.len() && location == (ch, chapter_len)
        };
        if !prev && !next && horizontal_drag.is_none()
            && !self.transition.is_some_and(|t| t.progress().is_some())
        {
            spread.index(ui, &mut self.pagination, from, &mut self.textures);
        }
        let mut move_to = None;
        let mut consumed_end = start;
        let mut preview = None;
        if next || prev || horizontal_drag.is_some() {
            let forward = horizontal_drag.map_or(next, |d| d.x < 0.);
            let to = if forward {
                consumed_end = spread.draw(ui, &mut self.pagination, from, &mut self.textures, None, 0., 1.);
                if consumed_end == chapter_len && ch + 1 < chapters.len() {
                    (ch + 1, 0)
                } else {
                    (ch, consumed_end)
                }
            } else {
                let target = self.history.last().copied()
                    .or_else(|| horizontal_drag.and(self.drag_previous))
                    .or_else(|| spread.previous(ui, &mut self.pagination, from, &mut self.textures));
                self.drag_previous = target;
                if target.is_none() && prev {
                    self.resume_previous = true;
                    ui.ctx().request_repaint();
                }
                target.unwrap_or(from)
            };
            if to != from {
                let initial = horizontal_drag.map_or(0., |d| turn::drag_progress(d.x, area.width()));
                let accepted = prev || next;
                if horizontal_drag.is_some() && !released {
                    preview = Some((to, forward, initial));
                } else if style != turn::Style::Off && !finishes_book(to) {
                    self.transition = Some(turn::Transition::new(from, to, forward, initial, accepted));
                }
                if accepted {
                    move_to = Some((to, forward));
                }
            }
        }
        let transition = self.transition.filter(|t| t.from == from || t.to == from);
        let frame = transition.and_then(|t| t.progress().map(|p| (t.from, t.to, t.forward, p)));
        if frame.is_none() {
            self.transition = None;
        }
        let visual = preview.map(|(to, forward, p)| (from, to, forward, p)).or(frame);
        if let Some((old, new, forward, p)) = visual.filter(|_| style != turn::Style::Off) {
            spread.animate(ui, &mut self.pagination, &mut self.textures, style, old, new, forward, p);
            ui.ctx().request_repaint();
        } else {
            spread.draw(ui, &mut self.pagination, from, &mut self.textures, Some(&painter), 0., 1.);
        }
        let (footer, footer_response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 20.),
            egui::Sense::hover(),
        );
        let speed_source = match estimate.source {
            statistics::SpeedSource::Book => "по этой книге",
            statistics::SpeedSource::Global => "по всем книгам",
            statistics::SpeedSource::Default => "оценка",
        };
        let moon = self.moon_status();
        let sync_note = match moon {
            None => "",
            Some(cloud_ui::MOON_IN_SYNC) => "  ·  Moon+: синхронизировано",
            Some(status) if status.contains("ожидает") => "  ·  Moon+: отправка…",
            Some(_) => "  ·  Moon+: не синхронизировано",
        };
        footer_response.on_hover_text(format!(
            "Скорость чтения: {speed} слов/мин ({speed_source}){}",
            moon.map(|s| format!("\n{s}")).unwrap_or_default()
        ));
        ui.painter().text(
            footer.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:.1}%{sync_note}", p.percent * 100.),
            egui::FontId::proportional(12.),
            muted,
        );
        if let Some((text, shown)) = &self.toast {
            let left = 4.5 - shown.elapsed().as_secs_f32();
            if left > 0. {
                let fade = left.min(0.4) / 0.4;
                let painter = ui.ctx().layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("reader-toast"),
                ));
                let galley = painter.layout(
                    text.clone(),
                    egui::FontId::proportional(14.),
                    Color32::WHITE.gamma_multiply(fade),
                    (area.width() - 120.).max(200.),
                );
                let rect = egui::Rect::from_center_size(
                    egui::pos2(area.center().x, area.bottom() - 46.),
                    galley.size() + Vec2::new(32., 18.),
                );
                painter.rect_filled(rect, 8., Color32::from_rgb(34, 62, 51).gamma_multiply(0.96 * fade));
                painter.galley(rect.min + Vec2::new(16., 9.), galley, Color32::WHITE);
                ui.ctx().request_repaint_after(Duration::from_millis(60));
            } else {
                self.toast = None;
            }
        }
        let time = |words| match statistics::remaining_minutes(words, speed) {
            None => "—".into(),
            Some(0) if words > 0 => "< 1 мин".into(),
            Some(m) if m >= 60 => format!("{} ч {} мин", m / 60, m % 60),
            Some(m) => format!("{m} мин"),
        };
        ui.painter().text(
            egui::pos2(footer.left() + 24., footer.center().y),
            egui::Align2::LEFT_CENTER,
            format!("До конца главы  {}", time(chapter_left)),
            egui::FontId::proportional(12.),
            muted,
        );
        ui.painter().text(
            egui::pos2(footer.right() - 24., footer.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("До конца книги  {}", time(book_left)),
            egui::FontId::proportional(12.),
            muted,
        );
        if let Some((to, forward)) = move_to {
            if forward {
                if !finishes_book(to) {
                    self.history.push(from);
                }
                let consumed: String = self.store.books[i].chapters[ch].text.chars().skip(start).take(consumed_end - start).collect();
                let words = consumed.split_whitespace().filter(|s| *s != "\u{fffc}").count();
                // Pages leafed through are not read; Android counts the same way.
                let seconds = if self.page_time.0 == i { self.page_time.1 } else { 0. };
                let words = statistics::words_read(words, seconds);
                self.page_time = (i, 0.);
                let id = &self.store.books[i].id;
                let total = self.store.reading_words.entry(id.clone()).or_default();
                *total = total.saturating_add(words);
                history::add(&mut self.store.reading_history, id, &self.store.device, local_hour(), 0., words);
            } else {
                self.history.pop();
            }
            let p = self.progress(i);
            p.chapter = to.0;
            p.offset = to.1;
            self.touch(i);
            ui.ctx().request_repaint();
        }
    }
    fn sync_page(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Синхронизация").size(32.).strong());
        ui.label(
            RichText::new("Одна книга — одна страница на всех устройствах.")
                .size(15.)
                .color(MUTED),
        );
        ui.add_space(20.);
        let s = &self.store.settings;
        let dropbox = s.dropbox.enabled;
        let any = dropbox || s.folder_enabled || s.drive_enabled || s.post_enabled;
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::group(ui.style()).inner_margin(20.).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.heading(if !any {
                            "Облако не подключено"
                        } else if self.busy {
                            "Обмен данными…"
                        } else if self.store.dirty {
                            "Есть изменения для отправки"
                        } else {
                            "Всё синхронизировано"
                        });
                        ui.label(if dropbox {
                            "Dropbox проверяется при открытии книги, после каждой страницы и раз в 25 секунд."
                        } else if any {
                            "Нажмите «Синхронизировать», чтобы обменяться прогрессом."
                        } else {
                            "Подключите Dropbox, чтобы продолжать чтение на планшете с Moon+ Reader."
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if any {
                            if ui
                                .add_enabled(
                                    !self.busy,
                                    egui::Button::new("Синхронизировать сейчас").min_size(Vec2::new(210., 42.)),
                                )
                                .clicked()
                            {
                                self.moon_unreadable.clear();
                                self.moon_refused = None;
                                self.start_sync();
                            }
                        } else if ui
                            .add(egui::Button::new("Подключить Dropbox").min_size(Vec2::new(210., 42.)))
                            .clicked()
                        {
                            self.tab = 3;
                        }
                    });
                });
            });
            if dropbox {
                ui.add_space(18.);
                ui.heading("Moon+ Reader");
                ui.label(
                    RichText::new("Открывается страница того устройства, на котором читали последним.")
                        .color(MUTED),
                );
                ui.add_space(6.);
                for i in 0..self.store.books.len() {
                    if let Some(status) = self.moon_status_of(i) {
                        let book = &self.store.books[i];
                        let percent = self.store.progress.get(&book.id).map_or(0., |p| p.percent * 100.);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&book.title).strong());
                            ui.label(RichText::new(format!("{percent:.1}% · {status}")).color(MUTED));
                        });
                    }
                }
            }
            ui.add_space(18.);
            egui::CollapsingHeader::new("Журнал").default_open(true).show(ui, |ui| {
                if self.store.log.is_empty() {
                    ui.label("Пока пусто.");
                }
                let mut last = "";
                for line in self.store.log.iter().take(60) {
                    // Identical neighbours (routine saves) are shown once.
                    let text = line.split_once(" · ").map_or(line.as_str(), |(_, text)| text);
                    if text != last {
                        ui.label(RichText::new(log_line(line)).size(12.).color(MUTED));
                    }
                    last = text;
                }
            });
            ui.add_space(8.);
            egui::CollapsingHeader::new("Дополнительно").show(ui, |ui| {
                ui.label("Прогресс Orbit Reader в открытом формате JSON (SHA-256 книги, глава, смещение).");
                ui.horizontal(|ui| {
                    if ui.button("Экспорт JSON").clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_file_name("orbit-progress-v1.json").save_file() {
                            let result = atomic(&p, &self.snapshot());
                            self.log(match result {
                                Ok(_) => "Прогресс экспортирован".into(),
                                Err(e) => e,
                            });
                        }
                    }
                    if ui.button("Импорт JSON").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Прогресс", &["json"]).pick_file() {
                            match sync::read_snapshot(&p) {
                                Ok(s) => {
                                    self.merge(s);
                                    self.store.dirty = true;
                                    self.log("Прогресс импортирован".into());
                                }
                                Err(e) => self.log(e),
                            }
                        }
                    }
                    if ui.button("Показать файл .po").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Позиция", &["po"]).pick_file() {
                            match fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| sync::parse_po(&s)) {
                                Ok((device, pos)) => {
                                    self.po = Some(format!(
                                        "Устройство: {device}\nПозиция: {pos}\n(глава@часть#символ:процент)"
                                    ));
                                }
                                Err(e) => self.log(e),
                            }
                        }
                    }
                });
                if let Some(text) = &self.po {
                    ui.label(text);
                }
                ui.add_space(6.);
                ui.checkbox(
                    &mut self.store.settings.auto,
                    "Проверять общую папку, Google Drive и свой сервер каждые 30 секунд",
                );
                ui.label(
                    RichText::new("Эти каналы настраиваются в «Настройки → Другие способы синхронизации».")
                        .color(MUTED),
                );
            });
        });
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Настройки").size(32.).strong());
        ui.add_space(12.);
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Обновления");
            let mut check = !self.store.updates_off;
            if ui
                .checkbox(&mut check, "Проверять обновления при запуске")
                .on_hover_text("Не чаще двух раз в день смотрит список версий на GitHub; больше ничего не отправляется")
                .changed()
            {
                self.store.updates_off = !check;
            }
            ui.label(RichText::new(format!("Установлена версия {}", env!("CARGO_PKG_VERSION"))).color(MUTED));
            if !self.update_status.is_empty() {
                ui.label(RichText::new(&self.update_status).color(MUTED));
            }
            ui.horizontal(|ui| {
                let label = if self.update_checking { "Проверяю…" } else { "Проверить сейчас" };
                if ui.add_enabled(!self.update_checking, egui::Button::new(label)).clicked() {
                    self.check_update(true);
                }
                if ui.button("Все версии на GitHub").clicked() {
                    let _ = webbrowser::open(&orbit_core::updates::releases_page());
                }
            });
            ui.add_space(22.);
            ui.heading("Чтение");
            ui.checkbox(&mut self.store.dark, "Тёмная тема");
            ui.add(egui::Slider::new(&mut self.store.font, 16.0..=30.0).step_by(1.).text("Размер текста"));
            ui.checkbox(&mut self.store.spread, "Разворот из двух страниц");
            egui::ComboBox::from_label("Перелистывание")
                .selected_text(self.store.turn_style.label())
                .show_ui(ui, |ui| {
                    for style in turn::Style::OPTIONS {
                        ui.selectable_value(&mut self.store.turn_style, style, style.label());
                    }
                });
            ui.add_space(22.);
            self.dropbox_settings(ui);
            ui.add_space(22.);
            egui::CollapsingHeader::new(RichText::new("Другие способы синхронизации").size(18.)).show(ui, |ui| {
                ui.label(RichText::new("Нужны только если вы не пользуетесь Dropbox.").color(MUTED));
                ui.add_space(8.);
                ui.strong("Общая папка");
                ui.checkbox(&mut self.store.settings.folder_enabled, "Синхронизировать через папку");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.store.settings.folder)
                            .desired_width(460.)
                            .hint_text("Локальная папка облачного клиента"),
                    );
                    if ui.button("Выбрать…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            self.store.settings.folder = p.to_string_lossy().into();
                        }
                    }
                });
                ui.add_space(14.);
                ui.strong("Google Drive");
                ui.label("Нужен свой OAuth Client типа Desktop app с включённым Google Drive API.");
                ui.label("Client ID");
                ui.add(egui::TextEdit::singleline(&mut self.store.settings.client_id).desired_width(540.));
                ui.label("Client secret (если выдан)");
                ui.add(
                    egui::TextEdit::singleline(&mut self.store.settings.client_secret)
                        .password(true)
                        .desired_width(540.),
                );
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.busy, egui::Button::new("Войти через браузер")).clicked() {
                        let tx = self.tx.clone();
                        let s = self.store.settings.clone();
                        self.busy = true;
                        self.status = "Завершите вход в браузере (до 3 минут)…".into();
                        std::thread::spawn(move || {
                            let _ = tx.send(Message::Login(sync::login(&s)));
                        });
                    }
                    if ui.button("Отключить аккаунт").clicked() {
                        match sync::disconnect() {
                            Ok(_) => {
                                self.store.settings.drive_enabled = false;
                                self.log("Google отключён".into())
                            }
                            Err(e) => self.log(e),
                        }
                    }
                    ui.checkbox(&mut self.store.settings.drive_enabled, "Использовать Drive");
                });
                ui.add_space(14.);
                ui.strong("Свой сервер");
                ui.checkbox(&mut self.store.settings.post_enabled, "Отправлять прогресс POST-запросом");
                ui.label("POST URL");
                ui.add(
                    egui::TextEdit::singleline(&mut self.store.settings.post_url)
                        .desired_width(540.)
                        .hint_text("https://your-server.example/progress"),
                );
                ui.label("GET URL (необязательно)");
                ui.add(egui::TextEdit::singleline(&mut self.store.settings.get_url).desired_width(540.));
                ui.label("Bearer token");
                ui.add(egui::TextEdit::singleline(&mut self.api_token).password(true).desired_width(540.));
                ui.add_space(8.);
                if ui.button("Сохранить эти настройки").clicked() {
                    match sync::save_api_token(&self.api_token) {
                        Ok(_) => self.log("Настройки сохранены".into()),
                        Err(e) => self.log(format!("Не удалось защитить API token: {e}")),
                    }
                }
            });
            ui.add_space(22.);
            ui.heading("Папка книг");
            ui.label(format!(
                "Книги, скачанные из Dropbox, сохраняются сюда:\n{}",
                self.books_dir().display()
            ));
            ui.horizontal(|ui| {
                if ui.button("Изменить…").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.set_books_dir(dir);
                    }
                }
                if ui.button("Открыть папку книг").clicked() {
                    let dir = self.books_dir();
                    let _ = fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                }
            });
            ui.label(
                RichText::new("Книги, добавленные с этого компьютера, остаются там, где лежат.")
                    .color(MUTED),
            );
            ui.add_space(22.);
            ui.heading("Данные");
            let folder = self.path.parent().map(Path::to_path_buf).unwrap_or_default();
            ui.label(format!("Библиотека и прогресс хранятся в папке:\n{}", folder.display()));
            if ui.button("Открыть папку").clicked() {
                let _ = std::process::Command::new("explorer").arg(&folder).spawn();
            }
            ui.add_space(16.);
            ui.label(
                RichText::new("Форматы: EPUB, FB2, TXT и Markdown без DRM. Позиция EPUB синхронизируется с Moon+ Reader через Dropbox.")
                    .color(MUTED),
            );
            ui.add_space(12.);
        });
    }
    /// Opens the information window with the book as the shelf shows it.
    fn open_info(&mut self, i: usize) {
        let card = self.shelf_card(i);
        self.info_form = InfoForm {
            title: card.title,
            author: card.author,
            series: card.series.unwrap_or_default(),
            index: card.series_index.map(catalog::index_text).unwrap_or_default(),
            tags: card.tags.join(", "),
            favorite: card.favorite,
            category: card.category,
            rating: card.rating,
            error: None,
        };
        self.info = Some(i);
    }
    /// Keeps what differs from the file; saving an untouched form stores nothing.
    fn save_info(&mut self, i: usize) {
        let f = &self.info_form;
        let index = f.index.trim();
        let series_index = if index.is_empty() {
            None
        } else if let Some(value) = catalog::parse_index(index) {
            Some(value)
        } else {
            self.info_form.error = Some("Номер в серии — это число, например 2 или 2,5".into());
            return;
        };
        let b = &self.store.books[i];
        let meta = b.meta.clone().unwrap_or_default();
        let kept_description = self.store.edits.get(&b.id).and_then(|e| e.description.clone());
        let edits = catalog::Edits {
            title: Some(f.title.clone()),
            author: Some(f.author.clone()),
            series: Some(f.series.clone()),
            series_index,
            tags: Some(catalog::parse_tags(&f.tags)),
            favorite: f.favorite,
            category: f.category.clone(),
            rating: f.rating,
            description: kept_description,
            updated_at: 0,
        }
        .normalized(&b.title, &b.author, &meta, &b.description);
        let id = b.id.clone();
        // Kept even when nothing differs from the file: a reset reaches the
        // other devices too.
        self.store.edits.insert(id, catalog::Edits { updated_at: now(), ..edits });
        self.save();
        self.store.dirty = true;
        self.sync_epoch = self.sync_epoch.wrapping_add(1);
        if self.store.settings.dropbox.enabled {
            self.schedule_dropbox(Duration::from_secs(2));
        }
        self.info = None;
        self.status = "Информация о книге сохранена".into();
    }
    fn book_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(i) = self.info.filter(|i| *i < self.store.books.len()) {
            let mut open = true;
            let mut save_info = false;
            let cards: Vec<catalog::Card> = (0..self.store.books.len()).map(|k| self.shelf_card(k)).collect();
            let used = |pick: &dyn Fn(&catalog::Card) -> Vec<String>| {
                let mut names: Vec<String> = cards.iter().flat_map(pick).filter(|n| !n.trim().is_empty()).collect();
                names.sort_by(|a, b| catalog::natural(a, b));
                names.dedup();
                names
            };
            let series_names = used(&|c| c.series.clone().into_iter().collect());
            let tag_names = used(&|c| c.tags.clone());
            let categories = used(&|c| vec![c.category.clone()]);
            egui::Window::new("Информация о книге").open(&mut open).default_width(520.).show(ctx,|ui| {
                let b=&self.store.books[i];
                let file_series = b.meta.as_ref().and_then(|m| m.series.clone());
                let f = &mut self.info_form;
                egui::Grid::new("info-form").num_columns(2).spacing([12., 8.]).show(ui, |ui| {
                    ui.label("Название");
                    ui.add(egui::TextEdit::singleline(&mut f.title).desired_width(340.));
                    ui.end_row();
                    if f.title.trim() != b.title {
                        ui.label("");
                        ui.label(RichText::new(format!("В файле: {}", b.title)).size(11.).color(MUTED));
                        ui.end_row();
                    }
                    ui.label("Автор");
                    ui.add(egui::TextEdit::singleline(&mut f.author).desired_width(340.));
                    ui.end_row();
                    if f.author.trim() != b.author {
                        ui.label("");
                        ui.label(RichText::new(format!("В файле: {}", b.author)).size(11.).color(MUTED));
                        ui.end_row();
                    }
                    ui.label("Серия");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut f.series).desired_width(220.).hint_text("нет"));
                        if !series_names.is_empty() {
                            ui.menu_button("▾", |ui| {
                                for name in &series_names {
                                    if ui.button(name).clicked() {
                                        f.series = name.clone();
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                        ui.label("№");
                        ui.add(egui::TextEdit::singleline(&mut f.index).desired_width(48.));
                    });
                    ui.end_row();
                    if let Some(series) = file_series.filter(|s| f.series.trim() != s) {
                        ui.label("");
                        ui.label(RichText::new(format!("В файле: {series}")).size(11.).color(MUTED));
                        ui.end_row();
                    }
                    ui.label("Теги");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut f.tags).desired_width(300.).hint_text("через запятую"));
                        if !tag_names.is_empty() {
                            ui.menu_button("▾", |ui| {
                                for name in &tag_names {
                                    if ui.button(name).clicked() {
                                        let mut tags = catalog::parse_tags(&f.tags);
                                        tags.push(name.clone());
                                        f.tags = catalog::parse_tags(&tags.join(",")).join(", ");
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                    });
                    ui.end_row();
                    ui.label("");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut f.favorite, "Избранное");
                        if ui
                            .add(egui::TextEdit::singleline(&mut f.category).desired_width(180.).hint_text("Категория"))
                            .changed()
                            && !f.category.trim().is_empty()
                        {
                            f.favorite = true;
                        }
                        if !categories.is_empty() {
                            ui.menu_button("▾", |ui| {
                                for name in &categories {
                                    if ui.button(name).clicked() {
                                        f.category = name.clone();
                                        f.favorite = true;
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                    });
                    ui.end_row();
                    ui.label("Рейтинг");
                    ui.horizontal(|ui| {
                        for star in 1..=5u8 {
                            let lit = star <= f.rating;
                            let text = RichText::new(if lit { "★" } else { "☆" }).size(20.).color(GREEN);
                            if ui.add(egui::Button::new(text).frame(false)).clicked() {
                                f.rating = if f.rating == star { 0 } else { star };
                            }
                        }
                    });
                    ui.end_row();
                });
                if let Some(error) = &f.error {
                    ui.colored_label(Color32::from_rgb(190, 60, 50), error);
                }
                ui.horizontal(|ui| {
                    save_info = ui.button("Сохранить").clicked();
                    if ui.button("Как в файле").on_hover_text("Вернуть название, автора, серию и теги из файла").clicked() {
                        let meta = b.meta.clone().unwrap_or_default();
                        f.title = b.title.clone();
                        f.author = b.author.clone();
                        f.series = meta.series.clone().unwrap_or_default();
                        f.index = meta.series_index.map(catalog::index_text).unwrap_or_default();
                        f.tags = meta.tags.join(", ");
                    }
                });
                ui.separator();
                ui.label(format!("{} · {} глав · {:.2} МБ",b.format,b.chapters.len(),b.size as f64/1_000_000.));
                let stats = self.reading_stats(&b.id);
                ui.label(format!("{:.1} мин чтения · {} прочитанных слов", stats.seconds / 60., stats.words));
                if !b.description.is_empty() {egui::ScrollArea::vertical().max_height(160.).show(ui,|ui|{ui.label(&b.description);});}
                ui.label("Исходный файл:");ui.label(b.source.as_deref().unwrap_or("Не записан в старой версии — выберите исходную книгу ниже"));
                egui::CollapsingHeader::new("Идентификатор книги").show(ui,|ui|{ui.label(&b.id);});
                ui.separator();
                ui.label("Исходный файл нужен для восстановления обложки, иллюстраций и оглавления. Если новая разбивка затронет позицию или закладки, приложение попросит подтверждение.");
                if ui.button("Прочитать исходный файл заново…").clicked() {
                    if let Some(path)=rfd::FileDialog::new().add_filter("Книги",&["epub","fb2","txt","md"]).pick_file() {
                        match books::import(&path) {
                            Ok(b) if b.id==self.store.books[i].id=>{
                                let revision = text_revision(&b);
                                self.refresh = Some((b, revision));
                            }
                            Ok(_)=>self.status="Это другая книга: контрольная сумма не совпадает".into(),
                            Err(e)=>self.status=e,
                        }
                    }
                }
                if ui.button("Удалить книгу…").clicked() {self.delete=Some(i);self.delete_source=false;self.info=None;}
            });
            if save_info {
                self.save_info(i);
            }
            if !open {
                self.info = None;
            }
        }
        if let Some((b, revision)) = &self.refresh {
            let moved = self.refresh_moves_position(b, revision);
            let mut accept = false;
            let mut cancel = false;
            egui::Window::new("Обновить книгу из оригинального файла?").collapsible(false).resizable(false).show(ctx,|ui| {
                ui.label(if moved {"Разбивка страниц изменилась. Позиция и закладки будут сброшены. Прежний прогресс останется в локальном архиве."} else {"Позиция и закладки сохранятся."});
                ui.horizontal(|ui| {
                    accept = ui.button("Обновить").clicked();
                    cancel = ui.button("Отмена").clicked();
                });
            });
            if let Some((b, revision)) = self.refresh.take_if(|_| accept || cancel) {
                if accept {
                    if let Some(i) = self.store.books.iter().position(|old| old.id == b.id) {
                        self.replace_import(i, b, revision);
                    }
                }
            }
        }
        if let Some(i) = self.delete.filter(|i| *i < self.store.books.len()) {
            egui::Window::new("Удаление книги").collapsible(false).resizable(false).show(ctx,|ui| {
                ui.heading(&self.store.books[i].title);
                ui.label("Убрать с полки? Прогресс синхронизации сохранится. На других устройствах книга останется.");
                let source=self.store.books[i].source.clone();
                ui.add_enabled_ui(source.is_some(),|ui|{ui.checkbox(&mut self.delete_source,"Также навсегда удалить исходный файл с устройства");});
                if let Some(s)=&source {ui.label(s);} else {ui.label("Исходный файл неизвестен. Укажите его через «О книге».");}
                ui.label("Веб-библиотека не подключена. Это действие не удаляет книги на сервере.");
                ui.horizontal(|ui| {
                    if ui.button(if self.delete_source {"Удалить файл и убрать с полки"}else{"Только убрать с полки"}).clicked() {
                        let result=if self.delete_source {delete_book_source(&self.store.books[i])} else {Ok(())};
                        match result {
                            Ok(())=>{
                                let removed=self.store.books.remove(i);
                                if self.store.last_book.as_ref()==Some(&removed.id) {self.store.last_book=None;}
                                self.selected=self.selected.and_then(|s|if s==i {None}else{Some(if s>i{s-1}else{s})});
                                self.delete=None;self.info=None;self.history.clear();self.textures.clear();self.tab=0;
                                self.log(if self.delete_source {"Исходный файл удалён, книга убрана с полки"}else{"Книга убрана с полки; исходный файл не изменён"}.into());
                            }
                            Err(e)=>{self.status=e;self.delete=None;}
                        }
                    }
                    if ui.button("Отмена").clicked() {self.delete=None;}
                });
            });
        }
    }
}
fn delete_book_source(book: &Book) -> Result<(), String> {
    let path = PathBuf::from(book.source.as_ref().ok_or("Исходный файл неизвестен")?);
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if !matches!(ext.as_str(), "epub" | "fb2" | "txt" | "md") {
        return Err("Удаление этого типа файла запрещено".into());
    }
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("Файл недоступен: {e}"))?;
    if canonical.components().any(|c| {
        matches!(
            c.as_os_str().to_string_lossy().to_lowercase().as_str(),
            "capture" | "reference" | "checks" | "investigation.cany" | "pinned" | "attachments"
        )
    }) {
        return Err("Папки исходных материалов защищены от удаления".into());
    }
    let meta = fs::metadata(&canonical).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 80_000_000 {
        return Err("Исходный файл изменился".into());
    }
    if books::digest(&fs::read(&canonical).map_err(|e| e.to_string())?) != book.id {
        return Err("Файл изменился после импорта. Удаление отменено".into());
    }
    fs::remove_file(canonical).map_err(|e| format!("Не удалось удалить файл: {e}"))
}
fn chapter_offsets(book: &Book) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(book.chapters.len() + 1);
    offsets.push(0);
    for chapter in &book.chapters {
        offsets.push(offsets.last().unwrap() + chapter.text.chars().count());
    }
    offsets
}

/// Re-reads books imported by an older text extraction and carries reading
/// positions and bookmarks over to the same words of the new text.
/// Reads series and tags from the original files of books imported before
/// they were extracted. Books whose file is gone get empty metadata, so the
/// file is not looked for again on every start.
fn fill_meta(store: &mut Store) -> usize {
    let mut filled = 0;
    for book in store.books.iter_mut().filter(|b| b.meta.is_none()) {
        let name = App::book_filename(book).unwrap_or("book").to_owned();
        let meta = book
            .source
            .as_deref()
            .and_then(|source| books::source_bytes(Path::new(source)).ok())
            .and_then(|bytes| books::read_meta(&name, &bytes).ok())
            .unwrap_or_default();
        book.meta = Some(meta);
        filled += 1;
    }
    filled
}

fn upgrade_library(store: &mut Store) -> Vec<String> {
    let mut notes = Vec::new();
    for i in 0..store.books.len() {
        let old = &store.books[i];
        if old.parser >= books::PARSER {
            continue;
        }
        let Some(source) = old.source.clone() else {
            continue;
        };
        let name = App::book_filename(old).unwrap_or("book").to_owned();
        let Ok(mut new) = books::source_bytes(Path::new(&source))
            .and_then(|bytes| books::import_bytes(Path::new(&source), &name, &bytes))
        else {
            continue;
        };
        if new.id != old.id {
            continue;
        }
        new.source = old.source.clone();
        let (before, after) = (text_revision(old), text_revision(&new));
        if before != after {
            let same_chapters = old.chapters.len() == new.chapters.len();
            let lengths: Vec<usize> = new.chapters.iter().map(|c| c.text.chars().count()).collect();
            let total: usize = lengths.iter().sum();
            let place = |chapter: usize, offset: usize, percent: Option<f32>| -> (usize, usize) {
                if same_chapters && chapter < new.chapters.len() {
                    let found = books::relocate(&old.chapters[chapter].text, offset, &new.chapters[chapter].text);
                    return (chapter, found);
                }
                // The chapter list itself changed: keep the same share of the book.
                let mut left = (percent.unwrap_or(0.).clamp(0., 1.) * total as f32) as usize;
                for (chapter, len) in lengths.iter().enumerate() {
                    if left < *len {
                        return (chapter, left);
                    }
                    left -= len;
                }
                (0, 0)
            };
            if let Some(p) = store.progress.get_mut(&new.id) {
                if p.text_revision.as_ref().is_none_or(|r| r == &before) {
                    (p.chapter, p.offset) = place(p.chapter, p.offset, Some(p.percent));
                    p.bookmarks = p
                        .bookmarks
                        .iter()
                        .filter(|_| same_chapters)
                        .map(|&(chapter, offset)| place(chapter, offset, None))
                        .collect();
                    p.text_revision = Some(after);
                }
            }
            store.moon_links.remove(&new.id);
            notes.push(format!("Книга «{}» перечитана заново, позиция перенесена", new.title));
        }
        store.books[i] = new;
    }
    notes
}

fn text_revision(book: &Book) -> String {
    orbit_core::text_revision(book)
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.messages();
        if self.tab == 3 {
            self.settings_open = true;
        } else if std::mem::take(&mut self.settings_open) {
            self.save();
        }
        if self.tab == 1 && !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(egui::Key::F10)) {
                self.focus = !self.focus;
                self.history.clear();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.focus = !self.focus;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
        }
        let elapsed = self.tick.elapsed().as_secs_f64().min(1.);
        self.tick = Instant::now();
        if ctx.input(|i| !i.events.is_empty()) {
            self.idle = Instant::now();
        }
        if self.tab == 1
            && self.shot.is_none()
            && self.close_deadline.is_none()
            && ctx.input(|i| i.focused)
            && self.idle.elapsed().as_secs() < 600
        {
            if let Some(i) = self.selected {
                self.reading_rest += elapsed;
                if self.page_time.0 != i {
                    self.page_time = (i, 0.);
                }
                self.page_time.1 += elapsed;
                // Whole tenths go to the totals and to the hour alike, so that
                // the two always agree.
                let seconds = (self.reading_rest * 10.).floor() / 10.;
                if seconds > 0. {
                    self.reading_rest -= seconds;
                    let id = &self.store.books[i].id;
                    *self.store.reading_seconds.entry(id.clone()).or_default() += seconds;
                    history::add(&mut self.store.reading_history, id, &self.store.device, local_hour(), seconds, 0);
                }
                if self.last_stats_save.elapsed().as_secs() >= 15 {
                    self.store.dirty = true;
                    self.sync_epoch = self.sync_epoch.wrapping_add(1);
                    if self.dropbox_due.is_none() {
                        self.schedule_dropbox(Duration::from_secs(2));
                    }
                    self.save_reading();
                    self.last_stats_save = Instant::now();
                }
            }
        }
        let mut visuals = if self.store.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = if self.store.dark {
            Color32::from_rgb(25, 30, 27)
        } else {
            PAPER
        };
        visuals.selection.bg_fill = GREEN;
        visuals.override_text_color = Some(if self.store.dark {
            Color32::from_rgb(232, 235, 227)
        } else {
            INK
        });
        ctx.set_visuals(visuals);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = Vec2::new(10., 8.);
            s.spacing.button_padding = Vec2::new(12., 8.);
            s.text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
            s.text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
        });
        if self.tab != 1 {
            self.sidebar(ctx);
        }
        if self.tab != 1 {
            egui::TopBottomPanel::bottom("status")
                .frame(
                    egui::Frame::new()
                        .fill(ctx.style().visuals.panel_fill)
                        .inner_margin(egui::Margin::symmetric(24, 10)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if self.busy {
                            ui.spinner();
                        }
                        ui.label(RichText::new(&self.status).size(12.));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("ORBIT READER / 01").size(10.).color(MUTED));
                        });
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(36, 28)),
            )
            .show(ctx, |ui| match self.tab {
                0 => self.library(ui),
                1 => self.reader(ui),
                2 => self.sync_page(ui),
                _ => self.settings(ui),
            });
        self.book_dialogs(ctx);
        self.import_dialog(ctx);
        self.storage_dialog(ctx);
        self.books_folder_dialog(ctx);
        let dropbox_due = self.store.settings.dropbox.enabled
            && (self.dropbox_due.map_or_else(
                || self.close_deadline.is_none() && self.last_dropbox_poll.elapsed() >= Duration::from_secs(25),
                |due| Instant::now() >= due,
            ));
        let periodic = self.store.settings.auto && self.last_sync.elapsed() > Duration::from_secs(30);
        if (dropbox_due || periodic) && !self.busy
            && !self.load_blocked && self.shot.is_none()
        {
            self.begin_sync(dropbox_due && !periodic);
            self.auto_attempt = true;
        }
        if std::mem::take(&mut self.start_dropbox) {
            self.list_storage(storage::Source::Dropbox);
        }
        self.frames += 1;
        // A check of the download window waits for every cover (at most a minute).
        let covers_ready = self.storage.as_ref().is_none_or(|d| {
            !d.files.is_empty() && d.peeks.len() >= d.files.len()
        });
        if self.shot.is_some() && !self.shot_requested {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.shot.is_some() && self.frames >= 120 && !self.shot_requested && (covers_ready || self.frames > 1200) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            self.shot_requested = true;
        }
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Screenshot { image, .. } = e {
                    if let Some(path) = &self.shot {
                        if let Some(p) = path.parent() {
                            let _ = fs::create_dir_all(p);
                        }
                        let result = image::save_buffer(
                            path,
                            image.as_raw(),
                            image.size[0] as u32,
                            image.size[1] as u32,
                            image::ColorType::Rgba8,
                        );
                        if result.is_ok() {
                            // Screenshot runs are read-only and must terminate even if the
                            // unfocused platform event loop does not deliver Close promptly.
                            std::process::exit(0);
                        } else {
                            eprintln!("Screenshot failed: {result:?}");
                            std::process::exit(1);
                        }
                    }
                }
            }
        });
        ctx.request_repaint_after(if self.shot.is_some() || self.busy {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(250)
        });
        if ctx.input(|i| i.viewport().close_requested()) && self.close_deadline.is_none() {
            self.save();
            let unsent = self.moon_status().is_some_and(|s| s.contains("ожидает"));
            if self.store.settings.dropbox.enabled && unsent
                && !self.load_blocked && self.shot.is_none()
            {
                self.close_deadline = Some(Instant::now() + Duration::from_secs(6));
                self.schedule_dropbox(Duration::ZERO);
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.request_repaint();
            }
        } else if let Some(deadline) = self.close_deadline {
            egui::Area::new(egui::Id::new("closing"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).inner_margin(18.).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Отправляем позицию в Dropbox…");
                        });
                    });
                });
            ctx.request_repaint_after(Duration::from_millis(100));
            let finished = !self.busy && !self.pending_push
                && self.dropbox_due.is_none_or(|due| due > deadline);
            if finished || Instant::now() >= deadline {
                self.save_reading();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
    }
}
/// Russian plural form: 1 книга, 2 книги, 5 книг.
fn plural(n: usize, forms: [&str; 3]) -> String {
    let form = match (n % 10, n % 100) {
        (1, rest) if rest != 11 => forms[0],
        (2..=4, rest) if !(12..=14).contains(&rest) => forms[1],
        _ => forms[2],
    };
    format!("{n} {form}")
}

/// Seconds to add to UTC to get this computer's local time.
fn local_offset() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            year: u16,
            month: u16,
            weekday: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            millisecond: u16,
        }
        extern "system" {
            fn GetLocalTime(time: *mut SystemTime);
            fn GetSystemTime(time: *mut SystemTime);
        }
        let (mut local, mut utc) = (SystemTime::default(), SystemTime::default());
        // SAFETY: both calls only fill the provided, correctly sized structure.
        unsafe {
            GetLocalTime(&mut local);
            GetSystemTime(&mut utc);
        }
        let minutes = |t: &SystemTime| i64::from(t.hour) * 60 + i64::from(t.minute);
        let date = |t: &SystemTime| (t.year, t.month, t.day);
        let day = match date(&local).cmp(&date(&utc)) {
            std::cmp::Ordering::Greater => 1440,
            std::cmp::Ordering::Less => -1440,
            std::cmp::Ordering::Equal => 0,
        };
        (minutes(&local) - minutes(&utc) + day) * 60
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// The hour on the clock of this computer, for the history of reading.
fn local_hour() -> history::Hour {
    history::hour_at(now() as i64 + local_offset())
}

/// `1795701402 · text` from the journal as `26.11 14:03 · text`.
fn log_line(line: &str) -> String {
    let Some((stamp, text)) = line.split_once(" · ") else {
        return line.into();
    };
    let Ok(stamp) = stamp.parse::<i64>() else {
        return line.into();
    };
    let local = stamp + local_offset();
    let (days, seconds) = (local.div_euclid(86_400), local.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (proleptic Gregorian).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let _ = era;
    let text = text.strip_prefix("OK: Dropbox").map_or(text.to_owned(), |rest| {
        format!("Прогресс сохранён в Dropbox{rest}")
    });
    format!("{day:02}.{month:02} {:02}:{:02} · {text}", seconds / 3_600, seconds % 3_600 / 60)
}

/// Window icon: the same picture as the .exe and the Android launcher.
fn app_icon() -> egui::IconData {
    const SIZE: u32 = 256;
    egui::IconData {
        rgba: icon::render(SIZE),
        width: SIZE,
        height: SIZE,
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The user's Documents folder (it may be redirected, so Windows is asked).
fn documents_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        #[link(name = "shell32")]
        extern "system" {
            fn SHGetFolderPathW(
                owner: *mut std::ffi::c_void,
                folder: i32,
                token: *mut std::ffi::c_void,
                flags: u32,
                path: *mut u16,
            ) -> i32;
        }
        const CSIDL_PERSONAL: i32 = 5;
        let mut buffer = [0u16; 260];
        // SAFETY: the buffer has MAX_PATH elements, as the function requires.
        let result = unsafe {
            SHGetFolderPathW(
                std::ptr::null_mut(),
                CSIDL_PERSONAL,
                std::ptr::null_mut(),
                0,
                buffer.as_mut_ptr(),
            )
        };
        let len = buffer.iter().position(|c| *c == 0).unwrap_or(0);
        if result == 0 && len > 0 {
            return Some(PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len])));
        }
    }
    std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Documents"))
}

/// The library and settings live in Documents\Orbit Reader\Data, wherever the program file is.
/// A library kept beside an earlier build is copied over once, never removed.
fn data_file() -> PathBuf {
    // Checks run on a copy of the data: `--data <folder with state.json>`.
    if let Some(folder) = std::env::args().skip_while(|a| a != "--data").nth(1) {
        return PathBuf::from(folder).join("state.json");
    }
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let Some(documents) = documents_dir() else {
        return beside.join("reader-data/state.json");
    };
    let folder = documents.join("Orbit Reader").join("Data");
    if !folder.join("state.json").exists() {
        let mut places = vec![];
        if let Some(profile) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            places.push(profile.join("Orbit Reader").join("reader-data"));
        }
        places.extend([
            beside.join("reader-data"),
            beside.join("target/debug/reader-data"),
            beside.join("../debug/reader-data"),
        ]);
        let old = places.into_iter().find(|p| p.join("state.json").is_file());
        if let Some(old) = old {
            // Copy next to the destination first, so a broken copy is never used.
            let staging = folder.with_extension("importing");
            let _ = fs::remove_dir_all(&staging);
            if copy_tree(&old, &staging).is_ok() {
                let _ = fs::remove_dir_all(&folder);
                let _ = fs::rename(&staging, &folder);
            }
            if !folder.join("state.json").exists() {
                return old.join("state.json");
            }
        }
    }
    folder.join("state.json")
}

/// Books downloaded by the app are stored in the library folder; after the
/// folder moves, their recorded source paths must follow.
fn repair_sources(store: &mut Store, books_dir: &Path) {
    for book in &mut store.books {
        let Some(source) = book.source.as_deref().map(PathBuf::from) else {
            continue;
        };
        let inside = source
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|folder| folder.to_string_lossy() == book.id);
        let Some(name) = source.file_name().filter(|_| inside) else {
            continue;
        };
        let here = books_dir.join(&book.id).join(name);
        if here.is_file() {
            let here = here.canonicalize().unwrap_or(here).to_string_lossy().into_owned();
            if book.source.as_deref() != Some(here.as_str()) {
                book.source = Some(here);
            }
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|s| s == "--moon-check") {
        let state = data_file();
        let rest = args.get(i + 1..).unwrap_or_default();
        let out = PathBuf::from(rest.first().map_or("moon-check.txt", String::as_str));
        let samples: Vec<String> = rest.iter().skip(1).filter(|s| *s != "--cloud").cloned().collect();
        let cloud = rest.iter().any(|s| s == "--cloud");
        if let Err(error) = diagnose::run(&state, &out, cloud, &samples) {
            eprintln!("Moon check failed: {error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let shot = args
        .iter()
        .position(|s| s == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    // One window per library: two copies would overwrite each other's
    // positions. Checks (`--screenshot`, `--data`) run beside the real one.
    let _single = if shot.is_none() && !args.iter().any(|a| a == "--data") {
        match std::net::TcpListener::bind(("127.0.0.1", 47613)) {
            Ok(lock) => Some(lock),
            Err(_) => {
                rfd::MessageDialog::new()
                    .set_title("Orbit Reader")
                    .set_description("Orbit Reader уже открыт. Переключитесь на его окно на панели задач.")
                    .set_level(rfd::MessageLevel::Info)
                    .show();
                return Ok(());
            }
        }
    } else {
        None
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Orbit Reader")
        .with_inner_size([1180., 820.])
        .with_min_inner_size([900., 650.])
        .with_icon(app_icon());
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Orbit Reader",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, shot)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reading_checkpoint_restores_only_over_matching_library() {
        let mut store = Store::default();
        let checkpoint = ReadingState::capture(&store);
        store.last_book = Some("changed".into());
        checkpoint.restore(&mut store);
        assert_eq!(store.last_book, None);

        let checkpoint = ReadingState::capture(&store);
        store.generation += 1;
        store.last_book = Some("newer".into());
        checkpoint.restore(&mut store);
        assert_eq!(store.last_book.as_deref(), Some("newer"));
    }
    #[test]
    fn po_envelope() {
        assert_eq!(
            sync::parse_po("abc*2@0#456:12|9").unwrap().1,
            "2@0#456:12|9"
        );
        assert!(sync::parse_po("bad").is_err());
        assert_eq!(
            sync::legacy_coordinates("2@3#456:12|9").unwrap(),
            (2, 3, 456, 9)
        );
        assert_eq!(sync::legacy_coordinates("-12:0").unwrap(), (0, 0, 0, -1));
    }
    #[test]
    fn secure_urls() {
        assert!(sync::safe_url("https://example.com/progress").is_ok());
        assert!(sync::safe_url("http://localhost:1234/p").is_ok());
        assert!(sync::safe_url("http://example.com/p").is_err());
    }
    #[test]
    fn snapshot_round_trip() {
        let p = Progress {
            book_id: "x".into(),
            title: "test".into(),
            chapter: 2,
            offset: 123,
            percent: 0.5,
            updated_at: 1,
            device: "a".into(),
            bookmarks: vec![(2, 123)],
            moon_raw: None,
            text_revision: Some("test-revision".into()),
            timed: true,
        };
        let s = Snapshot {
            version: 1,
            progress: vec![p.clone()],
            statistics: Default::default(),
            edits: Default::default(),
            history: Default::default(),
            marks: Default::default(),
        };
        let r: Snapshot = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(r.progress[0], p);
    }
    #[test]
    fn hours_of_reading_are_kept_and_older_files_open_without_them() {
        assert!(history::is_hour(local_hour()));
        let mut store = Store::default();
        history::add(&mut store.reading_history, "x", &store.device, 2026122220, 12.3, 40);
        let mut saved = serde_json::to_value(ReadingState::capture(&store)).unwrap();
        let mut opened = Store { device: store.device.clone(), ..Store::default() };
        serde_json::from_value::<ReadingState>(saved.clone()).unwrap().restore(&mut opened);
        assert_eq!(opened.reading_history, store.reading_history);
        saved.as_object_mut().unwrap().remove("reading_history");
        assert!(serde_json::from_value::<ReadingState>(saved).unwrap().reading_history.is_empty());
        let whole: Store = serde_json::from_value(serde_json::to_value(&store).unwrap()).unwrap();
        assert_eq!(whole.reading_history, store.reading_history);
        assert!(serde_json::from_str::<Store>("{}").unwrap().reading_history.is_empty());
    }
    #[test]
    fn sample_has_text() {
        let b = books::sample();
        assert!(!b.chapters[0].text.is_empty());
    }
    #[test]
    fn local_sync_round_trip_and_replace() {
        let folder = PathBuf::from(format!("target/test-fixtures/{}", rand::random::<u64>()));
        fs::create_dir_all(&folder).unwrap();
        let settings = Settings {
            folder: folder.to_string_lossy().into(),
            folder_enabled: true,
            ..Default::default()
        };
        let snap = Snapshot {
            version: 1,
            progress: vec![],
            statistics: Default::default(),
            edits: Default::default(),
            history: Default::default(),
            marks: Default::default(),
        };
        assert!(sync::push(&settings, &snap)
            .iter()
            .all(|s| s.starts_with("OK:")));
        assert_eq!(sync::pull(&settings).unwrap().len(), 1);
        assert!(sync::push(&settings, &snap)
            .iter()
            .all(|s| s.starts_with("OK:")));
        fs::write(folder.join("orbit-progress-v1.json"), "not json").unwrap();
        assert!(sync::pull(&settings).is_err());
    }
    #[test]
    fn imports_utf8_and_fb2() {
        let folder = PathBuf::from(format!("target/test-fixtures/{}", rand::random::<u64>()));
        fs::create_dir_all(&folder).unwrap();
        let p = folder.join("sample.txt");
        fs::write(&p, "Привет, книга!\nВторая строка.").unwrap();
        let book = books::import(&p).unwrap();
        assert!(book.chapters[0].text.contains("Привет"));
        assert_eq!(book.id, books::digest(&fs::read(&p).unwrap()));
        let f = folder.join("sample.fb2");
        fs::write(&f,"<FictionBook><description><title-info><book-title>Тест</book-title><author><first-name>Автор</first-name></author></title-info></description><body><section><p>Текст</p></section></body></FictionBook>").unwrap();
        let b = books::import(&f).unwrap();
        assert_eq!(b.title, "Тест");
        assert!(b.chapters[0].text.contains("Текст"));
    }
    #[test]
    fn post_server_acknowledgement_and_error() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        for (code, success) in [(200, true), (500, false)] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut data = vec![];
                let mut buffer = [0u8; 4096];
                loop {
                    let n = stream.read(&mut buffer).unwrap();
                    if n == 0 {
                        break;
                    }
                    data.extend_from_slice(&buffer[..n]);
                    if let Some(index) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let header = String::from_utf8_lossy(&data[..index]).to_lowercase();
                        let len = header
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length:"))
                            .unwrap()
                            .trim()
                            .parse::<usize>()
                            .unwrap();
                        if data.len() >= index + 4 + len {
                            break;
                        }
                    }
                }
                let request = String::from_utf8(data).unwrap();
                assert!(request.starts_with("POST /progress"));
                assert!(request.contains("\"version\":1"));
                let response = format!(
                    "HTTP/1.1 {code} Test\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                stream.write_all(response.as_bytes()).unwrap();
            });
            let s = Settings {
                post_enabled: true,
                post_url: format!("http://{address}/progress"),
                ..Default::default()
            };
            let result = sync::push(
                &s,
                &Snapshot {
                    version: 1,
                    progress: vec![],
            statistics: Default::default(),
            edits: Default::default(),
            history: Default::default(),
            marks: Default::default(),
                },
            );
            assert_eq!(result[0].starts_with("OK:"), success);
            server.join().unwrap();
        }
    }
    #[test]
    fn epub_spine_order() {
        use std::io::Write;
        let folder = PathBuf::from(format!("target/test-fixtures/{}", rand::random::<u64>()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("sample.epub");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        let files=[("META-INF/container.xml","<container><rootfiles><rootfile full-path=\"OEBPS/book.opf\"/></rootfiles></container>"),("OEBPS/book.opf","<package><metadata><title>Spine test</title></metadata><manifest><item id=\"a\" href=\"a.xhtml\"/><item id=\"b\" href=\"b.xhtml\"/></manifest><spine><itemref idref=\"b\"/><itemref idref=\"a\"/></spine></package>"),("OEBPS/a.xhtml","<html><body><p>Second chapter</p></body></html>"),("OEBPS/b.xhtml","<html><body><p>First chapter</p></body></html>")];
        for (name, text) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let book = books::import(&path).unwrap();
        assert_eq!(book.title, "Spine test");
        assert!(book.chapters[0].text.contains("First chapter"));
        assert!(book.chapters[1].text.contains("Second chapter"));
    }
    #[test]
    fn illustrated_epub_and_fragment_toc() {
        use std::io::Write;
        let folder = PathBuf::from("target/test-fixtures/illustrated");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("sample.epub");
        let mut png = std::io::Cursor::new(vec![]);
        let im = image::RgbaImage::from_fn(360, 480, |x, y| {
            if x > 40 && x < 320 && y > 100 && y < 380 {
                image::Rgba([206, 179, 116, 255])
            } else {
                image::Rgba([49, 93, 78, 255])
            }
        });
        image::DynamicImage::ImageRgba8(im)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        let files=[
            ("META-INF/container.xml","<container><rootfiles><rootfile full-path=\"OPS/book.opf\"/></rootfiles></container>".to_string()),
            ("OPS/book.opf","<package><metadata><title>Иллюстрированный образец</title><creator>Тестовая книга</creator><meta name=\"cover\" content=\"cover\"/></metadata><manifest><item id=\"c\" href=\"text/ch.xhtml\"/><item id=\"cover\" href=\"images/cover.png\" properties=\"cover-image\"/><item id=\"nav\" href=\"nav.xhtml\" properties=\"nav\"/></manifest><spine><itemref idref=\"c\"/></spine></package>".into()),
            ("OPS/nav.xhtml","<html><body><nav><ol><li><a href=\"text/ch.xhtml#morning\">Открытое окно</a></li><li><a href=\"text/ch.xhtml#road\">Дорога к морю</a></li></ol></nav></body></html>".into()),
            ("OPS/text/ch.xhtml",format!("<html><body><h1 id=\"morning\">Открытое окно</h1><p>Утром город был особенно тихим. На столе лежала раскрытая книга.</p><img src=\"../images/cover.png\" alt=\"Геометрическая иллюстрация\"/><p>{}</p><h2 id=\"road\">Дорога к морю</h2><p>Впереди новая глава.</p></body></html>","За окном медленно светлело небо. ".repeat(80)))];
        for (name, text) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.start_file(
            "OPS/images/cover.png",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(png.get_ref()).unwrap();
        zip.finish().unwrap();
        let b = books::import(&path).unwrap();
        assert!(b.cover.is_some());
        assert_eq!(b.toc.len(), 2);
        assert_eq!(b.toc[1].title, "Дорога к морю");
        assert!(b.toc[1].offset > b.toc[0].offset);
        let c = &b.chapters[0];
        assert_eq!(c.images.len(), 1);
        assert_eq!(c.text.chars().nth(c.images[0].offset), Some('\u{fffc}'));
        assert_eq!(c.images[0].data, b.cover.unwrap());
        assert!(b.source.is_some());
    }
    #[test]
    fn fb2_cover_and_named_sections() {
        let folder = PathBuf::from(format!("target/test-fixtures/{}", rand::random::<u64>()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("pictures.fb2");
        fs::write(&path,r##"<FictionBook xmlns:l="urn:test"><description><title-info><book-title>Образец</book-title><coverpage><image l:href="#art"/></coverpage></title-info></description><body><section><title><p>Первая глава</p></title><p>До картинки</p><image l:href="#art"/><p>После</p><section><title><p>Вложенная глава</p></title><p>Другой текст</p></section></section></body><binary id="art">YWJj</binary></FictionBook>"##).unwrap();
        let b = books::import(&path).unwrap();
        assert_eq!(b.cover.as_deref(), Some("YWJj"));
        assert_eq!(b.chapters[0].title, "Первая глава");
        assert_eq!(b.chapters[1].title, "Вложенная глава");
        let c = &b.chapters[0];
        assert_eq!(c.text.chars().nth(c.images[0].offset), Some('\u{fffc}'));
        assert!(!c.text.contains("Другой текст"));
    }
    #[test]
    fn deletion_only_original_unchanged_source() {
        let folder = PathBuf::from(format!("target/test-fixtures/{}", rand::random::<u64>()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("deletion.txt");
        fs::write(&path, "Книга").unwrap();
        let b = books::import(&path).unwrap();
        fs::write(&path, "Изменена").unwrap();
        assert!(delete_book_source(&b).is_err());
        assert!(path.exists());
        fs::write(&path, "Книга").unwrap();
        delete_book_source(&b).unwrap();
        assert!(!path.exists());
        let old: Book=serde_json::from_str(r#"{"id":"x","title":"old","author":"a","format":"TXT","chapters":[{"title":"Глава 1","text":"text"}]}"#).unwrap();
        assert!(old.source.is_none());
        assert!(old.chapters[0].images.is_empty());
        assert!(delete_book_source(&old).is_err());
    }
}

/// Local time of day as "14:05".
fn clock_text() -> String {
    let seconds = (now() as i64 + local_offset()).rem_euclid(86_400);
    format!("{:02}:{:02}", seconds / 3_600, seconds % 3_600 / 60)
}
