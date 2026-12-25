//! A local stand-in for Google Drive and for the sign-in to it, for checks of
//! the sync code without a real account: the few calls the core makes, answered
//! in the shape and with the limits of the real ones.
//!
//!   cargo run -p orbit-core --example mock_drive -- <folder> [port]
//!
//! `mock_clouds` serves Dropbox too, from the same port.
//!
//! What it holds can be seen in `<folder>/Drive/<id>/<name>`, and everything
//! else about a file (times, properties, the bin) in `<folder>/Drive/<id>.json`.
//! What lies there at the start is taken in, also without such a file: the book
//! `<folder>/Drive/sea/Sea.epub` has the id `sea`.
//!
//! The page of the sign-in sends the browser back at once, with the code
//! `mock-code`. The short code is `MOCK-CODE`; to open its page, `/device`, is
//! to allow it. Any client is let in, but none without a secret, and any refresh
//! token is good.
//!
//! `MOCK_TOKEN_TTL`, `MOCK_PACE` and `MOCK_CUT` in the environment mean the same
//! as for `mock_dropbox`; uploads are as slow as downloads.
#![allow(dead_code)]
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const FOLDER: &str = "application/vnd.google-apps.folder";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
/// The questions for a list that the core asks. Another one is a mistake here before it is one at Google.
const EVERYTHING: &str = "trashed = false";
const FOLDERS: &str = "trashed = false and mimeType = 'application/vnd.google-apps.folder' and appProperties has { key='orbit' and value='folder' }";
const PROGRESS: &str = "trashed = false and (name contains 'orbit-progress-v1' or appProperties has { key='orbit' and value='progress' })";
/// Pieces of an upload have a multiple of this size, all but the last one.
const GRAIN: usize = 256 * 1024;

/// A file, or a folder, by its id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stored {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
    /// Milliseconds since 1970; no two moments here are the same.
    pub created: u64,
    pub modified: u64,
    pub trashed: bool,
    pub properties: BTreeMap<String, String>,
    pub parents: Vec<String>,
    /// The client that has made it.
    pub client: String,
}

/// What the person says to a sign-in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Person {
    /// Has not looked at the short code yet.
    #[default]
    Away,
    /// Is asked for too often, see `slow_down`.
    Hurried,
    Allows,
    Refuses,
    /// The short code was not used in time.
    TooLate,
}

/// An upload that has begun.
struct Upload {
    about: Value,
    /// The file that is written over.
    over: Option<String>,
    client: String,
    size: usize,
    bytes: Vec<u8>,
    /// The file it became.
    done: Option<String>,
}

/// What the server knows and counts; a check changes it while it runs.
pub struct State {
    pub files: BTreeMap<String, Stored>,
    /// How long an access token really works.
    pub lifetime: Duration,
    /// What `expires_in` of a token reply says, in seconds.
    pub promised: u64,
    /// Every access token ends after so many more requests.
    pub tokens_last: Option<usize>,
    /// Refresh tokens are refused, as after the app was disconnected.
    pub signed_out: bool,
    pub person: Person,
    /// Requests with this in their first line are answered with 503.
    pub trouble: Option<String>,
    /// The next requests get these answers, one each: 403 is `userRateLimitExceeded`.
    pub limited: VecDeque<u16>,
    /// The next request with this in its first line is done, but its answer gets lost; one for each.
    pub lost: VecDeque<String>,
    /// No room: no upload begins.
    pub full: bool,
    /// So many of the next lists do not show the newest file yet.
    pub late: usize,
    /// Every client sees only the files it has made itself.
    pub apart: bool,
    /// Lists say that not everything was looked through.
    pub incomplete: bool,
    /// At most so many files in one page of a list.
    pub page: usize,
    /// No more than so much is taken of one piece of an upload.
    pub takes: Option<usize>,
    /// How fast contents go, in bytes a second.
    pub pace: Option<u64>,
    /// Every download breaks off after so many bytes.
    pub cut: Option<usize>,
    /// Requests answered with 401.
    pub refused: usize,
    /// Downloads of files, whole ones and parts.
    pub downloads: usize,
    /// Pages of lists.
    pub lists: usize,
    /// Uploads that came to their end, by the name of the file.
    pub writes: BTreeMap<String, usize>,
    /// First lines of all requests.
    pub asked: Vec<String>,
    /// Access tokens given out, with their client and the time.
    tokens: Vec<(String, String, Instant)>,
    /// Ids given out for new files.
    ids: BTreeSet<String>,
    uploads: BTreeMap<String, Upload>,
    /// The challenge and the way back of the last sign-in with a browser.
    login: Option<(String, String)>,
    clock: u64,
    disk: Option<PathBuf>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            files: BTreeMap::new(),
            lifetime: Duration::from_secs(3_600),
            promised: 3_599,
            tokens_last: None,
            signed_out: false,
            person: Person::default(),
            trouble: None,
            limited: VecDeque::new(),
            lost: VecDeque::new(),
            full: false,
            late: 0,
            apart: false,
            incomplete: false,
            page: 1_000,
            takes: None,
            pace: None,
            cut: None,
            refused: 0,
            downloads: 0,
            lists: 0,
            writes: BTreeMap::new(),
            asked: Vec::new(),
            tokens: Vec::new(),
            ids: BTreeSet::new(),
            uploads: BTreeMap::new(),
            login: None,
            clock: 0,
            disk: None,
        }
    }
}

