//! What the app sees of the clouds: signing in to Google with a short code and to Dropbox with its page, the exchange with one of them or with
//! both, and the books that lie there. Tokens are kept by the app in the Android Keystore and come along with every call.
use crate::{card, own_places, said, trouble, BookCard, OrbitError, OrbitLibrary, Outcome, PlaceLeft, Said, REMOTE};
use orbit_core::{
    books,
    cloud::{self, Asked},
    drive::{self, Drive, Polled},
    dropbox::{self, Dropbox},
    partner::{Contents, File, Kind, Partner},
    trouble::{Code, Trouble},
};
use std::sync::{Arc, Mutex};

#[derive(uniffi::Object)]
pub struct BookUpdate {
    pending: Mutex<Option<orbit_core::edition::Replacement>>,
    client: Option<Arc<Dropbox>>,
    device: String,
}

#[derive(uniffi::Record)]
pub struct UpdateDetails {
    pub title: String,
    pub size: u64,
    pub changed: bool,
    pub publish: bool,
}

#[uniffi::export]
impl BookUpdate {
    pub fn details(&self) -> Outcome<UpdateDetails> {
        let pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let update = pending.as_ref().ok_or_else(|| Trouble::new(Code::ChangedSince))?;
        Ok(UpdateDetails { title: update.title().into(), size: update.size(), changed: update.text_changed(), publish: update.publishes() })
    }
}

/// Which cloud.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum CloudKind {
    Dropbox,
    Drive,
}

impl From<Kind> for CloudKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Dropbox => Self::Dropbox,
            Kind::Drive => Self::Drive,
        }
    }
}

impl From<CloudKind> for Kind {
    fn from(kind: CloudKind) -> Self {
        match kind {
            CloudKind::Dropbox => Self::Dropbox,
            CloudKind::Drive => Self::Drive,
        }
    }
}

// ---- signing in ------------------------------------------------------------------------------------------------------------------------

/// Where the books are in Dropbox.
#[derive(Clone, uniffi::Record)]
pub struct CloudConfig {
    pub app_key: String,
    pub root: String,
    /// A local stand-in for Dropbox (`http://127.0.0.1:…`), for checks.
    pub test_server: Option<String>,
    /// Exchange positions with Moon+ Reader through its .po files.
    pub moon: bool,
}

impl CloudConfig {
    fn core(&self) -> dropbox::Config {
        dropbox::Config {
            app_key: self.app_key.trim().to_owned(),
            root: self.root.trim().to_owned(),
            enabled: true,
            test_server: there(&self.test_server),
            moon: self.moon,
        }
    }
}

/// The client of our Google project that the app is.
#[derive(Clone, uniffi::Record)]
pub struct GoogleClient {
    pub id: String,
    pub secret: String,
    /// A local stand-in for Google, for checks.
    pub test_server: Option<String>,
}

impl GoogleClient {
    fn core(&self) -> drive::Config {
        drive::Config { client_id: self.id.trim().to_owned(), client_secret: self.secret.trim().to_owned(), test_server: there(&self.test_server) }
    }
}

fn there(server: &Option<String>) -> Option<String> {
    server.clone().filter(|address| !address.trim().is_empty())
}

#[derive(uniffi::Record)]
pub struct LoginStart {
    /// The page where the reader allows access and gets a code.
    pub url: String,
    /// Secret of this attempt, for `dropbox_finish_login`.
    pub verifier: String,
}

/// Opens the sign-in page of Dropbox (code flow, no redirect needed).
#[uniffi::export]
pub fn dropbox_begin_login(config: CloudConfig) -> Outcome<LoginStart> {
    let login = dropbox::begin_login_with(&config.core())?;
    Ok(LoginStart { url: login.url, verifier: login.verifier })
}

/// Exchanges the code from the sign-in page for a refresh token.
#[uniffi::export]
pub fn dropbox_finish_login(config: CloudConfig, verifier: String, code: String) -> Outcome<String> {
    Ok(dropbox::finish_login_with(&config.core(), &verifier, &code)?)
}

