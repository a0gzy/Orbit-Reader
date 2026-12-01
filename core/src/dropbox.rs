use crate::{
    http,
    moon::{BookVersion, Position},
    progress, Snapshot,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use reqwest::{
    blocking::{Client, Response},
    StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read};

const API: &str = "https://api.dropboxapi.com";
const CONTENT: &str = "https://content.dropboxapi.com";
const SCOPES: &str = "files.metadata.read files.content.read files.content.write";
const SNAPSHOT_FILE: &str = "orbit-progress-v1.json";
const SNAPSHOT_LIMIT: u64 = 8_000_000;
const APP_FILE_LIMIT: u64 = 1_000_000;
pub const BOOK_LIMIT: u64 = crate::books::MAX_BYTES;

#[derive(Clone, Serialize, Deserialize)]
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

fn checked_key(key: &str) -> Result<&str, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("Введите App Key Dropbox".into());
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

pub fn begin_login(key: &str) -> Result<Login, String> {
    begin_login_with(&Config {
        app_key: key.into(),
        ..Config::default()
    })
}

/// `begin_login` for a configuration, which may name a local test server.
pub fn begin_login_with(config: &Config) -> Result<Login, String> {
    let mut login = begin_login_at(&config.app_key)?;
    if let Some(base) = test_base(config)? {
        login.url = login.url.replacen("https://www.dropbox.com", &base, 1);
    }
    Ok(login)
}

fn begin_login_at(key: &str) -> Result<Login, String> {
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
pub fn finish_login(key: &str, verifier: &str, code: &str) -> Result<String, String> {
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
pub fn finish_login_with(config: &Config, verifier: &str, code: &str) -> Result<String, String> {
    let key = &config.app_key;
    let reply = token_request(
        &http::client()?,
        test_base(config)?.as_deref(),
        &[
            ("client_id", checked_key(key)?),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier),
            ("code", code.trim()),
        ],
    )?;
    reply["refresh_token"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "Dropbox не вернул refresh token".into())
}

/// The local test server of a configuration; anything but a loopback address
/// is refused, so a stored setting can never send tokens elsewhere.
pub fn test_base(config: &Config) -> Result<Option<String>, String> {
    let Some(server) = config.test_server.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let url = reqwest::Url::parse(server).map_err(|e| e.to_string())?;
    if url.scheme() != "http" || !matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")) {
        return Err("Тестовый сервер Dropbox должен быть на этом устройстве (http://127.0.0.1:…)".into());
    }
    Ok(Some(server.trim_end_matches('/').to_owned()))
}

fn token_request(client: &Client, base: Option<&str>, form: &[(&str, &str)]) -> Result<Value, String> {
    let r = client
        .post(format!("{}/oauth2/token", base.unwrap_or(API)))
        .form(form)
        .send()
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!(
            "Вход в Dropbox: HTTP {}. Проверьте App Key или повторите вход.",
            r.status().as_u16()
        ));
    }
    r.json().map_err(|e| e.to_string())
}

#[derive(Clone, Deserialize, Debug)]
pub struct File {
    pub name: String,
    #[serde(default)]
    pub path_display: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub rev: String,
    #[serde(default)]
    pub server_modified: String,
    #[serde(default)]
    pub content_hash: Option<String>,
}

pub struct Dropbox {
    client: Client,
    token: String,
    root: String,
    /// Base address of a local test server instead of Dropbox.
    mock_base: Option<String>,
}

fn checked_root(root: &str) -> Result<&str, String> {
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
        return Err("Путь к книгам Dropbox должен начинаться с /, например /Apps/Books".into());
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

    fn message(&self) -> String {
        format!("Dropbox HTTP {} · {}", self.status.as_u16(), self.summary)
    }
}

fn checked(r: Response) -> Result<Response, ApiError> {
    let status = r.status();
    if status.is_success() {
        return Ok(r);
    }
    let error = r.json::<Value>().unwrap_or_default();
    let summary = error["error_summary"].as_str().unwrap_or("запрос отклонён");
    Err(ApiError {
        status,
        summary: summary.chars().take(240).collect(),
    })
}

pub fn content_hash(bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    for block in bytes.chunks(4 * 1024 * 1024) {
        digest.update(Sha256::digest(block));
    }
    format!("{:x}", digest.finalize())
}

impl Dropbox {
    /// Opens a session with the refresh token obtained by `finish_login`.
    pub fn connect(config: &Config, refresh_token: &str) -> Result<Self, String> {
        let root = checked_root(&config.root)?.to_owned();
        let client = http::client()?;
        let base = test_base(config)?;
        let reply = token_request(
            &client,
            base.as_deref(),
            &[
                ("client_id", checked_key(&config.app_key)?),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
            ],
        )?;
        let token = reply["access_token"]
            .as_str()
            .ok_or("Dropbox не вернул access token")?
            .into();
        Ok(Self {
            client,
            token,
            root,
            mock_base: base,
        })
    }

