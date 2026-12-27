//! Google Drive as a `Partner`, and the ways to sign in to it.
//!
//! The apps ask for the scope `drive.file` alone: they see the files that one of them has made, and nothing else of a person's Drive. A file is its
//! id there. Two may have one name, and a person may rename and move them all, so a list never asks where a file lies; the folder "Orbit
//! Reader" is only the place for new ones. What a file is for us stands in its `appProperties`: `orbit` is "folder", "book", "progress" or "app",
//! and a book carries its hash of Dropbox as `dbx`.
//!
//! Drive writes over a file whatever became of it meanwhile. So every device has a progress file of its own, `orbit-progress-v1.<device>.json`,
//! reads those of all others and never writes to one of them.
use crate::{
    books,
    dropbox::{self, BOOK_LIMIT},
    partner::{dropbox_hash, epoch, Contents, File, Heard, Kind, Partner, Reply, Told, PAUSE, RESUMES},
    progress,
    session::{json, rest, Access, Renewing, Service, Session, BUSY_PAUSE},
    trouble::{Code, Trouble},
    Snapshot,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use reqwest::{blocking::Response, header::HeaderMap, StatusCode, Url};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::Read,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

const API: &str = "https://www.googleapis.com";
const TOKENS: &str = "https://oauth2.googleapis.com";
const ACCOUNTS: &str = "https://accounts.google.com";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

const FOLDER_NAME: &str = "Orbit Reader";
const FOLDER: &str = "application/vnd.google-apps.folder";
/// So begin the types of folders, shortcuts and Google's own documents: none of them has bytes that could be read.
const NO_BYTES: &str = "application/vnd.google-apps.";
/// So begins the name of every progress file.
const PROGRESS: &str = "orbit-progress-v1";
const SNAPSHOT_LIMIT: u64 = 8_000_000;
const APP_FILE_LIMIT: u64 = 1_000_000;

/// The lists we ask for. The stand-in knows these and no others.
const EVERYTHING: &str = "trashed = false";
const FOLDERS: &str = "trashed = false and mimeType = 'application/vnd.google-apps.folder' and appProperties has { key='orbit' and value='folder' }";
const ALL_PROGRESS: &str = "trashed = false and (name contains 'orbit-progress-v1' or appProperties has { key='orbit' and value='progress' })";
/// What is told of each file; without being asked Drive says only its name and its type.
const FIELDS: &str = "id,name,mimeType,size,modifiedTime,sha256Checksum,md5Checksum,trashed,appProperties";

/// Uploads go in pieces of a multiple of this, only the last one may differ.
const GRAIN: u64 = 256 * 1024;
/// The slowest upload still waited for, in bytes a second: half a megabit.
const SLOWEST_UPLOAD: u64 = 60_000;

fn trouble(code: Code) -> Trouble {
    Kind::Drive.trouble(code)
}

// ---------------------------------------------------------------- signing in

/// Which client of our Google project this program is. Both words come from the build of the app; they are never written anywhere, and nothing
/// here prints them.
#[derive(Clone, Default, PartialEq)]
pub struct Config {
    pub client_id: String,
    /// Google takes no sign-in without it, though a program on somebody's device cannot keep a secret.
    pub client_secret: String,
    /// A local server that stands in for Google in checks, such as
    /// `http://127.0.0.1:8787`. Only loopback addresses are accepted.
    pub test_server: Option<String>,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config").field("test_server", &self.test_server).finish_non_exhaustive()
    }
}

impl Config {
    /// One of Google's own addresses, or the local server in its place.
    fn place(&self, host: &str) -> Result<String, Trouble> {
        let local = dropbox::test_base(&dropbox::Config { test_server: self.test_server.clone(), ..Default::default() })?;
        Ok(local.unwrap_or_else(|| host.to_owned()))
    }

    /// Who gives out the tokens, for this client.
    fn service(&self) -> Result<Service, Trouble> {
        let (id, secret) = (self.client_id.trim(), self.client_secret.trim());
        if id.is_empty() || secret.is_empty() {
            return Err(trouble(Code::NoKey));
        }
        let address = format!("{}/token", self.place(TOKENS)?);
        Ok(Service { cloud: Kind::Drive, address, client_id: id.to_owned(), client_secret: Some(secret.to_owned()) })
    }
}

/// First half of the sign-in with a browser on this device (PKCE): the app listens on `redirect`, opens `url`, and the browser brings the code
/// there.
#[derive(Clone)]
pub struct Login {
    pub url: String,
    /// Where the browser is sent back to; Google wants to hear it once more with the code.
    pub redirect: String,
    /// Secret of this attempt.
    verifier: String,
    state: String,
}

