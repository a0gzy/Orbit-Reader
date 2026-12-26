//! Dropbox: signing in, its files, and what it is as a `Partner`. All devices write the places into one file there, so a write says which
//! revision it replaces. The `.po` files of Moon+ Reader are here too, beside the trait: no other cloud has them.
use crate::{
    books, cloud,
    http,
    moon::{BookVersion, Offered, Position},
    partner::{self, epoch, Contents, Heard, Kind, Partner, Reply, Told},
    progress,
    session::{json as json_of, Renewing, Service, Session, BUSY_PAUSE},
    trouble::{Code, Trouble},
    Snapshot,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use reqwest::{
    blocking::{RequestBuilder, Response},
    StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Display,
    io::Read,
    sync::Arc,
    time::Duration,
};

const API: &str = "https://api.dropboxapi.com";
const CONTENT: &str = "https://content.dropboxapi.com";
const SCOPES: &str = "files.metadata.read files.content.read files.content.write";
const SNAPSHOT_FILE: &str = "orbit-progress-v1.json";
const EDITIONS: &str = "orbit-editions-v1.json";
const SNAPSHOT_LIMIT: u64 = 8_000_000;
const APP_FILE_LIMIT: u64 = 1_000_000;
pub const BOOK_LIMIT: u64 = crate::books::MAX_BYTES;
/// The slowest upload still waited for, in bytes a second: half a megabit.
const SLOWEST_UPLOAD: u64 = 60_000;

pub fn trouble(code: Code) -> Trouble {
    Kind::Dropbox.trouble(code)
}

/// An answer that is not what it should be.
fn strange(why: impl Display) -> Trouble {
    trouble(Code::Strange).because(why)
}

/// An answer that began and came to no end.
fn broken_off(why: impl Display) -> Trouble {
    trouble(Code::BrokenOff).because(why)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub app_key: String,
    pub root: String,
    pub enabled: bool,
    /// A local server that stands in for Dropbox in checks, such as
    /// `http://127.0.0.1:8787`. Only loopback addresses are accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_server: Option<String>,
    /// Exchange positions with Moon+ Reader through its `.po` files. Off, only
    /// `orbit-progress-v1.json` is used, and Moon+ is left alone.
    #[serde(default = "yes")]
    pub moon: bool,
}

fn yes() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            app_key: String::new(),
            root: "/Apps/Books".into(),
            enabled: false,
            test_server: None,
            moon: true,
        }
    }
}

fn checked_key(key: &str) -> Result<&str, Trouble> {
    let key = key.trim();
    if key.is_empty() {
        return Err(trouble(Code::NoKey));
    }
    Ok(key)
}

/// First half of the sign-in with a code (PKCE without a redirect URI): the
/// reader opens `url`, approves access and copies the code Dropbox shows.
pub struct Login {
    pub url: String,
    /// Secret of this attempt; pass it to `finish_login` with the code.
    pub verifier: String,
}

pub fn begin_login(key: &str) -> Result<Login, Trouble> {
    begin_login_with(&Config {
        app_key: key.into(),
        ..Config::default()
    })
}

/// `begin_login` for a configuration, which may name a local test server.
pub fn begin_login_with(config: &Config) -> Result<Login, Trouble> {
    let mut login = begin_login_at(&config.app_key)?;
    if let Some(base) = test_base(config)? {
        login.url = login.url.replacen("https://www.dropbox.com", &base, 1);
    }
    Ok(login)
}

fn begin_login_at(key: &str) -> Result<Login, Trouble> {
    let key = checked_key(key)?;
    let mut random = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut random);
    let verifier = URL_SAFE_NO_PAD.encode(random);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = reqwest::Url::parse("https://www.dropbox.com/oauth2/authorize").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", key),
        ("response_type", "code"),
        ("token_access_type", "offline"),
        ("scope", SCOPES),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
    ]);
    Ok(Login {
        url: url.into(),
        verifier,
    })
}

/// Exchanges the code for a refresh token. The caller keeps the token in the
/// secure storage of its platform; the core never stores it.
pub fn finish_login(key: &str, verifier: &str, code: &str) -> Result<String, Trouble> {
    finish_login_with(
        &Config {
            app_key: key.into(),
            ..Config::default()
        },
        verifier,
        code,
    )
}

/// `finish_login` for a configuration, which may name a local test server.
pub fn finish_login_with(config: &Config, verifier: &str, code: &str) -> Result<String, Trouble> {
    let form = [("grant_type", "authorization_code"), ("code_verifier", verifier), ("code", code.trim())];
    let reply = service(config)?.ask(&http::client()?, &form)?;
    // Trouble at Dropbox itself is an error before this: it has not looked at the code then, and that one is still good.
    let reply = reply.map_err(|no| trouble(Code::CodeRefused).with("status", no.status).because(no.detail))?;
    reply["refresh_token"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| strange("no refresh token"))
}