    fn endpoint(&self, host: &str, method: &str) -> String {
        if let Some(mock_base) = &self.mock_base {
            return format!("{mock_base}/2/files/{method}");
        }
        format!("{host}/2/files/{method}")
    }

    fn rpc(&self, method: &str, args: Value) -> Result<Response, String> {
        self.client
            .post(self.endpoint(API, method))
            .bearer_auth(&self.token)
            .json(&args)
            .send()
            .map_err(|e| e.to_string())
    }

    fn list(&self, path: &str) -> Result<Option<Vec<File>>, String> {
        let res = self.rpc("list_folder", json!({"path":path,"recursive":false}))?;
        let mut page: Value = match checked(res) {
            Ok(r) => r.json().map_err(|e| e.to_string())?,
            Err(e) if e.not_found() => return Ok(None),
            Err(e) => return Err(e.message()),
        };
        let mut files = Vec::new();
        loop {
            let entries = page["entries"]
                .as_array()
                .ok_or("Dropbox вернул список в неизвестном формате")?;
            for entry in entries.iter().filter(|v| v[".tag"] == "file") {
                files.push(serde_json::from_value(entry.clone()).map_err(|e| e.to_string())?);
            }
            if page["has_more"] != true {
                return Ok(Some(files));
            }
            let cursor = page["cursor"]
                .as_str()
                .ok_or("Dropbox не вернул курсор списка")?;
            page = checked(self.rpc("list_folder/continue", json!({"cursor":cursor}))?)
                .map_err(|e| e.message())?
                .json()
                .map_err(|e| e.to_string())?;
        }
    }

    pub fn books(&self) -> Result<Vec<File>, String> {
        self.list(&self.root)?
            .ok_or_else(|| format!("В Dropbox нет папки {}", self.root))
    }

    fn download(&self, path: &str, limit: u64) -> Result<Option<(Vec<u8>, File)>, String> {
        let res = self
            .client
            .post(self.endpoint(CONTENT, "download"))
            .bearer_auth(&self.token)
            .header("Dropbox-API-Arg", header_arg(&json!({"path":path})))
            .send()
            .map_err(|e| e.to_string())?;
        let res = match checked(res) {
            Ok(r) => r,
            Err(e) if e.not_found() => return Ok(None),
            Err(e) => return Err(e.message()),
        };
        let meta: File = res
            .headers()
            .get("Dropbox-API-Result")
            .ok_or("Dropbox не вернул метаданные файла")
            .and_then(|v| v.to_str().map_err(|_| "Неверные метаданные файла Dropbox"))
            .and_then(|s| {
                serde_json::from_str(s).map_err(|_| "Неверные метаданные файла Dropbox")
            })?;
        if meta.size > limit {
            return Err("Файл Dropbox слишком большой".into());
        }
        let mut bytes = Vec::new();
        res.take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 != meta.size {
            return Err("Загруженный файл Dropbox имеет неверный размер".into());
        }
        Ok(Some((bytes, meta)))
    }