/// What the browser brings.
#[derive(Clone, PartialEq)]
pub enum Brought {
    /// For `finish_login`.
    Code(String),
    /// The person does not want to, or may not.
    Denied,
    /// Nothing that belongs to this sign-in: the icon of a page, the answer to another attempt.
    Nothing,
}

fn random() -> String {
    let mut random = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut random);
    URL_SAFE_NO_PAD.encode(random)
}

/// `redirect` is `http://127.0.0.1:<port>`, any free port.
pub fn begin_login(config: &Config, redirect: &str) -> Result<Login, Trouble> {
    let service = config.service()?;
    let (verifier, state) = (random(), random());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse(&format!("{}/o/oauth2/v2/auth", config.place(ACCOUNTS)?)).map_err(|e| e.to_string())?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", service.client_id.as_str()),
        ("response_type", "code"),
        ("scope", SCOPE),
        ("redirect_uri", redirect),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
        ("state", &state),
    ]);
    Ok(Login { url: url.into(), redirect: redirect.to_owned(), verifier, state })
}

impl Login {
    /// Reads the address the browser asked this device for: `/?state=..&code=..`.
    pub fn brought(&self, target: &str) -> Brought {
        let Ok(url) = Url::parse("http://127.0.0.1/").and_then(|base| base.join(target)) else { return Brought::Nothing };
        let said = |name: &str| url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned());
        if said("state").as_ref() != Some(&self.state) {
            return Brought::Nothing;
        }
        match (said("code"), said("error")) {
            (Some(code), None) => Brought::Code(code),
            (_, Some(_)) => Brought::Denied,
            (None, None) => Brought::Nothing,
        }
    }
}

/// Exchanges the code for a refresh token. The caller keeps the token in the
/// secure storage of its platform; the core never stores it.
pub fn finish_login(config: &Config, login: &Login, code: &str) -> Result<String, Trouble> {
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.trim()),
        ("code_verifier", &login.verifier),
        ("redirect_uri", &login.redirect),
    ];
    let reply = config.service()?.ask(&crate::http::client()?, &form)?;
    refresh_token(&reply.map_err(|no| trouble(Code::CodeRefused).with("status", no.status).because(no.detail))?)
}

fn refresh_token(reply: &Value) -> Result<String, Trouble> {
    let token = reply["refresh_token"].as_str().map(str::to_owned);
    token.ok_or_else(|| trouble(Code::Strange).because("no refresh token"))
}

/// The sign-in without a browser on this device: a person opens `page` wherever he likes and types `code` there, while the app asks from time to
/// time whether it is done.
#[derive(Clone)]
pub struct ShortCode {
    /// To be shown as it is, large and small letters matter.
    pub code: String,
    pub page: String,
    /// The secret half, for `poll_device`.
    pub device: String,
    /// Seconds between two questions, and how many the code is good for.
    pub every: u64,
    pub lasts: u64,
}

#[derive(Clone, PartialEq)]
pub enum Polled {
    /// Not yet: ask again after `every` seconds. The same after trouble that `is_passing`.
    Waiting,
    /// Not yet, and from now on ask five seconds less often.
    Slower,
    Denied,
    /// The code was not used in time: begin anew.
    Over,
    /// The refresh token, for the secure storage of the platform.
    In(String),
}

pub fn begin_device(config: &Config) -> Result<ShortCode, Trouble> {
    // Here it is not asked for the secret.
    let service = Service { address: format!("{}/device/code", config.place(TOKENS)?), client_secret: None, ..config.service()? };
    let said = service.ask(&crate::http::client()?, &[("scope", SCOPE)])?;
    let said = said.map_err(|no| trouble(Code::CloudRefused).with("status", no.status).because(no.detail))?;
    let word = |name: &str| said[name].as_str().filter(|word| !word.is_empty()).map(str::to_owned);
    match (word("user_code"), word("verification_url"), word("device_code")) {
        (Some(code), Some(page), Some(device)) => {
            let seconds = |name: &str, usual| said[name].as_u64().filter(|seconds| *seconds > 0).unwrap_or(usual);
            Ok(ShortCode { code, page, device, every: seconds("interval", 5), lasts: seconds("expires_in", 1_800) })
        }
        _ => Err(trouble(Code::Strange).because("no short code")),
    }
}