/// A code for Google that is typed on a page, here or on another device, while the app asks from time to time whether that is done.
#[derive(uniffi::Record)]
pub struct ShortCode {
    /// To be shown as it is, large and small letters matter.
    pub code: String,
    pub page: String,
    /// The secret half, for `google_poll_login`.
    pub device: String,
    /// Seconds between two questions, and how many the code is good for.
    pub every: u32,
    pub lasts: u32,
}

#[derive(uniffi::Enum)]
pub enum CodeAnswer {
    /// Not yet: ask again after `every` seconds.
    Waiting,
    /// Not yet, and from now on ask five seconds less often.
    Slower,
    Denied,
    /// The code was not used in time.
    Over,
    /// The refresh token.
    In { refresh: String },
}

#[uniffi::export]
pub fn google_begin_login(client: GoogleClient) -> Outcome<ShortCode> {
    let short = drive::begin_device(&client.core())?;
    let seconds = |count: u64| count.min(86_400) as u32;
    Ok(ShortCode { code: short.code, page: short.page, device: short.device, every: seconds(short.every), lasts: seconds(short.lasts) })
}

#[uniffi::export]
pub fn google_poll_login(client: GoogleClient, device: String) -> Outcome<CodeAnswer> {
    Ok(match drive::poll_device(&client.core(), &device)? {
        Polled::Waiting => CodeAnswer::Waiting,
        Polled::Slower => CodeAnswer::Slower,
        Polled::Denied => CodeAnswer::Denied,
        Polled::Over => CodeAnswer::Over,
        Polled::In(refresh) => CodeAnswer::In { refresh },
    })
}

// ---- the way in ------------------------------------------------------------------------------------------------------------------------

/// How to get into a cloud that somebody is signed in to. Never for a log: Kotlin prints what is in it.
#[derive(Clone, uniffi::Enum)]
pub enum Door {
    Dropbox { config: CloudConfig, refresh: String },
    Drive { client: GoogleClient, refresh: String },
}

impl Door {
    fn kind(&self) -> Kind {
        match self {
            Self::Dropbox { .. } => Kind::Dropbox,
            Self::Drive { .. } => Kind::Drive,
        }
    }

    /// Another one when anything about it is.
    fn mark(&self) -> String {
        let all = match self {
            Self::Dropbox { config, refresh } => format!("{}\n{}\n{:?}\n{refresh}", config.app_key, config.root, there(&config.test_server)),
            Self::Drive { client, refresh } => format!("{}\n{}\n{:?}\n{refresh}", client.id, client.secret, there(&client.test_server)),
        };
        books::digest(all.as_bytes())
    }
}

/// The sessions that are open, and by which door. They renew their access themselves.
#[derive(Default)]
pub struct Sessions {
    dropbox: Mutex<Option<(String, Arc<Dropbox>)>>,
    drive: Mutex<Option<(String, Arc<Drive>)>>,
}

/// What was opened by that door before, or a new one.
fn kept<T>(slot: &Mutex<Option<(String, Arc<T>)>>, mark: String, open: impl FnOnce() -> Result<T, Trouble>) -> Result<Arc<T>, Trouble> {
    let mut slot = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, session)) = slot.as_ref().filter(|(known, _)| *known == mark) {
        return Ok(session.clone());
    }
    let session = Arc::new(open()?);
    *slot = Some((mark, session.clone()));
    Ok(session)
}

/// An open session.
enum Way {
    Dropbox { client: Arc<Dropbox>, moon: bool },
    Drive(Arc<Drive>),
}

impl Way {
    fn partner(&self) -> &dyn Partner {
        match self {
            Self::Dropbox { client, .. } => &**client,
            Self::Drive(client) => &**client,
        }
    }

    /// Who speaks with Moon+ Reader, if that is wanted.
    fn moon(&self) -> Option<&Dropbox> {
        match self {
            Self::Dropbox { client, moon: true } => Some(client),
            _ => None,
        }
    }
}