/// Who gives out the tokens, for this configuration.
fn service(config: &Config) -> Result<Service, Trouble> {
    let address = format!("{}/oauth2/token", test_base(config)?.as_deref().unwrap_or(API));
    Ok(Service { cloud: Kind::Dropbox, address, client_id: checked_key(&config.app_key)?.to_owned(), client_secret: None })
}

/// The local test server of a configuration; anything but a loopback address
/// is refused, so a stored setting can never send tokens elsewhere.
pub fn test_base(config: &Config) -> Result<Option<String>, Trouble> {
    let Some(server) = config.test_server.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let url = reqwest::Url::parse(server).map_err(strange)?;
    if url.scheme() != "http" || !matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")) {
        return Err(strange("the test server has to be on this device, http://127.0.0.1:..."));
    }
    Ok(Some(server.trim_end_matches('/').to_owned()))
}

/// A file as Dropbox tells of it. Everybody else knows it as `partner::File`.
#[derive(Clone, Deserialize, Debug)]
struct File {
    #[serde(default)]
    id: String,
    name: String,
    #[serde(default)]
    path_display: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    rev: String,
    #[serde(default)]
    server_modified: String,
    #[serde(default)]
    content_hash: Option<String>,
}

impl File {
    fn known(self) -> partner::File {
        partner::File {
            cloud: Kind::Dropbox,
            key: if self.id.is_empty() { self.name.clone() } else { self.id },
            name: self.name,
            size: self.size,
            version: self.rev,
            contents: Contents { sha256: None, dropbox: self.content_hash },
            modified: epoch(&self.server_modified).unwrap_or(0),
        }
    }
}

/// A session of one sign-in. It renews its access token itself, so it can be
/// kept for as long as the app runs.
pub struct Dropbox {
    session: Session,
    root: String,
    /// Base address of a local test server instead of Dropbox.
    mock_base: Option<String>,
}

/// What came of writing the progress file.
pub enum SnapshotWrite {
    Saved,
    /// Another device wrote in between: that, if nobody tries again.
    Conflict(Trouble),
}

fn checked_root(root: &str) -> Result<&str, Trouble> {
    let root = root.trim().trim_end_matches('/');
    if !root.starts_with('/')
        || root.split('/').skip(1).any(|v| {
            v.is_empty()
                || v == "."
                || v == ".."
                || v.contains('\\')
                || v.chars().any(char::is_control)
        })
    {
        return Err(trouble(Code::BadFolder));
    }
    Ok(root)
}