/// `device` is that of the `ShortCode`.
pub fn poll_device(config: &Config, device: &str) -> Result<Polled, Trouble> {
    let no = match config.service()?.ask(&crate::http::client()?, &[("grant_type", DEVICE_GRANT), ("device_code", device)])? {
        Ok(reply) => return refresh_token(&reply).map(Polled::In),
        Err(no) => no,
    };
    match no.error.as_str() {
        "authorization_pending" => Ok(Polled::Waiting),
        "slow_down" => Ok(Polled::Slower),
        "access_denied" => Ok(Polled::Denied),
        "invalid_grant" | "expired_token" => Ok(Polled::Over),
        _ => Err(trouble(Code::CodeRefused).with("status", no.status).because(no.detail)),
    }
}

/// Access with the refresh token of either sign-in. It belongs to the client that asked for it, so `config` has to be the same.
pub fn renewing(config: &Config, refresh_token: &str) -> Result<Arc<dyn Access>, Trouble> {
    Ok(Arc::new(Renewing::new(config.service()?, refresh_token)?))
}

// ---------------------------------------------------------------- files

/// A file as a list tells of it.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    mime_type: String,
    /// A number in a string.
    #[serde(default)]
    size: String,
    #[serde(default)]
    modified_time: String,
    #[serde(default)]
    sha256_checksum: Option<String>,
    #[serde(default)]
    md5_checksum: Option<String>,
    #[serde(default)]
    trashed: bool,
    #[serde(default)]
    app_properties: BTreeMap<String, String>,
}

impl Item {
    fn size(&self) -> u64 {
        self.size.parse().unwrap_or_default()
    }

    /// What it is for us, see the beginning of this file.
    fn is(&self, what: &str) -> bool {
        self.app_properties.get("orbit").is_some_and(|orbit| orbit == what)
    }

    /// Any name will do that ends like a book: one with a slash or a colon is none that a disk would take, but it is no less a book.
    fn is_book(&self) -> bool {
        books::is_book(&self.name) && !self.mime_type.starts_with(NO_BYTES) && !self.is("progress") && !self.is("app")
    }

    /// By our mark or by the name: a person may change the one and not the other.
    fn is_progress(&self) -> bool {
        self.is("progress") || self.name.starts_with(PROGRESS) && self.name.ends_with(".json")
    }

    fn contents(&self) -> Contents {
        let follows = self.sha256_checksum.as_deref().and_then(|sha256| dropbox_hash(sha256, self.size()));
        Contents { dropbox: follows.or_else(|| self.app_properties.get("dbx").cloned()), sha256: self.sha256_checksum.clone() }
    }