impl OrbitLibrary {
    fn way(&self, door: &Door) -> Result<Way, Trouble> {
        match door {
            Door::Dropbox { config, refresh } if !refresh.trim().is_empty() => {
                let client = kept(&self.sessions.dropbox, door.mark(), || Dropbox::open(&config.core(), refresh))?;
                Ok(Way::Dropbox { client, moon: config.moon })
            }
            Door::Drive { client, refresh } if !refresh.trim().is_empty() => {
                let device = self.shelf().device().to_owned();
                let google = client.core();
                Ok(Way::Drive(kept(&self.sessions.drive, door.mark(), || Drive::open(&google, drive::renewing(&google, refresh)?, &device))?))
            }
            _ => Err(door.kind().trouble(Code::SignedOut).because("no token was kept")),
        }
    }

    /// The doors that open, and why the others do not: a folder of Dropbox that is none must not keep anybody from Google Drive.
    fn ways(&self, doors: &[Door]) -> (Vec<Way>, Vec<(Kind, Result<(), Trouble>)>) {
        let (mut ways, mut shut) = (Vec::new(), Vec::new());
        for door in doors {
            match self.way(door) {
                Ok(way) => ways.push(way),
                Err(trouble) => shut.push((door.kind(), Err(trouble))),
            }
        }
        (ways, shut)
    }

    /// The same when at least one has to open.
    fn some_ways(&self, doors: &[Door]) -> Outcome<Vec<Way>> {
        let (ways, shut) = self.ways(doors);
        match shut.into_iter().find_map(|(_, why)| why.err()) {
            Some(trouble) if ways.is_empty() => Err(trouble.into()),
            _ => Ok(ways),
        }
    }

    fn covers(&self) -> cloud::Covers {
        cloud::Covers::new(&self.dir.join(REMOTE))
    }
}

// ---- the exchange ----------------------------------------------------------------------------------------------------------------------

/// How it went with one cloud; None: it has everything, and we have everything of it.
#[derive(uniffi::Record)]
pub struct CloudEnd {
    pub cloud: CloudKind,
    pub trouble: Option<Said>,
}

fn end((cloud, result): (Kind, Result<(), Trouble>)) -> CloudEnd {
    CloudEnd { cloud: cloud.into(), trouble: result.err().map(trouble) }
}

#[derive(uniffi::Record)]
pub struct Exchange {
    /// Every cloud that was asked, in the order of the doors. What went wrong stands here and not in `log`.
    pub ends: Vec<CloudEnd>,
    /// What else has happened, a line each: Moon+ Reader, files that nobody can read.
    pub log: Vec<Said>,
    /// Books whose position was replaced by another device or Moon+ Reader.
    pub moved: Vec<String>,
    /// The places this device was at before, for "stay here".
    pub replaced: Vec<PlaceLeft>,
    /// Everything that had to reach the clouds got there.
    pub complete: bool,
}

#[uniffi::export]
impl OrbitLibrary {
    /// One round with every cloud that somebody is signed in to: news of the one reach the other at once. `resting` are those that are left out
    /// this time though somebody is signed in to them; pages wait for them. `current` is the book being read; its position is offered to Moon+
    /// Reader when it moved. A cloud that fails stops nobody.
    pub fn exchange(&self, doors: Vec<Door>, resting: Vec<CloudKind>, current: Option<String>) -> Exchange {
        let (ways, shut) = self.ways(&doors);
        let partners: Vec<&dyn Partner> = ways.iter().map(Way::partner).collect();
        let resting: Vec<Kind> = resting.into_iter().map(Into::into).chain(shut.iter().map(|(kind, _)| *kind)).collect();
        let round = if partners.is_empty() {
            cloud::Round::default()
        } else {
            let asked = Asked { partners: &partners, resting: &resting, moon: ways.iter().find_map(Way::moon) };
            cloud::exchange(&self.shelf, &asked, current.as_deref())
        };
        Exchange {
            complete: round.complete && shut.is_empty(),
            ends: round.ends.into_iter().chain(shut).map(end).collect(),
            log: round.log.into_iter().map(said).collect(),
            moved: round.moved,
            replaced: own_places(self.shelf().device(), round.replaced),
        }
    }