impl State {
    /// Every access token given out so far stops working.
    pub fn expire_tokens(&mut self) {
        for (token, ..) in &mut self.tokens {
            *token = format!("expired {token}");
        }
    }

    /// Uploads that are not at their end cannot go on, as after a week.
    pub fn forget_uploads(&mut self) {
        self.uploads.clear();
    }

    /// How many access tokens were given out.
    pub fn issued(&self) -> usize {
        self.tokens.len()
    }

    /// An access token without a sign-in here, as the services of Google on a phone have one.
    pub fn lend(&mut self, client: &str) -> String {
        let token = format!("mock-google-{}", self.tokens.len() + 1);
        self.tokens.push((token.clone(), client.to_owned(), Instant::now()));
        token
    }

    /// Lays a file there, as another device does.
    pub fn put(&mut self, name: &str, bytes: &[u8], properties: &[(&str, &str)]) -> String {
        let id = self.new_id();
        let now = self.now();
        let properties = properties.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
        let file = Stored { name: name.into(), mime: "application/octet-stream".into(), bytes: bytes.into(), created: now, modified: now, properties, ..Stored::default() };
        self.files.insert(id.clone(), file);
        self.keep(&id);
        id
    }

    /// The files with this name that are not in the bin, the oldest first.
    pub fn named(&self, name: &str) -> Vec<&Stored> {
        let mut found: Vec<&Stored> = self.files.values().filter(|file| file.name == name && !file.trashed).collect();
        found.sort_by_key(|file| file.created);
        found
    }

    /// How many requests had this in their first line.
    pub fn count(&self, part: &str) -> usize {
        self.asked.iter().filter(|line| line.contains(part)).count()
    }

    fn now(&mut self) -> u64 {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        self.clock = now.max(self.clock + 1);
        self.clock
    }

    fn new_id(&mut self) -> String {
        let id = format!("mock-{:x}", self.now());
        self.ids.insert(id.clone());
        id
    }

    /// The client that a request comes from.
    fn client(&mut self, authorization: Option<&str>) -> Option<String> {
        match &mut self.tokens_last {
            Some(0) => {
                self.tokens_last = None;
                self.expire_tokens();
            }
            Some(left) => *left -= 1,
            None => {}
        }
        let sent = authorization?.strip_prefix("Bearer ")?;
        self.tokens.iter().find(|(token, _, given)| token == sent && given.elapsed() < self.lifetime).map(|(_, client, _)| client.clone())
    }

    fn sees(&self, client: &str, id: &str) -> bool {
        self.files.get(id).is_some_and(|file| !self.apart || file.client == client)
    }

    /// Writes a file down as it is now.
    fn keep(&self, id: &str) {
        let (Some(disk), Some(file)) = (&self.disk, self.files.get(id)) else { return };
        let _ = fs::create_dir_all(disk);
        let about = json!({"name": file.name, "mimeType": file.mime, "created": file.created, "modified": file.modified, "trashed": file.trashed,
            "appProperties": file.properties, "parents": file.parents, "client": file.client});
        let _ = fs::write(disk.join(format!("{id}.json")), about.to_string());
        if file.mime != FOLDER {
            let folder = disk.join(id);
            let _ = fs::create_dir_all(&folder);
            let name: String = file.name.chars().map(|ch| if "\\/:*?\"<>|".contains(ch) || ch.is_control() { '_' } else { ch }).collect();
            let _ = fs::write(folder.join(name), &file.bytes);
        }
    }