    /// Bytes `start..start + len` of a book file as it is at `file.rev`: enough
    /// to read the cover of an EPUB without downloading the whole book.
    pub fn read_range(&self, file: &File, start: u64, len: u64) -> Result<Vec<u8>, String> {
        if start >= file.size || len == 0 {
            return Ok(Vec::new());
        }
        let end = (start + len).min(file.size) - 1;
        let res = self
            .client
            .post(self.endpoint(CONTENT, "download"))
            .bearer_auth(&self.token)
            .header(
                "Dropbox-API-Arg",
                header_arg(&json!({"path": format!("{}/{}", self.root, file.name)})),
            )
            .header("Range", format!("bytes={start}-{end}"))
            .send()
            .map_err(|e| e.to_string())?;
        let res = checked(res).map_err(|e| e.message())?;
        let partial = res.status() == StatusCode::PARTIAL_CONTENT;
        let rev = res
            .headers()
            .get("Dropbox-API-Result")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| serde_json::from_str::<File>(s).ok())
            .map(|meta| meta.rev);
        if rev.is_some_and(|rev| rev != file.rev) {
            return Err("Книга изменилась в Dropbox. Обновите список.".into());
        }
        let mut bytes = Vec::new();
        if partial {
            res.take(end - start + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        } else {
            // A server that ignores ranges sends the file from its start.
            res.take(end + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            bytes.drain(..(start as usize).min(bytes.len()));
        }
        Ok(bytes)
    }

    pub fn download_book(&self, file: &File) -> Result<Vec<u8>, String> {
        let (bytes, meta) = self
            .download(&format!("{}/{}", self.root, file.name), BOOK_LIMIT)?
            .ok_or("Книга исчезла из Dropbox")?;
        if file.rev != meta.rev
            || meta
                .content_hash
                .as_deref()
                .is_some_and(|h| h != content_hash(&bytes))
        {
            return Err("Книга изменилась в Dropbox. Обновите список и попробуйте снова.".into());
        }
        Ok(bytes)
    }

    fn upload(&self, path: &str, mode: Value, bytes: Vec<u8>) -> Result<Response, String> {
        let arg = json!({"path":path,"mode":mode,"autorename":false,"strict_conflict":true});
        self.client
            .post(self.endpoint(CONTENT, "upload"))
            .bearer_auth(&self.token)
            .header("Content-Type", "application/octet-stream")
            .header("Dropbox-API-Arg", header_arg(&arg))
            .body(bytes)
            .send()
            .map_err(|e| e.to_string())
    }

    pub fn upload_book(&self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        if !filename(name) {
            return Err("Недопустимое имя файла книги".into());
        }
        let path = format!("{}/{name}", self.root);
        let hash = content_hash(&bytes);
        match checked(self.upload(&path, json!("add"), bytes)?) {
            Ok(_) => Ok(()),
            Err(e) if e.file_exists() => {
                let meta: File = checked(self.rpc("get_metadata", json!({"path":path}))?)
                    .map_err(|e| e.message())?
                    .json()
                    .map_err(|e| e.to_string())?;
                if meta.content_hash.as_deref() == Some(hash.as_str()) {
                    Ok(())
                } else {
                    Err(format!("В Dropbox уже есть другой файл «{name}». Выберите уникальное имя исходного файла."))
                }
            }
            Err(e) => Err(e.message()),
        }
    }

    /// A small file of the app itself (such as exported settings) in the
    /// books folder, or None when there is none. Only names starting with
    /// "orbit-" are allowed, so books and Moon+ files are never touched.
    pub fn read_app_file(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let path = self.app_file_path(name)?;
        Ok(self.download(&path, APP_FILE_LIMIT)?.map(|(data, _)| data))
    }

    /// Saves a small file of the app in the books folder, replacing the old one.
    pub fn write_app_file(&self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        let path = self.app_file_path(name)?;
        if bytes.len() as u64 > APP_FILE_LIMIT {
            return Err("Файл слишком большой для Dropbox".into());
        }
        checked(self.upload(&path, json!("overwrite"), bytes)?).map_err(|e| e.message())?;
        Ok(())
    }

    fn app_file_path(&self, name: &str) -> Result<String, String> {
        if !filename(name) || !name.starts_with("orbit-") || name == SNAPSHOT_FILE {
            return Err("Недопустимое имя файла приложения".into());
        }
        Ok(format!("{}/{name}", self.root))
    }

    pub fn read_snapshot(&self) -> Result<(Option<Snapshot>, Option<String>), String> {
        let Some((data, file)) =
            self.download(&format!("{}/{SNAPSHOT_FILE}", self.root), SNAPSHOT_LIMIT)?
        else {
            return Ok((None, None));
        };
        Ok((Some(progress::decode_snapshot(&data)?), Some(file.rev)))
    }

    pub fn write_snapshot(
        &self,
        snapshot: &Snapshot,
        expected: Option<String>,
    ) -> Result<(), String> {
        let mode = match expected {
            Some(rev) => json!({".tag":"update","update":rev}),
            None => json!("add"),
        };
        let body = serde_json::to_vec(snapshot).map_err(|e| e.to_string())?;
        if body.len() as u64 > SNAPSHOT_LIMIT {
            return Err("Данные синхронизации Dropbox превышают 8 МБ".into());
        }
        match checked(self.upload(&format!("{}/{SNAPSHOT_FILE}", self.root), mode, body)?) {
            Ok(_) => Ok(()),
            Err(e) if e.status == StatusCode::CONFLICT => Err(format!(
                "Не удалось сохранить прогресс Dropbox. Обновите данные и повторите обмен. {}",
                e.message()
            )),
            Err(e) => Err(e.message()),
        }
    }

    fn moon_files(&self) -> Result<(Option<String>, BTreeMap<String, File>), String> {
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
    ) -> Result<Vec<MoonPosition>, String> {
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
            .books()?
            .into_iter()
            .map(|file| (file.name.to_lowercase(), file))
            .collect();
        let mut positions = Vec::new();
        for (name, book, file) in missing {
            if let Some((bytes, meta)) = self.download(&file.path_display, 65_536)? {
                let position = std::str::from_utf8(&bytes).ok().and_then(Position::parse);
                let target = (|| {
                    let position = position.as_ref().ok_or("Файл .po не разобран")?;
                    let mut book = book.clone();
                    let cloud_file = available
                        .get(name)
                        .ok_or("В папке Dropbox нет исходного файла книги с этим именем")?;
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

    pub fn write_moon_position(
        &self,
        name: &str,
        mut book: BookVersion,
        progress: &crate::Progress,
        device: &str,
        seen: Option<&str>,
    ) -> Result<String, String> {
        if !filename(name) || progress.text_revision.as_ref() != Some(&book.text_revision) {
            return Err("Позиция относится к другой разбивке текста этой книги".into());
        }
        let path = format!("{}/{name}", self.root);
        let cloud_file: File = checked(self.rpc("get_metadata", json!({"path":path}))?)
            .map_err(|e| e.message())?
            .json()
            .map_err(|e| e.to_string())?;
        book.verify(cloud_file.content_hash.as_deref())?;
        let (chapter, offset) = crate::moon::encode(&book, progress.chapter, progress.offset)?;
        if chapter == 0 && offset == 0 {
            return Err("Moon+ Reader не принимает из облака самое начало книги".into());
        }
        let (cache, files) = self.moon_files()?;
        let (path, mode) = if let Some(old) = files.get(&name.to_lowercase()) {
            if Some(old.rev.as_str()) != seen {
                return Err(
                    "В Dropbox есть новая позиция Moon+ Reader. Сначала синхронизируйте книгу."
                        .into(),
                );
            }
            (
                old.path_display.clone(),
                json!({".tag":"update","update":old.rev}),
            )
        } else {
            let cache = cache.ok_or(
                "В Dropbox пока нет папки Cache. Синхронизируйте любую книгу в Moon+ Reader.",
            )?;
            (format!("{cache}/{name}.po"), json!("add"))
        };
        let bytes = format!(
            "{device}*{chapter}@0#{offset}:{}",
            crate::moon::percent(progress.percent)
        )
        .into_bytes();
        let reply: File = checked(self.upload(&path, mode, bytes)?)
            .map_err(|e| e.message())?
            .json()
            .map_err(|e| e.to_string())?;
        Ok(reply.rev)
    }
}

#[derive(Clone)]
pub struct MoonPosition {
    pub book_id: String,
    pub revision: String,
    /// Dropbox server time of the `.po` file, seconds since the Unix epoch.
    pub modified: u64,
    pub position: Option<Position>,
    pub target: Result<crate::moon::Located, String>,
}

/// Parses Dropbox timestamps such as `2026-11-25T12:34:56Z`.
fn epoch(stamp: &str) -> Option<u64> {
    let number = |range: std::ops::Range<usize>| stamp.get(range)?.parse::<u64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from civil date (proleptic Gregorian), counted from 1970-01-01.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y / 400;
    let year_of_era = y - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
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
        assert_eq!(epoch("1970-01-02T00:00:01Z"), Some(86_401));
        assert_eq!(epoch("2026-11-25T12:34:56Z"), Some(1_795_610_096));
        assert_eq!(epoch("yesterday"), None);
        let path = json!({"path":"/Apps/Books/.Moon%2B/Cache/Тени📖.epub.po"});
        let header = header_arg(&path);
        assert!(header.is_ascii());
        assert_eq!(serde_json::from_str::<Value>(&header).unwrap(), path);
        assert_eq!(checked_root("/Apps/Books/").unwrap(), "/Apps/Books");
        assert!(checked_root("/Apps/../Books").is_err());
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
        let client = Dropbox {
            client: http::client().unwrap(),
            token: "fixture".into(),
            root: "/Apps/Books".into(),
            mock_base: Some(base),
        };
        let listed = client.books().unwrap();
        assert_eq!(listed[0].name, name);
        assert_eq!(client.download_book(&listed[0]).unwrap(), contents);
        let (snapshot, rev) = client.read_snapshot().unwrap();
        let snapshot = snapshot.unwrap();
        assert_eq!(snapshot.statistics["book"]["phone"].words, 600);
        let book = BookVersion {
            id: "book".into(),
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
        assert_eq!(written.result.unwrap(), "from-pc");
        client.upload_book(name, contents.to_vec()).unwrap();
        let error = client
            .write_moon_position(name, book, &progress, "orbit-fixture", Some("from-pc"))
            .unwrap_err();
        assert!(error.contains("новая позиция"));
        server.join().unwrap();
    }
}