    /// Whether something read here has not reached this cloud yet.
    pub fn owes(&self, cloud: CloudKind) -> bool {
        self.shelf().owes(cloud.into())
    }

    /// Whether a page turned now has to wait until this cloud has answered: not when it has been silent for a day.
    pub fn waits_for(&self, cloud: CloudKind) -> bool {
        self.shelf().waits_for(cloud.into())
    }

    /// Somebody has signed out here: what this cloud was told is forgotten. Books, places and hours stay, here and there. With the `last` one
    /// there is nobody any more whom a page could wait for: all of them count.
    pub fn left_cloud(&self, cloud: CloudKind, last: bool) -> Outcome<()> {
        match cloud {
            CloudKind::Dropbox => *self.sessions.dropbox.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None,
            CloudKind::Drive => *self.sessions.drive.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None,
        }
        let mut shelf = self.shelf();
        shelf.left(cloud.into())?;
        if last {
            shelf.count_all_pages()?;
        }
        Ok(())
    }

    /// The address of the account behind the door of Google, for the settings; empty when Google does not say it. Not for a log.
    pub fn google_account(&self, door: Door) -> Outcome<String> {
        match self.way(&door)? {
            Way::Drive(client) => client.person().map(|person| if person.email.is_empty() { person.name } else { person.email }).map_err(Into::into),
            Way::Dropbox { .. } => Ok(String::new()),
        }
    }
}

// ---- books -----------------------------------------------------------------------------------------------------------------------------

/// One of the files that are a book, and where it lies.
#[derive(Clone, uniffi::Record)]
pub struct RemotePlace {
    pub cloud: CloudKind,
    /// The name in the folder of Dropbox, the id in Google Drive.
    pub key: String,
    pub name: String,
    pub size: u64,
    /// Another one when the contents are.
    pub version: String,
    pub sha256: Option<String>,
    /// The hash that Dropbox gives to these contents.
    pub hash: Option<String>,
    /// Seconds since 1970, 0 when nobody knows.
    #[uniffi(default = 0)]
    pub modified: u64,
}

impl RemotePlace {
    fn file(&self) -> File {
        File {
            cloud: self.cloud.into(),
            key: self.key.clone(),
            name: self.name.clone(),
            size: self.size,
            version: self.version.clone(),
            contents: Contents { sha256: self.sha256.clone(), dropbox: self.hash.clone() },
            modified: self.modified,
        }
    }

    fn of(file: File) -> Self {
        Self {
            cloud: file.cloud.into(),
            key: file.key,
            name: file.name,
            size: file.size,
            version: file.version,
            sha256: file.contents.sha256,
            hash: file.contents.dropbox,
            modified: file.modified,
        }
    }
}

/// A book that lies in at least one cloud.
#[derive(Clone, uniffi::Record)]
pub struct RemoteBook {
    /// By what the app calls it: the name of the file in Dropbox, or "drive:" and the id of one that lies in Google Drive alone.
    pub key: String,
    /// The name of the first file.
    pub name: String,
    pub size: u64,
    /// Every file that is this book, the first is asked first. Never empty in a list of `remote_books`.
    pub places: Vec<RemotePlace>,
    /// The book on this shelf with the same contents, if any.
    pub book_id: Option<String>,
}

impl RemoteBook {
    fn files(&self) -> Vec<File> {
        self.places.iter().map(RemotePlace::file).collect()
    }
}

/// Title, author, series and cover of a book in a cloud.
#[derive(uniffi::Record)]
pub struct RemotePeek {
    pub title: String,
    pub author: String,
    pub series: Option<String>,
    pub series_index: Option<f32>,
    pub cover_path: Option<String>,
    /// It is no book at all: a zip file without one in it, or with several.
    #[uniffi(default = false)]
    pub other: bool,
}