    /// Takes in what lies in the folder.
    pub fn open(&mut self, root: &Path) {
        let disk = root.join("Drive");
        let millis = |path: &Path| Some(fs::metadata(path).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64);
        for item in fs::read_dir(&disk).into_iter().flatten().flatten() {
            let path = item.path();
            let id = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let about: Value = fs::read(disk.join(format!("{id}.json"))).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
            let inside = fs::read_dir(disk.join(&id)).into_iter().flatten().flatten().map(|item| item.path()).find(|path| path.is_file());
            let word = |name: &str| about[name].as_str().map(str::to_owned);
            let name = word("name").or_else(|| Some(inside.as_ref()?.file_name()?.to_string_lossy().into_owned()));
            let Some(name) = name else { continue };
            let changed = inside.as_deref().and_then(millis).unwrap_or(1);
            let file = Stored {
                name,
                mime: word("mimeType").unwrap_or_else(|| "application/octet-stream".into()),
                bytes: inside.and_then(|path| fs::read(path).ok()).unwrap_or_default(),
                created: about["created"].as_u64().unwrap_or(changed),
                modified: about["modified"].as_u64().unwrap_or(changed),
                trashed: about["trashed"] == true,
                properties: serde_json::from_value(about["appProperties"].clone()).unwrap_or_default(),
                parents: serde_json::from_value(about["parents"].clone()).unwrap_or_default(),
                client: word("client").unwrap_or_default(),
            };
            self.files.insert(id, file);
        }
        self.disk = Some(disk);
    }
}

/// The state shared by the server and the check that runs it.
#[derive(Clone, Default)]
pub struct Shared(Arc<Mutex<State>>);

impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

// ---------------------------------------------------------------- HTTP

pub struct Request {
    pub method: String,
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }

    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or_default()
    }

    fn query(&self) -> BTreeMap<String, String> {
        pairs(self.target.split_once('?').map_or("", |(_, query)| query))
    }
}

fn pairs(text: &str) -> BTreeMap<String, String> {
    let pair = |pair: &str| pair.split_once('=').map(|(key, value)| (decoded(key), decoded(value)));
    text.split('&').filter_map(pair).collect()
}