pub fn filename(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

// Non-ASCII characters in Dropbox-API-Arg must be escaped as JSON UTF-16 units.
fn header_arg(value: &Value) -> String {
    let json = value.to_string();
    let mut ascii = String::with_capacity(json.len());
    for ch in json.chars() {
        if ch.is_ascii() {
            ascii.push(ch);
        } else {
            use std::fmt::Write;
            for unit in ch.encode_utf16(&mut [0; 2]) {
                let _ = write!(ascii, "\\u{unit:04x}");
            }
        }
    }
    ascii
}

/// The description of a file that comes with its contents.
fn file_of(reply: &Response) -> Result<File, Trouble> {
    let header = reply.headers().get("Dropbox-API-Result").ok_or_else(|| strange("a file without a description"))?;
    let known = header.to_str().ok().and_then(|text| serde_json::from_str(text).ok());
    known.ok_or_else(|| strange("the description of a file cannot be read"))
}

struct ApiError {
    status: StatusCode,
    summary: String,
}

impl ApiError {
    fn not_found(&self) -> bool {
        self.status == StatusCode::CONFLICT && self.summary.starts_with("path/not_found")
    }

    fn file_exists(&self) -> bool {
        self.status == StatusCode::CONFLICT && self.summary.starts_with("path/conflict/file")
    }

    /// The file is not at the revision the write was meant for.
    fn conflict(&self) -> bool {
        self.status == StatusCode::CONFLICT && self.summary.starts_with("path/conflict")
    }
}

impl From<ApiError> for Trouble {
    /// A no that nobody has an answer for, by the names Dropbox gives to its reasons.
    fn from(error: ApiError) -> Self {
        let says = |names: &[&str]| names.iter().any(|name| error.summary.contains(name));
        let status = error.status.as_u16();
        let code = match status {
            _ if says(&["insufficient_space"]) => Code::Full,
            403 => Code::NoRight,
            _ if says(&["missing_scope", "no_permission", "no_write_permission"]) => Code::NoRight,
            429 | 500.. => Code::Busy,
            _ if says(&["too_many_"]) => Code::Busy,
            _ => Code::CloudRefused,
        };
        trouble(code).with("status", status).because(error.summary)
    }
}

fn checked(r: Response) -> Result<Response, ApiError> {
    let status = r.status();
    if status.is_success() {
        return Ok(r);
    }
    let error = r.json::<Value>().unwrap_or_default();
    let summary = error["error_summary"].as_str().unwrap_or("no reason was given");
    Err(ApiError {
        status,
        summary: summary.chars().take(240).collect(),
    })
}

fn refusal(reply: Response) -> Trouble {
    checked(reply).map_or_else(Trouble::from, |_| strange("a yes that was taken for a no"))
}

pub fn content_hash(bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    for block in bytes.chunks(4 * 1024 * 1024) {
        digest.update(Sha256::digest(block));
    }
    format!("{:x}", digest.finalize())
}

impl Dropbox {
    /// A session with the refresh token obtained by `finish_login`. Nothing is asked for before the first call, so there is one also without
    /// a network.
    pub fn open(config: &Config, refresh_token: &str) -> Result<Self, Trouble> {
        let root = checked_root(&config.root)?.to_owned();
        let mock_base = test_base(config)?;
        let access = Arc::new(Renewing::new(service(config)?, refresh_token)?);
        // The local server is not a crowd that has to be spared.
        let pause = if mock_base.is_none() { BUSY_PAUSE } else { Duration::from_millis(20) };
        Ok(Self { session: Session::new(Kind::Dropbox, access, refusal, pause)?, root, mock_base })
    }

    /// `open`, and a first access token: whether Dropbox takes this sign-in is known then.
    pub fn connect(config: &Config, refresh_token: &str) -> Result<Self, Trouble> {
        let opened = Self::open(config, refresh_token)?;
        opened.session.enter()?;
        Ok(opened)
    }

    fn endpoint(&self, host: &str, method: &str) -> String {
        if let Some(mock_base) = &self.mock_base {
            return format!("{mock_base}/2/files/{method}");
        }
        format!("{host}/2/files/{method}")
    }

    fn rpc(&self, method: &str, args: Value) -> Result<Response, Trouble> {
        self.session.send(self.session.client.post(self.endpoint(API, method)).json(&args))
    }

    fn list(&self, path: &str) -> Result<Option<Vec<File>>, Trouble> {
        let res = self.rpc("list_folder", json!({"path":path,"recursive":false}))?;
        let mut page: Value = match checked(res) {
            Ok(r) => json_of(Kind::Dropbox, r)?,
            Err(e) if e.not_found() => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let mut files = Vec::new();
        loop {
            let entries = page["entries"]
                .as_array()
                .ok_or_else(|| strange("a list without entries"))?;
            for entry in entries.iter().filter(|v| v[".tag"] == "file") {
                files.push(serde_json::from_value(entry.clone()).map_err(strange)?);
            }
            if page["has_more"] != true {
                return Ok(Some(files));
            }
            let cursor = page["cursor"]
                .as_str()
                .ok_or_else(|| strange("a list that goes on without a cursor"))?;
            page = json_of(Kind::Dropbox, checked(self.rpc("list_folder/continue", json!({"cursor":cursor}))?)?)?;
        }
    }

    /// Everything in the folder of the books.
    fn folder(&self) -> Result<Vec<File>, Trouble> {
        self.list(&self.root)?
            .ok_or_else(|| trouble(Code::NoFolder).with("folder", &self.root))
    }

    /// The request for the contents of a file.
    fn asks_for(&self, path: &str) -> RequestBuilder {
        self.session.client.post(self.endpoint(CONTENT, "download")).header("Dropbox-API-Arg", header_arg(&json!({"path":path})))
    }

    fn download(&self, path: &str, limit: u64) -> Result<Option<(Vec<u8>, File)>, Trouble> {
        let res = match checked(self.session.send(self.asks_for(path))?) {
            Ok(r) => r,
            Err(e) if e.not_found() => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let meta = file_of(&res)?;
        if meta.size > limit {
            return Err(trouble(Code::CloudTooLarge));
        }
        let mut bytes = Vec::new();
        res.take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(broken_off)?;
        if bytes.len() as u64 != meta.size {
            return Err(strange(format!("{} bytes instead of {}", bytes.len(), meta.size)));
        }
        Ok(Some((bytes, meta)))
    }

    fn upload(&self, path: &str, mode: Value, bytes: Vec<u8>) -> Result<Response, Trouble> {
        let arg = json!({"path":path,"mode":mode,"autorename":false,"strict_conflict":true});
        // The usual time-out covers the sending of the body too: a book of many
        // megabytes would never get through a slow connection.
        let patience = Duration::from_secs(25 + bytes.len() as u64 / SLOWEST_UPLOAD);
        self.session.send(
            self.session
                .client
                .post(self.endpoint(CONTENT, "upload"))
                .timeout(patience)
                .header("Content-Type", "application/octet-stream")
                .header("Dropbox-API-Arg", header_arg(&arg))
                .body(bytes),
        )
    }

    pub fn upload_book(&self, name: &str, bytes: Vec<u8>) -> Result<(), Trouble> {
        if !filename(name) {
            return Err(trouble(Code::BadName).with("name", name));
        }
        let path = format!("{}/{name}", self.root);
        let hash = content_hash(&bytes);
        match checked(self.upload(&path, json!("add"), bytes)?) {
            Ok(_) => Ok(()),
            Err(e) if e.file_exists() => {
                let meta: File = json_of(Kind::Dropbox, checked(self.rpc("get_metadata", json!({"path":path}))?)?)?;
                if meta.content_hash.as_deref() == Some(hash.as_str()) {
                    Ok(())
                } else {
                    Err(trouble(Code::OtherFile).with("name", name))
                }
            }
            Err(e) => Err(e.into()),
        }
    }

    /// A replacement must still have the revision the reader agreed to replace.
    pub(crate) fn replace_book(&self, file: &partner::File, bytes: Vec<u8>) -> Result<(), Trouble> {
        if !filename(&file.name) || file.version.is_empty() || file.cloud != Kind::Dropbox {
            return Err(trouble(Code::Changed));
        }
        let path = format!("{}/{}", self.root, file.name);
        let mode = json!({".tag":"update","update":file.version});
        let expected = content_hash(&bytes);
        let reply = match checked(self.upload(&path, mode, bytes)?) {
            Err(error) if error.conflict() => return Err(trouble(Code::Changed)),
            other => other?,
        };
        let saved: File = json_of(Kind::Dropbox, reply)?;
        if saved.content_hash.as_deref() != Some(&expected) {
            return Err(trouble(Code::Changed));
        }
        Ok(())
    }

    pub(crate) fn editions(&self) -> Result<(BTreeMap<String, String>, Option<String>), Trouble> {
        let Some((bytes, file)) = self.download(&self.app_file_path(EDITIONS)?, APP_FILE_LIMIT)? else {
            return Ok((BTreeMap::new(), None));
        };
        let versions: BTreeMap<String, String> = serde_json::from_slice(&bytes).map_err(|e| strange(e.to_string()))?;
        if versions.iter().flat_map(|(a, b)| [a, b]).any(|hash| hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit())) {
            return Err(strange("invalid book edition"));
        }
        Ok((versions, Some(file.rev)))
    }

    /// Independent of progress-v1: an older client cannot erase these links. A retry
    /// after a lost response either sees our link or adds it to the latest catalogue.
    pub(crate) fn link_edition(&self, id: &str, digest: &str) -> Result<(), Trouble> {
        for _ in 0..4 {
            let (mut versions, rev) = self.editions()?;
            if versions.get(id).is_some_and(|owner| owner != id) || versions.get(digest).is_some_and(|owner| owner != id) {
                return Err(trouble(Code::Changed));
            }
            if versions.contains_key(digest) {
                return Ok(());
            }
            versions.insert(id.to_owned(), id.to_owned());
            versions.insert(digest.to_owned(), id.to_owned());
            let body = serde_json::to_vec(&versions).map_err(|e| strange(e.to_string()))?;
            if body.len() as u64 > APP_FILE_LIMIT {
                return Err(trouble(Code::CloudTooLarge));
            }
            let mode = rev.map_or(json!("add"), |rev| json!({".tag":"update","update":rev}));
            match checked(self.upload(&self.app_file_path(EDITIONS)?, mode, body)?) {
                Ok(_) => return Ok(()),
                Err(e) if e.conflict() => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err(trouble(Code::Rival))
    }

    fn app_file_path(&self, name: &str) -> Result<String, Trouble> {
        if !filename(name) || !name.starts_with("orbit-") || name == SNAPSHOT_FILE {
            return Err(trouble(Code::BadName).with("name", name));
        }
        Ok(format!("{}/{name}", self.root))
    }

    fn snapshot_file(&self) -> Result<Option<(Vec<u8>, File)>, Trouble> {
        self.download(&format!("{}/{SNAPSHOT_FILE}", self.root), SNAPSHOT_LIMIT)
    }

    pub fn read_snapshot(&self) -> Result<(Option<Snapshot>, Option<String>), Trouble> {
        let Some((data, file)) = self.snapshot_file()? else {
            return Ok((None, None));
        };
        Ok((Some(progress::decode_snapshot(&data)?), Some(file.rev)))
    }

    pub fn write_snapshot(
        &self,
        snapshot: &Snapshot,
        expected: Option<String>,
    ) -> Result<(), Trouble> {
        match self.try_write_snapshot(snapshot, expected)? {
            SnapshotWrite::Saved => Ok(()),
            SnapshotWrite::Conflict(rival) => Err(rival),
        }
    }

    /// `write_snapshot` that tells a write of another device from a failure,
    /// for callers that can read the new file and try again.
    pub fn try_write_snapshot(
        &self,
        snapshot: &Snapshot,
        expected: Option<String>,
    ) -> Result<SnapshotWrite, Trouble> {
        self.replace_snapshot(serde_json::to_vec(snapshot).map_err(|e| e.to_string())?, expected)
    }

    fn replace_snapshot(&self, body: Vec<u8>, expected: Option<String>) -> Result<SnapshotWrite, Trouble> {
        let mode = match expected {
            Some(rev) => json!({".tag":"update","update":rev}),
            None => json!("add"),
        };
        if body.len() as u64 > SNAPSHOT_LIMIT {
            return Err(trouble(Code::CloudTooLarge));
        }
        match checked(self.upload(&format!("{}/{SNAPSHOT_FILE}", self.root), mode, body)?) {
            Ok(_) => Ok(SnapshotWrite::Saved),
            Err(e) if e.conflict() => Ok(SnapshotWrite::Conflict(trouble(Code::Rival).because(e.summary))),
            Err(e) => Err(e.into()),
        }
    }

    fn moon_files(&self) -> Result<(Option<String>, BTreeMap<String, File>), Trouble> {
        let mut first_cache = None;
        let mut latest: BTreeMap<String, File> = BTreeMap::new();
        for folder in [".Moon%2B", ".Moon+"] {
            let path = format!("{}/{folder}/Cache", self.root);
            let Some(files) = self.list(&path)? else {
                continue;
            };
            if first_cache.is_none() {
                first_cache = Some(path.clone());
            }
            for mut file in files {
                let lower = file.name.to_lowercase();
                let Some(name) = lower.strip_suffix(".po") else {
                    continue;
                };
                if !filename(&file.name) {
                    continue;
                }
                file.path_display = format!("{path}/{}", file.name);
                if latest
                    .get(name)
                    .is_none_or(|prev| prev.server_modified < file.server_modified)
                {
                    latest.insert(name.into(), file);
                }
            }
        }
        Ok((first_cache, latest))
    }

    pub fn moon_positions(
        &self,
        names: &BTreeMap<String, BookVersion>,
        seen: &BTreeMap<String, String>,
    ) -> Result<Vec<MoonPosition>, Trouble> {
        if names.is_empty() {
            return Ok(vec![]);
        }
        let (_, files) = self.moon_files()?;
        let missing: Vec<_> = names
            .iter()
            .filter_map(|(name, book)| {
                let file = files.get(name)?;
                (seen.get(&book.id) != Some(&file.rev)).then_some((name, book, file))
            })
            .collect();
        if missing.is_empty() {
            return Ok(vec![]);
        }
        let available: BTreeMap<_, _> = self
            .folder()?
            .into_iter()
            .map(|file| (file.name.to_lowercase(), file))
            .collect();
        let mut positions = Vec::new();
        for (name, book, file) in missing {
            if let Some((bytes, meta)) = self.download(&file.path_display, 65_536)? {
                let position = std::str::from_utf8(&bytes).ok().and_then(Position::parse);
                let target = (|| {
                    let position = position.as_ref().ok_or_else(|| trouble(Code::MoonUnreadable))?;
                    let mut book = book.clone();
                    let cloud_file = available
                        .get(name)
                        .ok_or_else(|| trouble(Code::MoonNoBook))?;
                    book.verify(cloud_file.content_hash.as_deref())?;
                    crate::moon::locate(&book, position)
                })();
                positions.push(MoonPosition {
                    book_id: book.id.clone(),
                    revision: meta.rev,
                    modified: epoch(&meta.server_modified).unwrap_or(0),
                    position,
                    target,
                });
            }
        }
        Ok(positions)
    }

    /// Leaves a position for Moon+ Reader. An error is a passing one.
    pub fn write_moon_position(
        &self,
        name: &str,
        mut book: BookVersion,
        progress: &crate::Progress,
        device: &str,
        seen: Option<&str>,
    ) -> Result<Offered, Trouble> {
        if !filename(name) || progress.text_revision.as_ref() != Some(&book.text_revision) {
            return Ok(Offered::Refused(trouble(Code::MoonOtherText)));
        }
        let path = format!("{}/{name}", self.root);
        let cloud_file: File = match checked(self.rpc("get_metadata", json!({"path":path}))?) {
            Ok(reply) => json_of(Kind::Dropbox, reply)?,
            Err(e) if e.not_found() => return Ok(Offered::Nobody),
            Err(e) => return Err(e.into()),
        };
        let place = book
            .verify(cloud_file.content_hash.as_deref())
            .and_then(|()| crate::moon::encode(&book, progress.chapter, progress.offset));
        let (chapter, offset) = match place {
            Ok((0, 0)) => {
                return Ok(Offered::Refused(trouble(Code::MoonBeginning)));
            }
            Ok(place) => place,
            Err(error) => return Ok(Offered::Refused(error)),
        };
        let (cache, files) = self.moon_files()?;
        let (path, mode) = if let Some(old) = files.get(&name.to_lowercase()) {
            if Some(old.rev.as_str()) != seen {
                return Err(trouble(Code::MoonNewer));
            }
            (
                old.path_display.clone(),
                json!({".tag":"update","update":old.rev}),
            )
        } else {
            let Some(cache) = cache else { return Ok(Offered::Nobody) };
            (format!("{cache}/{name}.po"), json!("add"))
        };
        let bytes = format!(
            "{device}*{chapter}@0#{offset}:{}",
            crate::moon::percent(progress.percent)
        )
        .into_bytes();
        let reply: File = json_of(Kind::Dropbox, checked(self.upload(&path, mode, bytes)?)?)?;
        Ok(Offered::Saved { modified: epoch(&reply.server_modified).unwrap_or(0), revision: reply.rev })
    }
}

impl Partner for Dropbox {
    fn remember_edition(&self, id: &str, digest: &str) -> Result<(), Trouble> {
        self.link_edition(id, digest)
    }

    fn edition_id(&self, digest: &str) -> Result<Option<String>, Trouble> {
        Ok(self.editions()?.0.get(digest).cloned())
    }

    fn kind(&self) -> Kind {
        Kind::Dropbox
    }

    fn books(&self) -> Result<Vec<partner::File>, Trouble> {
        Ok(self.folder()?.into_iter().filter(|file| cloud::is_book(&file.name)).map(File::known).collect())
    }

    fn read(&self, file: &partner::File, start: u64, len: Option<u64>) -> Result<Reply, Trouble> {
        let left = file.size.saturating_sub(start);
        let len = len.unwrap_or(left).min(left);
        if len == 0 {
            return Ok(Reply { start, size: file.size, body: Box::new(std::io::empty()) });
        }
        let mut request = self.asks_for(&format!("{}/{}", self.root, file.name));
        if len < file.size {
            request = request.header("Range", format!("bytes={start}-{}", start + len - 1));
        }
        let reply = match checked(self.session.send(request)?) {
            Ok(reply) => reply,
            Err(e) if e.not_found() => return Err(trouble(Code::Vanished)),
            Err(e) => return Err(e.into()),
        };
        let about = file_of(&reply)?;
        if about.rev != file.version {
            return Err(trouble(Code::Changed));
        }
        // A server that knows no ranges sends the file from its beginning.
        let start = if reply.status() == StatusCode::PARTIAL_CONTENT { start } else { 0 };
        Ok(Reply { start, size: about.size, body: Box::new(reply) })
    }

    /// In one request: `told` hears the beginning and the end.
    fn put_book_with(&self, name: &str, bytes: Vec<u8>, told: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), Trouble> {
        let size = bytes.len() as u64;
        if !told(0, size) {
            return Err(trouble(Code::Stopped));
        }
        self.upload_book(name, bytes)?;
        told(size, size);
        Ok(())
    }

    fn app_file(&self, name: &str) -> Result<Option<(Vec<u8>, u64)>, Trouble> {
        let found = self.download(&self.app_file_path(name)?, APP_FILE_LIMIT)?;
        Ok(found.map(|(bytes, file)| (bytes, epoch(&file.server_modified).unwrap_or(0))))
    }

    fn put_app_file(&self, name: &str, bytes: Vec<u8>) -> Result<(), Trouble> {
        let path = self.app_file_path(name)?;
        if bytes.len() as u64 > APP_FILE_LIMIT {
            return Err(trouble(Code::CloudTooLarge));
        }
        checked(self.upload(&path, json!("overwrite"), bytes)?)?;
        Ok(())
    }

    /// Its one file, whatever is known already: `tell` replaces the very revision that was read. One that cannot be read is an error, and
    /// nobody writes over it.
    fn hear(&self, _known: &BTreeSet<String>) -> Result<Heard, Trouble> {
        let Some((bytes, file)) = self.snapshot_file()? else { return Ok(Heard::default()) };
        let sha256 = books::digest(&bytes);
        let files = vec![(sha256.clone(), progress::decode_snapshot(&bytes)?)];
        Ok(Heard { files, listed: BTreeSet::from([sha256]), expected: Some(file.rev), ..Heard::default() })
    }

    fn tell(&self, snapshot: &Snapshot, heard: &Heard) -> Result<Told, Trouble> {
        let bytes = serde_json::to_vec(snapshot).map_err(|e| trouble(Code::Inner).because(e))?;
        let sha256 = books::digest(&bytes);
        Ok(match self.replace_snapshot(bytes, heard.expected.clone())? {
            SnapshotWrite::Saved => Told::Saved(sha256),
            SnapshotWrite::Conflict(_) => Told::Rival,
        })
    }
}

#[derive(Clone)]
pub struct MoonPosition {
    pub book_id: String,
    pub revision: String,
    /// Dropbox server time of the `.po` file, seconds since the Unix epoch.
    pub modified: u64,
    pub position: Option<Position>,
    pub target: Result<crate::moon::Located, Trouble>,
}

impl MoonPosition {
    /// The device that wrote the file: an Orbit device its id, Moon+ Reader a number.
    pub fn writer(&self) -> &str {
        self.position.as_ref().map_or("", |position| position.device.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        time::Duration,
    };

    #[test]
    fn moon_envelope_and_unicode_dropbox_header() {
        let position = Position::parse("1761302579746*31@0#0:32.0%").unwrap();
        assert_eq!(position.device, "1761302579746");
        assert_eq!(position.raw, "31@0#0:32.0%");
        assert_eq!(
            progress::legacy_coordinates(&Position::parse("device*31@0#812:32.0%").unwrap().raw),
            Ok((31, 0, 812, -1))
        );
        let path = json!({"path":"/Apps/Books/.Moon%2B/Cache/Тени📖.epub.po"});
        let header = header_arg(&path);
        assert!(header.is_ascii());
        assert_eq!(serde_json::from_str::<Value>(&header).unwrap(), path);
        assert_eq!(checked_root("/Apps/Books/").unwrap(), "/Apps/Books");
        assert!(checked_root("/Apps/../Books").is_err());
    }

    #[test]
    fn a_no_of_dropbox_has_the_code_of_its_reason() {
        let code = |status: u16, summary: &str| {
            let trouble = Trouble::from(ApiError { status: StatusCode::from_u16(status).unwrap(), summary: summary.into() });
            assert_eq!(trouble.with, [("cloud", "dropbox".to_owned()), ("status", status.to_string())]);
            assert_eq!(trouble.detail, summary);
            trouble.code
        };
        assert_eq!(code(409, "path/insufficient_space/.."), Code::Full);
        for (status, summary) in [(403, "other"), (401, "missing_scope/."), (409, "path/no_write_permission/")] {
            assert_eq!(code(status, summary), Code::NoRight, "{summary}");
        }
        for (status, summary) in [(503, "internal_error/"), (429, ""), (409, "too_many_write_operations/")] {
            assert_eq!(code(status, summary), Code::Busy, "{summary}");
        }
        assert_eq!((code(400, "strange"), code(401, "expired_access_token/")), (Code::CloudRefused, Code::CloudRefused));
    }

    /// Access that is always the same.
    struct Fixture;

    impl crate::session::Access for Fixture {
        fn token(&self, _refused: Option<&str>) -> Result<String, Trouble> {
            Ok("fixture".into())
        }
    }

    #[test]
    fn dropbox_protocol_keeps_unicode_paths_revisions_and_exact_moon_coordinates() {
        let name = "Хроники побережья.epub";
        let full_path = format!("/Apps/Books/{name}");
        let native_path = format!("/Apps/Books/.Moon+/Cache/{name}.po");
        let snapshot_path = "/Apps/Books/orbit-progress-v1.json";
        let contents = b"a test book";
        let hash = content_hash(contents);
        let cloud_entry = json!({
            ".tag":"file", "name":name, "size":contents.len(), "rev":"book-rev",
            "content_hash":hash,
        });
        let raw = b"phone*2@0#0:22.0%";
        let sample = json!({"version":1,"progress":[],"statistics":{"book":{"phone":{"seconds":120.0,"words":600}}}});
        let sample_bytes = serde_json::to_vec(&sample).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for step in 0..18 {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(4)))
                    .unwrap();
                let mut reader = BufReader::new(&socket);
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                let mut headers = BTreeMap::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    let (key, value) = line.split_once(':').unwrap();
                    headers.insert(key.to_ascii_lowercase(), value.trim().to_owned());
                }
                let size = headers
                    .get("content-length")
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                let mut body = vec![0; size];
                reader.read_exact(&mut body).unwrap();
                let api_arg: Value = headers
                    .get("dropbox-api-arg")
                    .map_or(Value::Null, |s| serde_json::from_str(s).unwrap());
                let rpc: Value = serde_json::from_slice(&body).unwrap_or_default();
                assert_eq!(headers["authorization"], "Bearer fixture");
                let mut meta = None;
                let mut status = "200 OK";
                let output = match step {
                    0 | 6 => {
                        assert!(request.starts_with("POST /2/files/list_folder "));
                        assert_eq!(rpc["path"], "/Apps/Books");
                        json!({"entries":[cloud_entry],"has_more":step==0,"cursor":"next"})
                            .to_string()
                            .into_bytes()
                    }
                    1 => {
                        assert!(request.starts_with("POST /2/files/list_folder/continue "));
                        assert_eq!(rpc["cursor"], "next");
                        json!({"entries":[],"has_more":false})
                            .to_string()
                            .into_bytes()
                    }
                    2 => {
                        assert_eq!(api_arg["path"], full_path);
                        meta = Some(cloud_entry.clone());
                        contents.to_vec()
                    }
                    3 => {
                        assert_eq!(api_arg["path"], snapshot_path);
                        meta = Some(
                            json!({"name":"orbit-progress-v1.json","size":sample_bytes.len(),"rev":"old"}),
                        );
                        sample_bytes.clone()
                    }
                    4 | 10 | 16 => {
                        assert_eq!(rpc["path"], "/Apps/Books/.Moon%2B/Cache");
                        status = "409 Conflict";
                        br#"{"error_summary":"path/not_found/"}"#.to_vec()
                    }
                    5 | 11 | 17 => {
                        assert_eq!(rpc["path"], "/Apps/Books/.Moon+/Cache");
                        let revision = if step == 17 { "new-tablet" } else { "native" };
                        json!({"entries":[{".tag":"file","name":format!("{name}.po"),"rev":revision,"size":raw.len()}],
                            "has_more":false}).to_string().into_bytes()
                    }
                    7 => {
                        assert_eq!(api_arg["path"], native_path);
                        meta = Some(
                            json!({"name":format!("{name}.po"),"size":raw.len(),"rev":"native",
                                "server_modified":"2026-11-25T12:34:56Z"}),
                        );
                        raw.to_vec()
                    }
                    8 => {
                        assert!(request.starts_with("POST /2/files/upload "));
                        assert_eq!(api_arg["path"], snapshot_path);
                        assert_eq!(api_arg["mode"], json!({".tag":"update","update":"old"}));
                        assert_eq!(rpc, sample);
                        b"{}".to_vec()
                    }
                    9 | 14 | 15 => {
                        assert!(request.starts_with("POST /2/files/get_metadata "));
                        assert_eq!(rpc["path"], full_path);
                        cloud_entry.to_string().into_bytes()
                    }
                    12 => {
                        assert!(request.starts_with("POST /2/files/upload "));
                        assert_eq!(api_arg["path"], native_path);
                        assert_eq!(api_arg["mode"], json!({".tag":"update","update":"native"}));
                        assert_eq!(body, b"orbit-fixture*3@0#0:32.0%");
                        json!({"name":format!("{name}.po"),"rev":"from-pc"})
                            .to_string()
                            .into_bytes()
                    }
                    13 => {
                        assert!(request.starts_with("POST /2/files/upload "));
                        assert_eq!(api_arg["path"], full_path);
                        assert_eq!(api_arg["mode"], "add");
                        assert_eq!(body, contents);
                        status = "409 Conflict";
                        br#"{"error_summary":"path/conflict/file/"}"#.to_vec()
                    }
                    _ => unreachable!(),
                };
                write!(
                    socket,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n",
                    output.len()
                )
                .unwrap();
                if let Some(meta) = meta {
                    write!(socket, "Dropbox-API-Result: {}\r\n", header_arg(&meta)).unwrap();
                }
                write!(socket, "\r\n").unwrap();
                socket.write_all(&output).unwrap();
            }
        });
        let session = Session::new(Kind::Dropbox, Arc::new(Fixture), refusal, Duration::ZERO).unwrap();
        let client = Dropbox { session, root: "/Apps/Books".into(), mock_base: Some(base) };
        let listed = client.books().unwrap();
        assert_eq!(listed[0].name, name);
        assert_eq!(partner::download(&client, &listed[0], &mut |_, _| true).unwrap(), contents);
        let (snapshot, rev) = client.read_snapshot().unwrap();
        let snapshot = snapshot.unwrap();
        assert_eq!(snapshot.statistics["book"]["phone"].words, 600);
        let book = BookVersion {
            id: "book".into(),
            file_id: "book".into(),
            source: None,
            chapter_map: vec![0, 1, 1, 2],
            dropbox_hash: Some(content_hash(contents)),
            text_revision: "revision".into(),
            spacing: None,
        };
        let observed = client
            .moon_positions(
                &BTreeMap::from([(name.to_lowercase(), book.clone())]),
                &BTreeMap::new(),
            )
            .unwrap();
        let found = observed[0].target.as_ref().unwrap();
        assert_eq!((found.chapter, found.offset), (1, 0));
        assert_eq!(observed[0].modified, 1_795_610_096);
        assert_eq!(observed[0].revision, "native");
        client.write_snapshot(&snapshot, rev).unwrap();
        let progress = crate::Progress {
            book_id: "book".into(),
            title: "Fixture".into(),
            chapter: 2,
            offset: 0,
            percent: 0.32,
            updated_at: 42,
            device: "orbit-fixture".into(),
            bookmarks: vec![],
            moon_raw: None,
            timed: true,
            text_revision: Some("revision".into()),
        };
        let request = crate::moon::WriteRequest {
            name: name.into(),
            book: book.clone(),
            progress: progress.clone(),
            device: "orbit-fixture".into(),
            expected_revision: Some("native".into()),
        };
        let written = request.run(&client);
        assert_eq!(written.book_id, "book");
        assert_eq!((written.chapter, written.offset), (2, 0));
        assert!(matches!(written.result.unwrap(), Offered::Saved { revision, .. } if revision == "from-pc"));
        client.upload_book(name, contents.to_vec()).unwrap();
        let error = client
            .write_moon_position(name, book, &progress, "orbit-fixture", Some("from-pc"))
            .unwrap_err();
        assert_eq!(error.code, Code::MoonNewer);
        server.join().unwrap();
    }
}