impl From<cloud::Peek> for RemotePeek {
    fn from(peek: cloud::Peek) -> Self {
        Self {
            title: peek.title,
            author: peek.author,
            series: peek.series,
            series_index: peek.series_index,
            cover_path: peek.cover.map(|p| p.to_string_lossy().into_owned()),
            other: peek.other,
        }
    }
}

/// What lies in the clouds, and how it went with each of them.
#[derive(uniffi::Record)]
pub struct RemoteList {
    pub books: Vec<RemoteBook>,
    pub ends: Vec<CloudEnd>,
    pub updates: Vec<EditionOffer>,
}

#[derive(uniffi::Record)]
pub struct EditionOffer {
    pub id: String,
    pub version: String,
    pub size: u64,
    pub deferred: bool,
}

/// How much of a book has come or gone; answering false stops it.
#[uniffi::export(with_foreign)]
pub trait Watcher: Send + Sync {
    fn told(&self, done: u64, size: u64) -> bool;
}

#[uniffi::export]
impl OrbitLibrary {
    /// Every book in the clouds, a book that lies in both of them once. `known` is the list as it was: of a cloud that does not answer its
    /// books stay as they were known.
    pub fn remote_books(&self, doors: Vec<Door>, known: Vec<RemoteBook>) -> Outcome<RemoteList> {
        let (ways, mut ends) = self.ways(&doors);
        // A cloud that takes its time does not hold up the other.
        let mut answers: Vec<(Kind, Result<Vec<File>, Trouble>)> = std::thread::scope(|scope| {
            let asked: Vec<_> = ways.iter().map(|way| (way.partner().kind(), scope.spawn(|| cloud::remote_books(way.partner())))).collect();
            let answer = |(kind, thread): (Kind, std::thread::ScopedJoinHandle<'_, Result<Vec<File>, Trouble>>)| {
                (kind, thread.join().unwrap_or_else(|_| Err(kind.trouble(Code::Inner).because("the list broke down"))))
            };
            asked.into_iter().map(answer).collect()
        });
        answers.extend(ends.drain(..).filter_map(|(kind, why)| Some((kind, Err(why.err()?)))));
        let mut lists = Vec::new();
        let mut updates = Vec::new();
        let mut shelf = self.shelf();
        for (kind, answer) in answers {
            ends.push((kind, answer.as_ref().map(|_| ()).map_err(Clone::clone)));
            lists.push(match answer {
                Ok(mut files) => {
                    cloud::follow_names(&mut shelf, &files)?;
                    for (id, file, deferred) in shelf.edition_offers(&files) {
                        files.retain(|f| f.key != file.key);
                        updates.push(EditionOffer { id, version: file.version, size: file.size, deferred });
                    }
                    files
                }
                Err(_) => known.iter().flat_map(|book| book.files()).filter(|file| file.cloud == kind).collect(),
            });
        }
        let mut here = shelf.by_contents();
        for entry in shelf.books() {
            for digest in std::iter::once(&entry.id).chain(&entry.editions) {
                here.insert(digest.clone(), entry.id.clone());
            }
        }
        let books = cloud::together(lists, &shelf, &Kind::ALL).into_iter().map(|remote| {
            let first = remote.places.iter().find(|file| file.cloud == Kind::Dropbox);
            let key = first.map(|file| file.key.clone()).or_else(|| remote.places.first().map(|file| format!("drive:{}", file.key)));
            RemoteBook {
                key: key.unwrap_or_else(|| remote.name.clone()),
                book_id: [&remote.contents.sha256, &remote.contents.dropbox].into_iter().flatten().find_map(|hash| here.get(hash)).cloned(),
                name: remote.name,
                size: remote.size,
                places: remote.places.into_iter().map(RemotePlace::of).collect(),
            }
        });
        Ok(RemoteList { books: books.collect(), ends: ends.into_iter().map(end).collect(), updates })
    }

    pub fn defer_update(&self, id: String, version: String) -> Outcome<()> {
        Ok(self.shelf().defer_edition(&id, &version)?)
    }

    /// What is already known of a book in a cloud, without the network.
    pub fn remote_known(&self, book: RemoteBook) -> Option<RemotePeek> {
        let covers = self.covers();
        book.files().iter().find_map(|file| covers.known(file)).map(Into::into)
    }