fn decoded(text: &str) -> String {
    let (bytes, mut out, mut at) = (text.as_bytes(), Vec::new(), 0);
    while at < bytes.len() {
        let code = bytes.get(at + 1..at + 3).and_then(|code| u8::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok());
        match (bytes[at], code) {
            (b'%', Some(code)) => {
                out.push(code);
                at += 2;
            }
            (b'+', _) => out.push(b' '),
            (other, _) => out.push(other),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encoded(text: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte);
    text.bytes().map(|byte| if plain(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

/// Status, headers and body.
type Answer = (u16, Vec<(String, String)>, Vec<u8>);

fn said(value: Value) -> Answer {
    (200, vec![("Content-Type".into(), "application/json; charset=UTF-8".into())], value.to_string().into_bytes())
}

/// A no in the shape of the Drive API.
fn no(status: u16, reason: &str, message: &str) -> Answer {
    let domain = if matches!(status, 403 | 429) { "usageLimits" } else { "global" };
    let error = json!({"error": {"code": status, "message": message, "errors": [{"domain": domain, "reason": reason, "message": message}]}});
    (status, vec![], error.to_string().into_bytes())
}

fn not_found(id: &str) -> Answer {
    no(404, "notFound", &format!("File not found: {id}."))
}

/// A no of the service of the tokens.
fn no_token(status: u16, error: &str, more: &str) -> Answer {
    (status, vec![], json!({"error": error, "error_description": more}).to_string().into_bytes())
}

fn page(text: &str) -> Answer {
    let body = format!("<html><body style='font:24px sans-serif;padding:40px'>{text}</body></html>");
    (200, vec![("Content-Type".into(), "text/html; charset=utf-8".into())], body.into_bytes())
}

fn stamp(millis: u64) -> String {
    let (seconds, millis) = (millis / 1_000, millis % 1_000);
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Civil date from days since 1970-01-01.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

/// Base64 for addresses, without the signs at the end.
fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let all = three.iter().fold(0, |all, byte| all << 8 | u32::from(*byte)) << (8 * (3 - three.len()));
        (0..=three.len()).for_each(|at| out.push(char::from(SIGNS[(all >> (18 - 6 * at)) as usize & 63])));
    }
    out
}

/// What is told of a file, only what `fields` asks for. A field that Google does not know is an error there, too.
fn described(id: &str, file: &Stored, fields: &str) -> Result<Value, Answer> {
    let has_bytes = file.mime != FOLDER;
    let sum = |sum: String| if has_bytes { json!(sum) } else { Value::Null };
    let all = json!({
        "kind": "drive#file", "id": id, "name": file.name, "mimeType": file.mime, "trashed": file.trashed, "parents": file.parents,
        "createdTime": stamp(file.created), "modifiedTime": stamp(file.modified), "appProperties": file.properties,
        // 64 bits do not fit into the numbers of JSON.
        "size": sum(file.bytes.len().to_string()),
        "sha256Checksum": sum(format!("{:x}", Sha256::digest(&file.bytes))),
        // No real MD5: nobody here looks at more than whether it has changed.
        "md5Checksum": sum(format!("{:x}", Sha256::digest(&file.bytes))[..32].to_owned()),
    });
    let mut out = serde_json::Map::new();
    for field in fields.split(',') {
        match all.get(field) {
            // What does not exist is left out.
            Some(Value::Null) => {}
            Some(Value::Object(none)) if none.is_empty() => {}
            Some(value) => _ = out.insert(field.into(), value.clone()),
            None => return Err(no(400, "invalidParameter", &format!("Invalid field selection {field}"))),
        }
    }
    Ok(Value::Object(out))
}

// ---------------------------------------------------------------- what is answered

fn sign_in(state: &mut State, request: &Request) -> Option<Answer> {
    let form = pairs(&String::from_utf8_lossy(&request.body));
    let word = |name: &str| form.get(name).map_or("", String::as_str);
    let host = request.header("host").unwrap_or("127.0.0.1");
    Some(match (request.method.as_str(), request.path()) {
        ("GET", "/o/oauth2/v2/auth") => {
            let query = request.query();
            let word = |name: &str| query.get(name).map_or("", String::as_str);
            let back = word("redirect_uri");
            let right = word("response_type") == "code" && word("scope") == SCOPE && word("code_challenge_method") == "S256";
            if !right || word("client_id").is_empty() || word("code_challenge").is_empty() || !back.starts_with("http://127.0.0.1:") {
                return Some(no(400, "invalid_request", "Access blocked: authorization error"));
            }
            state.login = Some((word("code_challenge").to_owned(), back.to_owned()));
            let answer = if state.person == Person::Refuses { "error=access_denied".into() } else { format!("code=mock-code&scope={}", encoded(SCOPE)) };
            (302, vec![("Location".into(), format!("{back}?state={}&{answer}", encoded(word("state"))))], vec![])
        }
        ("GET", "/device") => {
            state.person = Person::Allows;
            page("Google (mock): MOCK-CODE<h1>&#10003;</h1>")
        }
        ("POST", "/device/code") => {
            if word("client_id").is_empty() || word("scope") != SCOPE {
                return Some(no_token(400, "invalid_request", "client_id and scope"));
            }
            said(json!({"device_code": "mock-device", "user_code": "MOCK-CODE", "verification_url": format!("http://{host}/device"), "expires_in": 1_800, "interval": 5}))
        }
        ("POST", "/token") => {
            if word("client_id").is_empty() {
                return Some(no_token(401, "invalid_client", "The OAuth client was not found."));
            }
            if word("client_secret").is_empty() {
                return Some(no_token(400, "invalid_request", "client_secret is missing."));
            }
            let renewed = match word("grant_type") {
                "refresh_token" if state.signed_out => return Some(no_token(400, "invalid_grant", "Token has been expired or revoked.")),
                "refresh_token" => true,
                "authorization_code" => {
                    // Somebody may also come with the code without having seen the page.
                    let fits = |(challenge, back): &(String, String)| {
                        *challenge == base64(&Sha256::digest(word("code_verifier"))) && back == word("redirect_uri")
                    };
                    if word("code") != "mock-code" || !state.login.take().as_ref().is_none_or(fits) {
                        return Some(no_token(400, "invalid_grant", "Malformed auth code."));
                    }
                    false
                }
                "urn:ietf:params:oauth:grant-type:device_code" if word("device_code") == "mock-device" => match state.person {
                    Person::Away => return Some(no_token(428, "authorization_pending", "Precondition Required")),
                    Person::Hurried => return Some(no_token(403, "slow_down", "Forbidden")),
                    Person::Refuses => return Some(no_token(403, "access_denied", "Forbidden")),
                    Person::TooLate => return Some(no_token(400, "invalid_grant", "Bad Request")),
                    Person::Allows => false,
                },
                _ => return Some(no_token(400, "unsupported_grant_type", "Invalid grant_type")),
            };
            if !renewed {
                state.signed_out = false;
            }
            let token = state.lend(word("client_id"));
            let mut reply = json!({"access_token": token, "expires_in": state.promised, "scope": SCOPE, "token_type": "Bearer"});
            if !renewed {
                reply["refresh_token"] = "mock-google-refresh".into();
            }
            said(reply)
        }
        _ => return None,
    })
}

fn list(state: &mut State, client: &str, query: &BTreeMap<String, String>) -> Answer {
    let word = |name: &str| query.get(name).map_or("", String::as_str);
    let orbit = |file: &Stored, what: &str| file.properties.get("orbit").is_some_and(|orbit| orbit == what);
    let question = word("q");
    let name = question.strip_prefix("trashed = false and name = '").and_then(|rest| rest.strip_suffix('\''));
    let name = name.map(|name| name.replace("\\'", "'").replace("\\\\", "\\"));
    if !matches!(question, EVERYTHING | FOLDERS | PROGRESS) && name.is_none() || word("spaces") != "drive" || word("corpora") != "user" {
        return no(400, "invalid", "Invalid Value");
    }
    let fits = |file: &Stored| match question {
        EVERYTHING => true,
        FOLDERS => file.mime == FOLDER && orbit(file, "folder"),
        PROGRESS => file.name.starts_with("orbit-progress-v1") || orbit(file, "progress"),
        _ => Some(&file.name) == name.as_ref(),
    };
    let mut found: Vec<(&String, &Stored)> = state.files.iter().filter(|(id, file)| !file.trashed && fits(file) && state.sees(client, id)).collect();
    if state.late > 0 {
        let newest = state.files.values().map(|file| file.created).max();
        found.retain(|(_, file)| Some(file.created) != newest);
    }
    match word("orderBy") {
        "createdTime" => found.sort_by_key(|(_, file)| file.created),
        _ => found.sort_by_key(|(_, file)| std::cmp::Reverse(file.modified)),
    }
    let from: usize = word("pageToken").strip_prefix("page-").and_then(|from| from.parse().ok()).unwrap_or(0);
    let most = word("pageSize").parse().unwrap_or(100).min(state.page);
    let fields = word("fields");
    let (outside, inside) = fields.split_once("files(").unwrap_or((fields, "kind,id,name,mimeType)"));
    let inside = inside.trim_end_matches(')');
    let mut files = Vec::new();
    for (id, file) in found.iter().skip(from).take(most) {
        match described(id, file, inside) {
            Ok(file) => files.push(file),
            Err(answer) => return answer,
        }
    }
    let mut reply = json!({"files": files});
    if outside.contains("incompleteSearch") {
        reply["incompleteSearch"] = state.incomplete.into();
    }
    // Whoever does not ask for it never learns that there is more.
    if outside.contains("nextPageToken") && from + most < found.len() {
        reply["nextPageToken"] = format!("page-{}", from + most).into();
    }
    state.lists += 1;
    state.late = state.late.saturating_sub(1);
    said(reply)
}

/// The description of a new file, checked as Google does it.
fn new_file(state: &mut State, client: &str, about: &Value) -> Result<(String, Stored), Answer> {
    let id = match about["id"].as_str() {
        Some(id) if state.files.contains_key(id) => return Err(no(409, "fileIdInUse", "A file already exists with the provided ID.")),
        Some(id) if !state.ids.contains(id) => return Err(no(400, "invalid", "The provided file ID is not usable.")),
        Some(id) => id.to_owned(),
        None => state.new_id(),
    };
    let parents: Vec<String> = serde_json::from_value(about["parents"].clone()).unwrap_or_default();
    if let Some(none) = parents.iter().find(|parent| !state.sees(client, parent)) {
        return Err(not_found(none));
    }
    let properties: BTreeMap<String, String> = serde_json::from_value(about["appProperties"].clone()).unwrap_or_default();
    if properties.iter().any(|(key, value)| key.len() + value.len() > 124) {
        return Err(no(400, "propertyTooLarge", "Property and value exceed 124 bytes"));
    }
    let now = state.now();
    let word = |name: &str, usual: &str| about[name].as_str().unwrap_or(usual).to_owned();
    let (name, mime) = (word("name", "Untitled"), word("mimeType", "application/octet-stream"));
    Ok((id, Stored { name, mime, created: now, modified: now, properties, parents, client: client.into(), ..Stored::default() }))
}

fn change(state: &mut State, id: &str, about: &Value) {
    let now = state.now();
    if let Some(file) = state.files.get_mut(id) {
        if let Some(trashed) = about["trashed"].as_bool() {
            file.trashed = trashed;
        }
        if let Some(name) = about["name"].as_str() {
            file.name = name.into();
        }
        file.modified = now;
    }
    state.keep(id);
}

/// One piece of an upload, or the question how much of it is there.
fn piece(state: &mut State, request: &Request, upload_id: &str) -> Answer {
    let Some(mut upload) = state.uploads.remove(upload_id) else { return not_found("upload") };
    let answer = take_piece(state, request, &mut upload);
    state.uploads.insert(upload_id.into(), upload);
    answer
}

fn take_piece(state: &mut State, request: &Request, upload: &mut Upload) -> Answer {
    let wrong = |why: &str| no(400, "badRequest", why);
    if let Some(id) = &upload.done {
        return state.files.get(id).map_or_else(|| not_found(id), |_| said(json!({"id": id})));
    }
    let Some((part, size)) = request.header("content-range").and_then(|range| range.strip_prefix("bytes ")?.split_once('/')) else {
        return wrong("no Content-Range");
    };
    if size.parse() != Ok(upload.size) {
        return wrong("another size than at the beginning");
    }
    if part != "*" {
        let Some((first, last)) = part.split_once('-').and_then(|(first, last)| Some((first.parse::<usize>().ok()?, last.parse::<usize>().ok()?))) else {
            return wrong("Content-Range");
        };
        if (last + 1).checked_sub(first) != Some(request.body.len()) || last >= upload.size || first > upload.bytes.len() {
            return wrong("a piece that does not fit");
        }
        if last + 1 != upload.size && !request.body.len().is_multiple_of(GRAIN) {
            return wrong("a piece of an odd size");
        }
        let new = &request.body[(upload.bytes.len() - first).min(request.body.len())..];
        upload.bytes.extend_from_slice(&new[..state.takes.map_or(new.len(), |most| most.min(new.len()))]);
    }
    if upload.bytes.len() < upload.size {
        let range = upload.bytes.len().checked_sub(1).map(|last| ("Range".into(), format!("bytes=0-{last}")));
        return (308, range.into_iter().collect(), vec![]);
    }
    let id = match &upload.over {
        Some(id) => {
            if !state.files.contains_key(id) {
                return not_found(id);
            }
            change(state, id, &upload.about);
            id.clone()
        }
        None => match new_file(state, &upload.client, &upload.about) {
            Ok((id, file)) => {
                state.files.insert(id.clone(), file);
                id
            }
            Err(answer) => return answer,
        },
    };
    let file = state.files.get_mut(&id).unwrap();
    file.bytes = std::mem::take(&mut upload.bytes);
    let name = file.name.clone();
    *state.writes.entry(name).or_default() += 1;
    state.keep(&id);
    upload.done = Some(id.clone());
    said(json!({"id": id}))
}

fn begin(state: &mut State, client: &str, request: &Request, query: &BTreeMap<String, String>, over: Option<String>) -> Answer {
    let about: Value = serde_json::from_slice(&request.body).unwrap_or_default();
    let size = request.header("x-upload-content-length").and_then(|size| size.parse().ok());
    let (Some("resumable"), Some(size)) = (query.get("uploadType").map(String::as_str), size) else { return no(400, "badRequest", "uploadType") };
    if state.full {
        return no(403, "storageQuotaExceeded", "The user's Drive storage quota has been exceeded.");
    }
    match &over {
        Some(id) if !state.sees(client, id) => return not_found(id),
        Some(_) => {}
        None => {
            if let Err(answer) = new_file(state, client, &about) {
                return answer;
            }
        }
    }
    let id = format!("upload-{}", state.now());
    let way = format!("http://{}{}?uploadType=resumable&upload_id={id}", request.header("host").unwrap_or_default(), request.path());
    state.uploads.insert(id, Upload { about, over, client: client.into(), size, bytes: Vec::new(), done: None });
    (200, vec![("Location".into(), way)], vec![])
}

fn contents(state: &mut State, id: &str, request: &Request) -> Answer {
    state.downloads += 1;
    let file = &state.files[id];
    if file.mime.starts_with("application/vnd.google-apps.") {
        return no(403, "fileNotDownloadable", "Only files with binary content can be downloaded.");
    }
    let bytes = &file.bytes;
    let Some(range) = request.header("range").and_then(|range| range.strip_prefix("bytes=")) else { return (200, vec![], bytes.clone()) };
    let (start, end) = range.split_once('-').unwrap_or((range, ""));
    let start: usize = start.parse().unwrap_or(0);
    let end = end.parse().unwrap_or(usize::MAX).min(bytes.len().saturating_sub(1));
    match bytes.get(start..=end).filter(|part| !part.is_empty()) {
        Some(part) => (206, vec![("Content-Range".into(), format!("bytes {start}-{end}/{}", bytes.len()))], part.to_vec()),
        None => no(416, "requestedRangeNotSatisfiable", "Request range not satisfiable"),
    }
}

fn handle(state: &mut State, request: &Request) -> Answer {
    if let Some(answer) = sign_in(state, request) {
        return answer;
    }
    let Some(client) = state.client(request.header("authorization")) else {
        state.refused += 1;
        return no(401, "authError", "Invalid Credentials");
    };
    if state.trouble.as_deref().is_some_and(|part| request.target.contains(part)) {
        return no(503, "backendError", "Service Unavailable");
    }
    match state.limited.pop_front() {
        Some(status @ (403 | 429)) => return no(status, "userRateLimitExceeded", "User Rate Limit Exceeded"),
        Some(status) => return no(status, "backendError", "Backend Error"),
        None => {}
    }
    if request.method != "GET" && request.header("content-length").is_none() {
        return no(411, "required", "Content-Length");
    }
    let query = request.query();
    let fields = query.get("fields").map_or("kind,id,name,mimeType", String::as_str);
    let path = request.path().to_owned();
    let (uploads, rest) = match path.strip_prefix("/upload/drive/v3/files") {
        Some(rest) => (true, rest),
        None => (false, path.strip_prefix("/drive/v3/files").unwrap_or("?")),
    };
    let id = rest.strip_prefix('/').unwrap_or_default().to_owned();
    let sent: Value = if uploads { Value::Null } else { serde_json::from_slice(&request.body).unwrap_or_default() };
    match (request.method.as_str(), uploads, rest) {
        ("GET", false, "") => list(state, &client, &query),
        ("GET", false, "/generateIds") => {
            let count = query.get("count").and_then(|count| count.parse().ok()).unwrap_or(10);
            let ids: Vec<String> = (0..count).map(|_| state.new_id()).collect();
            said(json!({"kind": "drive#generatedIds", "space": "drive", "ids": ids}))
        }
        ("POST", false, "") => match new_file(state, &client, &sent) {
            Ok((id, file)) => {
                state.files.insert(id.clone(), file);
                state.keep(&id);
                described(&id, &state.files[&id], fields).map_or_else(|answer| answer, said)
            }
            Err(answer) => answer,
        },
        ("GET", false, "?") if path == "/drive/v3/about" => {
            if !query.contains_key("fields") {
                return no(400, "required", "The 'fields' parameter is required for this method.");
            }
            said(json!({"user": {"displayName": "Mock Reader", "emailAddress": "reader@example.com", "permissionId": "mock-person"}}))
        }
        ("POST", true, "") => begin(state, &client, request, &query, None),
        ("PUT", true, _) => piece(state, request, query.get("upload_id").map_or("", String::as_str)),
        (_, _, "?") => no(404, "notFound", "Not Found"),
        _ if !state.sees(&client, &id) => not_found(&id),
        ("PATCH", true, _) => begin(state, &client, request, &query, Some(id)),
        ("PATCH", false, _) => {
            change(state, &id, &sent);
            described(&id, &state.files[&id], fields).map_or_else(|answer| answer, said)
        }
        ("GET", false, _) if query.get("alt").is_some_and(|alt| alt == "media") => contents(state, &id, request),
        ("GET", false, _) => described(&id, &state.files[&id], fields).map_or_else(|answer| answer, said),
        _ => no(404, "notFound", "Not Found"),
    }
}

/// Sends contents as the network of the check wants it: slowly, or only their beginning.
fn send_file(stream: &mut TcpStream, body: &[u8], pace: Option<u64>, cut: Option<usize>) -> std::io::Result<()> {
    let sent = &body[..cut.map_or(body.len(), |cut| cut.min(body.len()))];
    match pace {
        Some(pace) => {
            // Twenty pieces a second.
            for piece in sent.chunks((pace as usize / 20).max(1)) {
                stream.write_all(piece)?;
                stream.flush()?;
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        None => stream.write_all(sent)?,
    }
    stream.flush()?;
    if sent.len() < body.len() {
        return Err(broken_off(stream));
    }
    Ok(())
}

fn broken_off(stream: &TcpStream) -> std::io::Error {
    let _ = stream.shutdown(std::net::Shutdown::Both);
    std::io::Error::other("broken off for the check")
}

/// Answers one request.
pub fn answer(state: &Shared, request: &Request, stream: &mut TcpStream) -> std::io::Result<()> {
    let line = format!("{} {}", request.method, request.target);
    let is_contents = line.contains("alt=media");
    let pace = state.lock().pace;
    if let Some(pace) = pace.filter(|_| line.starts_with("PUT ")) {
        std::thread::sleep(Duration::from_secs_f64(request.body.len() as f64 / pace as f64));
    }
    let ((status, headers, body), lost, network) = {
        let mut state = state.lock();
        state.asked.push(line.clone());
        let answer = handle(&mut state, request);
        let lost = state.lost.front().is_some_and(|part| line.contains(part.as_str()));
        if lost {
            state.lost.pop_front();
        }
        (answer, lost, if is_contents { (state.pace, state.cut) } else { (None, None) })
    };
    if lost {
        return Err(broken_off(stream));
    }
    let reason = match status {
        200 => "OK",
        206 => "Partial Content",
        302 => "Found",
        308 => "Resume Incomplete",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        428 => "Precondition Required",
        429 => "Too Many Requests",
        _ => "Error",
    };
    write!(stream, "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\n", body.len())?;
    for (key, value) in headers {
        write!(stream, "{key}: {value}\r\n")?;
    }
    write!(stream, "\r\n")?;
    let (pace, cut) = if status < 300 { network } else { (None, None) };
    send_file(stream, &body, pace, cut)
}

/// Reads the requests of a connection and has them answered, one after the other.
pub fn connection(stream: TcpStream, answer: &dyn Fn(&Request, &mut TcpStream) -> std::io::Result<()>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut stream = stream;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let mut parts = line.split_whitespace();
        let (method, target) = (parts.next().unwrap_or("").to_owned(), parts.next().unwrap_or("/").to_owned());
        let mut request = Request { method, target, headers: Vec::new(), body: Vec::new() };
        loop {
            let mut header = String::new();
            reader.read_line(&mut header)?;
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((key, value)) = header.split_once(':') {
                request.headers.push((key.trim().to_owned(), value.trim().to_owned()));
            }
        }
        request.body = vec![0; request.header("content-length").and_then(|size| size.parse().ok()).unwrap_or(0)];
        reader.read_exact(&mut request.body)?;
        answer(&request, &mut stream)?;
    }
}

/// Serves `root` on the listener until the process ends.
pub fn serve(root: PathBuf, listener: TcpListener, state: Shared) {
    state.lock().open(&root);
    for stream in listener.incoming().flatten() {
        let state = state.clone();
        std::thread::spawn(move || {
            let _ = connection(stream, &|request, stream| answer(&state, request, stream));
        });
    }
}

/// What the environment wants of the network and of the tokens: how long those work, and `MOCK_PACE` and `MOCK_CUT`.
pub fn wanted() -> (Option<Duration>, Option<u64>, Option<usize>) {
    let number = |name: &str| std::env::var(name).ok().map(|value| value.trim().parse::<u64>().unwrap_or_else(|_| panic!("{name} is a number")));
    (number("MOCK_TOKEN_TTL").map(Duration::from_secs), number("MOCK_PACE"), number("MOCK_CUT").map(|cut| cut as usize))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().expect("usage: mock_drive <folder> [port]"));
    let port = args.next().unwrap_or_else(|| "8787".into());
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).expect("port is busy");
    let state = Shared::default();
    let (lifetime, pace, cut) = wanted();
    {
        let mut state = state.lock();
        state.lifetime = lifetime.unwrap_or(state.lifetime);
        (state.pace, state.cut) = (pace, cut);
    }
    println!("Mock Google Drive: {} on http://127.0.0.1:{port}", root.display());
    serve(root, listener, state);
}