    fn file(self) -> File {
        File {
            cloud: Kind::Drive,
            size: self.size(),
            contents: self.contents(),
            modified: epoch(&self.modified_time).unwrap_or(0),
            // Old files may lack the first; the last is another one also when only the name was changed.
            version: self.sha256_checksum.or(self.md5_checksum).unwrap_or(self.modified_time),
            key: self.id,
            name: self.name,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    files: Vec<Item>,
    #[serde(default)]
    next_page_token: Option<String>,
    #[serde(default)]
    incomplete_search: bool,
}

/// Why Drive said no.
fn refusal(reply: Response) -> Trouble {
    let status = reply.status().as_u16();
    let said: Value = reply.json().unwrap_or_default();
    let error = &said["error"];
    let reason = error["errors"][0]["reason"].as_str().unwrap_or_default();
    let code = match (status, reason) {
        (403, "userRateLimitExceeded" | "rateLimitExceeded") | (429 | 500..=599, _) => Code::Busy,
        (403, "storageQuotaExceeded") => Code::Full,
        // Deleted for good, or a file of somebody else.
        (404, _) | (403, "appNotAuthorizedToFile" | "insufficientFilePermissions") => Code::Vanished,
        (403, _) => Code::NoRight,
        _ => Code::CloudRefused,
    };
    let message: String = error["message"].as_str().unwrap_or_default().chars().take(240).collect();
    trouble(code).with("status", status).because(format!("{reason} {message}").trim())
}

/// Names of files are chosen by people, and stand between apostrophes in a question for a list.
fn quoted(name: &str) -> String {
    name.replace('\\', "\\\\").replace('\'', "\\'")
}

/// Begin and size of the whole out of `Content-Range: bytes 500-999/1234`.
fn range_of(headers: &HeaderMap) -> Option<(u64, u64)> {
    let (part, size) = headers.get("Content-Range")?.to_str().ok()?.strip_prefix("bytes ")?.split_once('/')?;
    Some((part.split_once('-')?.0.parse().ok()?, size.parse().ok()?))
}

/// The type of a book file, so that Drive shows it as one.
fn type_of(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default().to_lowercase().as_str() {
        "epub" => "application/epub+zip",
        "fb2" => "application/x-fictionbook+xml",
        "pdf" => "application/pdf",
        "cbz" => "application/vnd.comicbook+zip",
        "html" | "htm" => "text/html",
        "xhtml" => "application/xhtml+xml",
        "zip" => "application/zip",
        "txt" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

/// Where an upload goes: into a new file that is described by this, or into the file with this id in place of what is there.
enum Goal<'a> {
    New(&'a Value),
    Over(&'a str),
}

/// What became of an upload.
enum Sent {
    There,
    /// There is a file with this id already.
    Taken,
}

/// Whose Drive it is: for the settings, and to ask the system of a phone for the same account again. Nothing for a log.
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Person {
    #[serde(rename = "displayName")]
    pub name: String,
    #[serde(rename = "emailAddress")]
    pub email: String,
}

/// The answer to one piece of an upload.
enum Step {
    Done,
    Taken,
    /// So many bytes have arrived.
    Here(u64),
    /// Drive has forgotten this upload: begin anew.
    Lost(Trouble),
    /// Nobody knows how much of it has arrived.
    Unsure(Trouble),
}

/// A session of one sign-in on one device. It renews its access token itself, so it can be kept for as long as the app runs.
pub struct Drive {
    session: Session,
    base: String,
    device: String,
    /// The ids of the files this session has made or tried to make, by their contents or their name. The next try takes the same id: a file does
    /// not lie there twice when an answer was lost or a list does not show it yet.
    made: Mutex<BTreeMap<String, String>>,
}

impl Drive {
    /// Nothing is asked for before the first call, so there is a session also without a network. `device` is the id of this device in the
    /// statistics, `Shelf::device`.
    pub fn open(config: &Config, access: Arc<dyn Access>, device: &str) -> Result<Self, Trouble> {
        let base = config.place(API)?;
        // The local server is not a crowd that has to be spared.
        let pause = if base == API { BUSY_PAUSE } else { Duration::from_millis(20) };
        Ok(Self { session: Session::new(Kind::Drive, access, refusal, pause)?, base, device: device.to_owned(), made: Mutex::default() })
    }

    pub fn person(&self) -> Result<Person, Trouble> {
        let request = self.session.client.get(format!("{}/drive/v3/about", self.base)).query(&[("fields", "user(displayName,emailAddress)")]);
        let about: Value = json(Kind::Drive, self.session.ask(request, &[])?)?;
        serde_json::from_value(about["user"].clone()).map_err(|e| trouble(Code::Strange).because(e))
    }

    fn files(&self) -> String {
        format!("{}/drive/v3/files", self.base)
    }

    /// The address of a file. An id that is none, out of a damaged list, leads nowhere else.
    fn file(&self, id: &str) -> Result<String, Trouble> {
        if id.is_empty() || !id.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_')) {
            return Err(trouble(Code::Vanished).because("no id of a file"));
        }
        Ok(format!("{}/{id}", self.files()))
    }

    /// Everything a question finds, the oldest file first.
    fn list(&self, question: &str) -> Result<Vec<Item>, Trouble> {
        let fields = format!("nextPageToken,incompleteSearch,files({FIELDS})");
        let mut found = Vec::new();
        let mut next: Option<String> = None;
        loop {
            let mut query = vec![
                ("q", question),
                ("spaces", "drive"),
                ("corpora", "user"),
                ("orderBy", "createdTime"),
                ("pageSize", "1000"),
                ("fields", &fields),
            ];
            query.extend(next.as_deref().map(|token| ("pageToken", token)));
            let page: Page = json(Kind::Drive, self.session.ask(self.session.client.get(self.files()).query(&query), &[])?)?;
            if page.incomplete_search {
                return Err(trouble(Code::Busy).because("only a part of the files was looked through"));
            }
            found.extend(page.files);
            match page.next_page_token.filter(|token| !token.is_empty()) {
                None => return Ok(found),
                Some(token) if Some(&token) == next.as_ref() => return Err(trouble(Code::Strange).because("a list without an end")),
                token => next = token,
            }
        }
    }

    fn made(&self) -> MutexGuard<'_, BTreeMap<String, String>> {
        self.made.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The id for a file, before there is one; the same as the last time.
    fn new_id(&self, what: &str) -> Result<String, Trouble> {
        if let Some(id) = self.made().get(what) {
            return Ok(id.clone());
        }
        let query = [("count", "1"), ("space", "drive"), ("type", "files")];
        let request = self.session.client.get(format!("{}/generateIds", self.files())).query(&query);
        let reply: Value = json(Kind::Drive, self.session.ask(request, &[])?)?;
        let id = reply["ids"][0].as_str().ok_or_else(|| trouble(Code::Strange).because("no id for a new file"))?;
        // Somebody else may have been here meanwhile: both take the same one.
        Ok(self.made().entry(what.to_owned()).or_insert_with(|| id.to_owned()).clone())
    }

    /// What an earlier try has left under its id. None when it was thrown away since then: the next file gets another id.
    fn earlier(&self, what: &str, id: &str) -> Result<Option<Item>, Trouble> {
        let reply = self.session.ask(self.session.client.get(self.file(id)?).query(&[("fields", FIELDS)]), &[404])?;
        let item: Option<Item> = if reply.status() == StatusCode::NOT_FOUND { None } else { Some(json(Kind::Drive, reply)?) };
        let item = item.filter(|item| !item.trashed);
        if item.is_none() {
            self.made().remove(what);
        }
        Ok(item)
    }

    /// The folder for new files, the oldest one if two devices have made one at the same time. `known` is a list of everything.
    fn folder(&self, known: Option<&[Item]>) -> Result<String, Trouble> {
        let is_ours = |item: &&Item| item.is("folder") && item.mime_type == FOLDER;
        let found = match known {
            Some(known) => known.iter().find(is_ours).map(|item| item.id.clone()),
            None => self.list(FOLDERS)?.iter().find(is_ours).map(|item| item.id.clone()),
        };
        if let Some(id) = found {
            return Ok(id);
        }
        for _ in 0..2 {
            let id = self.new_id(FOLDER_NAME)?;
            let about = json!({"id": id, "name": FOLDER_NAME, "mimeType": FOLDER, "appProperties": {"orbit": "folder"}});
            let request = self.session.client.post(self.files()).query(&[("fields", "id")]).json(&about);
            if self.session.ask(request, &[409])?.status() != StatusCode::CONFLICT || self.earlier(FOLDER_NAME, &id)?.is_some() {
                return Ok(id);
            }
        }
        Err(trouble(Code::Strange).because("new ids are taken"))
    }

    /// The bytes of a small file, none when it is gone.
    fn fetch(&self, item: &Item, limit: u64) -> Result<Option<Vec<u8>>, Trouble> {
        let reply = match self.session.ask(self.session.client.get(self.file(&item.id)?).query(&[("alt", "media")]), &[]) {
            Ok(reply) => reply,
            Err(gone) if gone.code == Code::Vanished => return Ok(None),
            Err(other) => return Err(other),
        };
        let mut bytes = Vec::new();
        reply.take(limit + 1).read_to_end(&mut bytes).map_err(|e| trouble(Code::BrokenOff).because(e))?;
        if bytes.len() as u64 > limit {
            return Err(trouble(Code::CloudTooLarge));
        }
        Ok(Some(bytes))
    }

    fn put_in_the_bin(&self, id: &str) -> Result<(), Trouble> {
        self.session.ask(self.session.client.patch(self.file(id)?).query(&[("fields", "id")]).json(&json!({"trashed": true})), &[]).map(drop)
    }

    // ---- uploads: a beginning, which says where the pieces go, and then the pieces

    /// Where the pieces go; none when there is a file with this id already.
    fn begin(&self, goal: &Goal, kind: &str, size: u64) -> Result<Option<Url>, Trouble> {
        let files = format!("{}/upload/drive/v3/files", self.base);
        let request = match goal {
            Goal::New(about) => self.session.client.post(files).json(about),
            Goal::Over(id) => {
                self.file(id)?;
                self.session.client.patch(format!("{files}/{id}")).json(&json!({}))
            }
        };
        let request = request
            .query(&[("uploadType", "resumable"), ("fields", "id")])
            .header("X-Upload-Content-Type", kind)
            .header("X-Upload-Content-Length", size);
        let reply = self.session.ask(request, &[409])?;
        if reply.status() == StatusCode::CONFLICT {
            return Ok(None);
        }
        let way = reply.headers().get("Location").and_then(|way| Url::parse(way.to_str().ok()?).ok());
        // Every piece carries our token.
        way.filter(|way| self.is_google(way)).map(Some).ok_or_else(|| trouble(Code::Strange).because("no address for an upload"))
    }

    fn is_google(&self, way: &Url) -> bool {
        way.as_str().starts_with(&format!("{}/", self.base))
            || self.base == API && way.scheme() == "https" && way.host_str().is_some_and(|host| host.ends_with(".googleapis.com"))
    }

    /// Sends the bytes from `there` on, or none of them to hear how many have arrived. Trouble that is an error is final.
    fn step(&self, way: &Url, bytes: &[u8], there: Option<u64>) -> Result<Step, Trouble> {
        let size = bytes.len() as u64;
        // A bar that moves 32 times at least, and never more than so many requests for a large book.
        let piece = (size / 32).next_multiple_of(GRAIN).max(4 * GRAIN);
        let (range, body) = match there {
            Some(there) if there < size => {
                let end = (there + piece).min(size);
                (format!("bytes {there}-{}/{size}", end - 1), bytes[there as usize..end as usize].to_vec())
            }
            _ => (format!("bytes */{size}"), Vec::new()),
        };
        // The usual time-out covers the sending of the body too.
        let patience = Duration::from_secs(25 + body.len() as u64 / SLOWEST_UPLOAD);
        let reply = match self.session.send(self.session.client.put(way.clone()).timeout(patience).header("Content-Range", range).body(body)) {
            Ok(reply) => reply,
            Err(passing) if passing.is_passing() => return Ok(Step::Unsure(passing)),
            Err(last) => return Err(last),
        };
        match reply.status().as_u16() {
            200 | 201 => Ok(Step::Done),
            // Not all that was sent has to have been taken.
            308 => {
                let last = reply.headers().get("Range").and_then(|range| range.to_str().ok()?.rsplit('-').next()?.parse::<u64>().ok());
                Ok(Step::Here(last.map_or(0, |last| last.saturating_add(1)).min(size)))
            }
            409 => Ok(Step::Taken),
            _ => match self.session.refused(reply) {
                busy if busy.code == Code::Busy => Ok(Step::Unsure(busy)),
                last if matches!(last.code, Code::Full | Code::NoRight) => Err(last),
                other => Ok(Step::Lost(other)),
            },
        }
    }

    /// Sends contents in pieces. `told` hears how many bytes have arrived, and stops the upload by answering false. What breaks off is taken up
    /// again where it was; a file is there only when its last byte is.
    fn upload(&self, goal: &Goal, kind: &str, bytes: &[u8], told: &mut dyn FnMut(u64, u64) -> bool) -> Result<Sent, Trouble> {
        let size = bytes.len() as u64;
        let stopped = || trouble(Code::Stopped);
        if !told(0, size) {
            return Err(stopped());
        }
        // Without even a beginning the reader hears it at once.
        let Some(mut way) = self.begin(goal, kind, size)? else { return Ok(Sent::Taken) };
        // What has arrived as far as we know, and the most that ever had.
        let (mut there, mut best) = (Some(0), 0);
        let mut failures = 0;
        loop {
            let broken = match self.step(&way, bytes, there)? {
                Step::Done => {
                    told(size, size);
                    return Ok(Sent::There);
                }
                Step::Taken => return Ok(Sent::Taken),
                Step::Here(now) => {
                    if !told(now, size) {
                        return Err(stopped());
                    }
                    let asked = there.replace(now).is_none();
                    if now > best {
                        (best, failures) = (now, 0);
                        continue;
                    }
                    // The answer to a mere question.
                    if asked {
                        continue;
                    }
                    trouble(Code::BrokenOff).because("nothing of it arrives")
                }
                Step::Unsure(broken) => {
                    there = None;
                    broken
                }
                Step::Lost(broken) => {
                    match self.begin(goal, kind, size) {
                        Ok(Some(anew)) => way = anew,
                        Ok(None) => return Ok(Sent::Taken),
                        Err(passing) if passing.is_passing() => {}
                        Err(last) => return Err(last),
                    }
                    there = Some(0);
                    broken
                }
            };
            failures += 1;
            if failures == RESUMES {
                return Err(broken);
            }
            let pause = PAUSE.min(self.session.pause) * (1 << failures);
            if !rest(pause, &mut || told(there.unwrap_or(best), size)) {
                return Err(stopped());
            }
        }
    }

    /// Makes a file with contents. None: it is there now; otherwise what an earlier try has left there, which nobody had heard of. `what` tells
    /// this file from the others that are made here.
    fn make(&self, what: &str, folder: &str, name: &str, marks: &Value, bytes: &[u8], told: &mut dyn FnMut(u64, u64) -> bool) -> Result<Option<Item>, Trouble> {
        for _ in 0..2 {
            let id = self.new_id(what)?;
            let about = json!({"id": id, "name": name, "parents": [folder], "appProperties": marks});
            if let Sent::There = self.upload(&Goal::New(&about), type_of(name), bytes, told)? {
                return Ok(None);
            }
            if let Some(item) = self.earlier(what, &id)? {
                return Ok(Some(item));
            }
        }
        Err(trouble(Code::Strange).because("new ids are taken"))
    }

    /// Writes a small file of ours: over the one with the id `old`, or a new one when there is none.
    fn put(&self, name: &str, marks: &Value, old: Option<&str>, bytes: &[u8]) -> Result<(), Trouble> {
        let over = |id: &str| self.upload(&Goal::Over(id), type_of(name), bytes, &mut |_, _| true).map(drop);
        match old.map(over) {
            None => {}
            // Somebody has deleted it a moment ago.
            Some(Err(gone)) if gone.code == Code::Vanished => {}
            Some(done) => return done,
        }
        // What an earlier try has left says what was to be said then.
        match self.make(name, &self.folder(None)?, name, marks, bytes, &mut |_, _| true)? {
            Some(item) => over(&item.id),
            None => Ok(()),
        }
    }

    /// Of several files with this name the one written last.
    fn app_item(&self, name: &str) -> Result<Option<Item>, Trouble> {
        if !dropbox::filename(name) || !name.starts_with("orbit-") || name.starts_with(PROGRESS) {
            return Err(trouble(Code::BadName).with("name", name));
        }
        let found = self.list(&format!("{EVERYTHING} and name = '{}'", quoted(name)))?;
        Ok(found.into_iter().filter(|item| item.name == name).max_by(|a, b| a.modified_time.cmp(&b.modified_time)))
    }
}

impl Partner for Drive {
    fn kind(&self) -> Kind {
        Kind::Drive
    }

    fn books(&self) -> Result<Vec<File>, Trouble> {
        Ok(self.list(EVERYTHING)?.into_iter().filter(Item::is_book).map(Item::file).collect())
    }

    /// The answer does not say of which version the bytes are, only how many there are in all. A whole book is proven by its SHA-256.
    fn read(&self, file: &File, start: u64, len: Option<u64>) -> Result<Reply, Trouble> {
        let left = file.size.saturating_sub(start);
        let len = len.unwrap_or(left).min(left);
        if len == 0 {
            return Ok(Reply { start, size: file.size, body: Box::new(std::io::empty()) });
        }
        let mut request = self.session.client.get(self.file(&file.key)?).query(&[("alt", "media")]);
        if len < file.size {
            request = request.header("Range", format!("bytes={start}-{}", start + len - 1));
        }
        let reply = self.session.ask(request, &[416])?;
        let (start, size) = match reply.status() {
            StatusCode::PARTIAL_CONTENT => range_of(reply.headers()).ok_or_else(|| trouble(Code::Strange).because("a part without its place"))?,
            // It has become shorter than that.
            StatusCode::RANGE_NOT_SATISFIABLE => return Err(trouble(Code::Changed)),
            _ => (0, reply.content_length().unwrap_or(file.size)),
        };
        if size != file.size {
            return Err(trouble(Code::Changed));
        }
        Ok(Reply { start, size, body: Box::new(reply) })
    }

    fn put_book_with(&self, name: &str, bytes: Vec<u8>, told: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), Trouble> {
        // Any other name nobody would find again.
        if !books::is_book(name) || name.chars().any(char::is_control) {
            return Err(trouble(Code::BadName).with("name", name));
        }
        if bytes.len() as u64 > BOOK_LIMIT {
            return Err(trouble(Code::CloudTooLarge));
        }
        let ours = Contents::of(&bytes);
        let what = ours.sha256.clone().unwrap_or_default();
        let known = self.list(EVERYTHING)?;
        let same_name = |item: &Item| item.name.to_lowercase() == name.to_lowercase();
        // Under any name: a person may have given it another one.
        let is_this = |item: &Item| item.contents().is(&ours) || item.sha256_checksum.is_none() && same_name(item) && item.size() == bytes.len() as u64;
        if known.iter().any(|item| item.is_book() && is_this(item)) {
            return Ok(());
        }
        // Drive would take a second one with this name, but nobody could tell the two apart.
        let other = || trouble(Code::OtherFile).with("name", name);
        if known.iter().any(|item| item.is_book() && same_name(item)) {
            return Err(other());
        }
        let marks = json!({"orbit": "book", "dbx": ours.dropbox});
        match self.make(&what, &self.folder(Some(&known))?, name, &marks, &bytes, told)? {
            Some(item) if !is_this(&item) => {
                self.made().remove(&what);
                Err(other())
            }
            _ => Ok(()),
        }
    }

    fn app_file(&self, name: &str) -> Result<Option<(Vec<u8>, u64)>, Trouble> {
        let Some(item) = self.app_item(name)? else { return Ok(None) };
        let bytes = self.fetch(&item, APP_FILE_LIMIT)?;
        Ok(bytes.map(|bytes| (bytes, epoch(&item.modified_time).unwrap_or(0))))
    }

    fn put_app_file(&self, name: &str, bytes: Vec<u8>) -> Result<(), Trouble> {
        if bytes.len() as u64 > APP_FILE_LIMIT {
            return Err(trouble(Code::CloudTooLarge));
        }
        let old = self.app_item(name)?;
        self.put(name, &json!({"orbit": "app"}), old.as_ref().map(|item| item.id.as_str()), &bytes)
    }

    fn hear(&self, known: &BTreeSet<String>) -> Result<Heard, Trouble> {
        let own = progress_name(&self.device);
        let mut heard = Heard::default();
        for item in self.list(ALL_PROGRESS)?.into_iter().filter(Item::is_progress) {
            // Devices that agree have files with the same contents.
            let is_known = item.sha256_checksum.as_ref().is_some_and(|sha256| known.contains(sha256) || heard.listed.contains(sha256));
            heard.listed.extend(item.sha256_checksum.clone());
            let is_read = is_known || self.hear_one(&item, &mut heard)?;
            if item.name == own || item.is("progress") && item.app_properties.get("device") == Some(&self.device) {
                if is_read { &mut heard.own } else { &mut heard.own_broken }.push(item.file());
            }
        }
        Ok(heard)
    }

    fn tell(&self, snapshot: &Snapshot, heard: &Heard) -> Result<Told, Trouble> {
        let bytes = serde_json::to_vec(snapshot).map_err(|e| trouble(Code::Inner).because(e))?;
        if bytes.len() as u64 > SNAPSHOT_LIMIT {
            return Err(trouble(Code::CloudTooLarge));
        }
        let sha256 = books::digest(&bytes);
        let mut own = heard.own.iter();
        let old = own.next();
        if old.is_none_or(|old| old.contents.sha256.as_ref() != Some(&sha256)) {
            let marks = json!({"orbit": "progress", "device": self.device});
            self.put(&progress_name(&self.device), &marks, old.map(|old| old.key.as_str()), &bytes)?;
        }
        // What stood in the others was heard before this was written. One that stays is found again the next time.
        for twin in own.chain(&heard.own_broken) {
            let _ = self.put_in_the_bin(&twin.key);
        }
        Ok(Told::Saved(sha256))
    }
}

fn progress_name(device: &str) -> String {
    format!("{PROGRESS}.{device}.json")
}

impl Drive {
    /// Reads one progress file and says whether it could be. One that is damaged goes among the broken ones; an error means that nobody knows
    /// what it says.
    fn hear_one(&self, item: &Item, heard: &mut Heard) -> Result<bool, Trouble> {
        let broken = |code: Code, why: &dyn fmt::Display| trouble(code).because(format!("{}: {why}", item.name));
        if item.size() > SNAPSHOT_LIMIT {
            heard.broken.push(broken(Code::ProgressTooLarge, &item.size()));
            return Ok(false);
        }
        let Some(bytes) = self.fetch(item, SNAPSHOT_LIMIT)? else {
            // Deleted since the list was made.
            item.sha256_checksum.iter().for_each(|sha256| _ = heard.listed.remove(sha256));
            return Ok(true);
        };
        // Its device may have written it anew since then: what we have read counts.
        let sha256 = books::digest(&bytes);
        heard.listed.insert(sha256.clone());
        let snapshot = progress::decode_snapshot(&bytes);
        let is_read = snapshot.is_ok();
        match snapshot {
            Ok(snapshot) => heard.files.push((sha256, snapshot)),
            Err(why) => heard.broken.push(broken(why.code, &why.detail)),
        }
        Ok(is_read)
    }
}