    /// Title, author, series and cover of a book in a cloud; reads only the parts of the file it needs and keeps the result.
    pub fn remote_peek(&self, doors: Vec<Door>, book: RemoteBook) -> Outcome<RemotePeek> {
        let (ways, covers) = (self.some_ways(&doors)?, self.covers());
        let mut first = None;
        for file in book.files() {
            let Some(way) = ways.iter().find(|way| way.partner().kind() == file.cloud) else { continue };
            match covers.fetch(way.partner(), &file) {
                Ok(peek) => return Ok(peek.into()),
                Err(trouble) => first = first.or(Some(trouble)),
            }
        }
        Err(first.unwrap_or_else(|| Trouble::new(Code::SignedOut).because("nobody is signed in where this book lies")).into())
    }

    pub fn preview_update(&self, id: String, door: Option<Door>, name: String, bytes: Option<Vec<u8>>) -> Outcome<Arc<BookUpdate>> {
        let client = match door.as_ref().map(|d| self.way(d)).transpose()? {
            Some(Way::Dropbox { client, .. }) => Some(client),
            _ => None,
        };
        let update = orbit_core::edition::Replacement::prepare(&self.shelf, &id, client.as_deref(), bytes.map(|b| (name.as_str(), b)))?;
        Ok(Arc::new(BookUpdate { pending: Mutex::new(Some(update)), client, device: self.device() }))
    }

    pub fn apply_update(&self, update: Arc<BookUpdate>) -> Outcome<String> {
        if self.device() != update.device {
            return Err(Trouble::new(Code::ChangedSince).into());
        }
        let pending = update.pending.lock().unwrap_or_else(|e| e.into_inner()).take().ok_or_else(|| Trouble::new(Code::ChangedSince))?;
        let previous = pending.id().to_owned();
        let entry = pending.confirm(&self.shelf, update.client.as_deref())?;
        let mut words = self.words.lock().unwrap_or_else(|e| e.into_inner());
        words.remove(&previous);
        words.remove(&entry.id);
        Ok(entry.id)
    }

    /// Fetches a book onto the shelf from the first place that gives it.
    pub fn download_remote(&self, doors: Vec<Door>, book: RemoteBook, watcher: Option<Arc<dyn Watcher>>) -> Outcome<BookCard> {
        let ways = self.some_ways(&doors)?;
        let partners: Vec<&dyn Partner> = ways.iter().map(Way::partner).collect();
        let entry = cloud::fetch(&self.shelf, &partners, &book.files(), &mut |done, size| watcher.as_ref().is_none_or(|watcher| watcher.told(done, size)))?;
        let shelf = self.shelf();
        Ok(card(&shelf, &entry))
    }

    /// Saves the original file of a book in a cloud, so that the other devices can open it. The name it has there is told.
    pub fn upload_book(&self, door: Door, id: String, watcher: Option<Arc<dyn Watcher>>) -> Outcome<String> {
        let way = self.way(&door)?;
        Ok(cloud::send(&self.shelf, way.partner(), &id, &mut |done, size| watcher.as_ref().is_none_or(|watcher| watcher.told(done, size)))?)
    }

    /// Text of a file of the app (such as "orbit-settings-v1.json") in a cloud, or None when it is not there.
    pub fn read_cloud_file(&self, door: Door, name: String) -> Outcome<Option<String>> {
        let way = self.way(&door)?;
        let Some((bytes, _)) = way.partner().app_file(&name)? else { return Ok(None) };
        let strange = |_| OrbitError::from(way.partner().kind().trouble(Code::Strange).because("a file of the app that is no text"));
        String::from_utf8(bytes).map(Some).map_err(strange)
    }

    /// Saves a file of the app in a cloud, replacing the old one.
    pub fn write_cloud_file(&self, door: Door, name: String, text: String) -> Outcome<()> {
        Ok(self.way(&door)?.partner().put_app_file(&name, text.into_bytes())?)
    }
}
