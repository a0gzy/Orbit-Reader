use crate::{dropbox::{Dropbox, MoonPosition}, Progress, Settings, Snapshot};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};
pub fn client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())
}
fn checked(r: reqwest::blocking::Response) -> Result<reqwest::blocking::Response, String> {
    r.error_for_status().map_err(|e| e.to_string())
}
fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("OrbitReader", "google-refresh-token").map_err(|e| e.to_string())
}
pub fn disconnect() -> Result<(), String> {
    entry()?.delete_credential().map_err(|e| e.to_string())
}
pub fn login(settings: &Settings) -> Result<String, String> {
    if settings.client_id.trim().is_empty() {
        return Err("Введите свой Google OAuth Client ID (Desktop app)".into());
    }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let redirect = format!(
        "http://127.0.0.1:{}/",
        listener.local_addr().unwrap().port()
    );
    let mut random = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut random);
    let verifier = URL_SAFE_NO_PAD.encode(random);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    rand::thread_rng().fill_bytes(&mut random);
    let state = URL_SAFE_NO_PAD.encode(random);
    let mut url = reqwest::Url::parse("https://accounts.google.com/o/oauth2/v2/auth").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", settings.client_id.as_str()),
        ("redirect_uri", &redirect),
        ("response_type", "code"),
        ("scope", "https://www.googleapis.com/auth/drive.file"),
        ("access_type", "offline"),
        ("prompt", "consent"),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
        ("state", &state),
    ]);
    webbrowser::open(url.as_str()).map_err(|e| e.to_string())?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(180) {
        if let Ok((mut stream, _)) = listener.accept() {
            stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
            let mut b = [0u8; 8192];
            let n = stream.read(&mut b).map_err(|e| e.to_string())?;
            let line = String::from_utf8_lossy(&b[..n]);
            let path = line.split_whitespace().nth(1).unwrap_or("/");
            let u = reqwest::Url::parse(&format!("http://localhost{path}"))
                .map_err(|e| e.to_string())?;
            let pairs: std::collections::HashMap<String, String> =
                u.query_pairs().into_owned().collect();
            if pairs.get("state") != Some(&state) {
                let _ = stream.write_all(
                    b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\nInvalid state",
                );
                continue;
            }
            let _=stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\n\r\nReturn to Orbit Reader.");
            let code = pairs.get("code").ok_or("Google: вход отменён")?;
            let v: Value = checked(
                client()?
                    .post("https://oauth2.googleapis.com/token")
                    .form(&[
                        ("client_id", settings.client_id.as_str()),
                        ("client_secret", settings.client_secret.as_str()),
                        ("code", code),
                        ("code_verifier", &verifier),
                        ("redirect_uri", &redirect),
                        ("grant_type", "authorization_code"),
                    ])
                    .send()
                    .map_err(|e| e.to_string())?,
            )?
            .json()
            .map_err(|e| e.to_string())?;
            let token = v["refresh_token"]
                .as_str()
                .ok_or("Google не вернул refresh token")?;
            entry()?.set_password(token).map_err(|e| e.to_string())?;
            return Ok("Google Drive подключён. Токен сохранён в хранилище Windows.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("Время входа истекло. Попробуйте снова.".into())
}
fn access(s: &Settings) -> Result<String, String> {
    let token = entry()?
        .get_password()
        .map_err(|_| "Сначала войдите в Google")?;
    let v: Value = checked(
        client()?
            .post("https://oauth2.googleapis.com/token")
            .form(&[
                ("client_id", s.client_id.as_str()),
                ("client_secret", s.client_secret.as_str()),
                ("refresh_token", &token),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .map_err(|e| e.to_string())?,
    )?
    .json()
    .map_err(|e| e.to_string())?;
    v["access_token"]
        .as_str()
        .map(str::to_string)
        .ok_or("Нет access token".into())
}
fn drive_id(c: &Client, token: &str) -> Result<Option<String>, String> {
    let v: Value = checked(
        c.get("https://www.googleapis.com/drive/v3/files")
            .bearer_auth(token)
            .query(&[
                ("q", "name = 'orbit-progress-v1.json' and trashed = false"),
                ("fields", "files(id,name)"),
                ("pageSize", "100"),
            ])
            .send()
            .map_err(|e| e.to_string())?,
    )?
    .json()
    .map_err(|e| e.to_string())?;
    let files = v["files"].as_array().ok_or("Неверный ответ Drive")?;
    if files.len() > 1 {
        return Err(
            "В Drive несколько orbit-progress-v1.json. Уберите дубликаты перед синхронизацией."
                .into(),
        );
    }
    Ok(files
        .first()
        .and_then(|x| x["id"].as_str())
        .map(str::to_string))
}
fn validate(v: Snapshot) -> Result<Snapshot, String> {
    if v.version != 1
        || v.progress
            .iter()
            .any(|p| !p.percent.is_finite() || p.percent < 0.0 || p.percent > 1.0)
        || v.statistics.values().flat_map(|devices| devices.values())
            .any(|s| !s.seconds.is_finite() || s.seconds < 0.0)
    {
        return Err("Неподдерживаемый формат прогресса".into());
    }
    Ok(v)
}
pub fn read_snapshot(path: &std::path::Path) -> Result<Snapshot, String> {
    let b = fs::read(path).map_err(|e| e.to_string())?;
    decode_snapshot(&b)
}

pub fn decode_snapshot(b: &[u8]) -> Result<Snapshot, String> {
    if b.len() > 8_000_000 {
        return Err("Файл прогресса слишком большой".into());
    }
    validate(serde_json::from_slice(b).map_err(|e| e.to_string())?)
}

pub struct Channels {
    pub regular: Vec<Snapshot>,
    pub regular_error: Option<String>,
    pub dropbox: Option<Snapshot>,
    pub dropbox_revision: Option<String>,
    pub metadata_error: Option<String>,
    pub moon: Vec<MoonPosition>,
    pub moon_error: Option<String>,
}

pub fn read_channels(
    settings: &Settings,
    moon_names: &BTreeMap<String, crate::moon::BookVersion>,
    moon_seen: &BTreeMap<String, String>,
) -> Result<Channels, String> {
    let mut out = Channels {
        regular: vec![], regular_error: None, dropbox: None, dropbox_revision: None,
        metadata_error: None, moon: vec![], moon_error: None,
    };
    if settings.dropbox.enabled {
        let client = Dropbox::connect(&settings.dropbox)?;
        match client.moon_positions(moon_names, moon_seen) {
            Ok(moon) => out.moon = moon,
            Err(error) => out.moon_error = Some(error),
        }
        match client.read_snapshot() {
            Ok((snapshot, revision)) => {
                out.dropbox = snapshot;
                out.dropbox_revision = revision;
            }
            Err(error) => out.metadata_error = Some(error),
        }
    }
    match pull(settings) {
        Ok(regular) => out.regular = regular,
        Err(error) if settings.dropbox.enabled => out.regular_error = Some(error),
        Err(error) => return Err(error),
    }
    Ok(out)
}

pub struct Published {
    pub log: Vec<String>,
    pub moon: Option<crate::moon::Written>,
}

pub fn publish_channels(
    settings: &Settings,
    snapshot: &Snapshot,
    expected_remote: Option<&str>,
    dropbox_revision: Result<Option<String>, String>,
    moon: Option<crate::moon::WriteRequest>,
) -> Published {
    let mut log = Vec::new();
    let mut moon_result = None;
    if settings.dropbox.enabled {
        match Dropbox::connect(&settings.dropbox) {
            Ok(client) => {
                moon_result = moon.map(|request| request.run(&client));
                let result = dropbox_revision.and_then(|revision| client.write_snapshot(snapshot, revision));
                log.push(match result {
                    Ok(()) => "OK: Dropbox".into(),
                    Err(error) => format!("Метаданные Orbit Reader · {error}"),
                });
            }
            Err(error) => {
                moon_result = moon.map(|request| request.failed(error.clone()));
                log.push(format!("Ошибка Dropbox: {error}"));
            }
        }
    }
    if settings.folder_enabled || settings.drive_enabled || settings.post_enabled {
        match expected_remote {
            Some(expected) => match pull(settings) {
                Ok(remote) if crate::books::digest(&serde_json::to_vec(&remote).unwrap()) == expected => {
                    log.extend(push(settings, snapshot));
                }
                Ok(_) => log.push("Удалённый прогресс изменился. Повторите синхронизацию.".into()),
                Err(error) => log.push(format!("Не удалось повторно проверить прогресс: {error}")),
            }
            None => log.push("Дополнительные каналы недоступны. Их данные ожидают отправки.".into()),
        }
    }
    Published { log, moon: moon_result }
}
pub fn pull(s: &Settings) -> Result<Vec<Snapshot>, String> {
    let mut out = vec![];
    let c = client()?;
    if s.folder_enabled {
        let p = std::path::Path::new(&s.folder).join("orbit-progress-v1.json");
        if p.exists() {
            out.push(read_snapshot(&p)?)
        } else if !std::path::Path::new(&s.folder).is_dir() {
            return Err("Папка синхронизации недоступна".into());
        }
    }
    if s.drive_enabled {
        let token = access(s)?;
        if let Some(id) = drive_id(&c, &token)? {
            let v = checked(
                c.get(format!(
                    "https://www.googleapis.com/drive/v3/files/{id}?alt=media"
                ))
                .bearer_auth(&token)
                .send()
                .map_err(|e| e.to_string())?,
            )?
            .json()
            .map_err(|e| e.to_string())?;
            out.push(validate(v)?);
        }
    }
    if s.post_enabled && !s.get_url.trim().is_empty() {
        let url = safe_url(&s.get_url)?;
        let token = api_token();
        let r = c
            .get(url)
            .bearer_auth(token)
            .send()
            .map_err(|e| e.to_string())?;
        out.push(validate(checked(r)?.json().map_err(|e| e.to_string())?)?);
    }
    Ok(out)
}
pub fn safe_url(s: &str) -> Result<reqwest::Url, String> {
    let u = reqwest::Url::parse(s).map_err(|e| e.to_string())?;
    if u.scheme() != "https"
        && !(u.scheme() == "http"
            && matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")))
    {
        return Err("Для сервера нужен HTTPS (HTTP допустим только localhost)".into());
    }
    Ok(u)
}
pub fn api_token() -> String {
    keyring::Entry::new("OrbitReader", "api-token")
        .ok()
        .and_then(|e| e.get_password().ok())
        .unwrap_or_default()
}
pub fn save_api_token(t: &str) -> Result<(), String> {
    keyring::Entry::new("OrbitReader", "api-token")
        .map_err(|e| e.to_string())?
        .set_password(t)
        .map_err(|e| e.to_string())
}
pub fn push(s: &Settings, snap: &Snapshot) -> Vec<String> {
    let mut log = vec![];
    let c = match client() {
        Ok(c) => c,
        Err(e) => return vec![e],
    };
    if s.folder_enabled {
        let r = crate::atomic(
            &std::path::Path::new(&s.folder).join("orbit-progress-v1.json"),
            snap,
        );
        log.push(match r {
            Ok(_) => "OK: папка".into(),
            Err(e) => format!("Ошибка папки: {e}"),
        });
    }
    if s.drive_enabled {
        let r = (|| -> Result<(), String> {
            let token = access(s)?;
            let id = drive_id(&c, &token)?;
            if let Some(id) = id {
                checked(
                    c.patch(format!(
                        "https://www.googleapis.com/upload/drive/v3/files/{id}?uploadType=media"
                    ))
                    .bearer_auth(&token)
                    .json(snap)
                    .send()
                    .map_err(|e| e.to_string())?,
                )?;
            } else {
                let boundary = "orbit_reader_json_boundary";
                let body=format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{}\r\n--{boundary}\r\nContent-Type: application/json\r\n\r\n{}\r\n--{boundary}--\r\n",json!({"name":"orbit-progress-v1.json"}),serde_json::to_string(snap).unwrap());
                checked(
                    c.post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart")
                        .bearer_auth(&token)
                        .header(
                            "Content-Type",
                            format!("multipart/related; boundary={boundary}"),
                        )
                        .body(body)
                        .send()
                        .map_err(|e| e.to_string())?,
                )?;
            }
            Ok(())
        })();
        log.push(match r {
            Ok(_) => "OK: Google Drive".into(),
            Err(e) => format!("Ошибка Drive: {e}"),
        });
    }
    if s.post_enabled {
        let r = (|| -> Result<(), String> {
            let url = safe_url(&s.post_url)?;
            checked(
                c.post(url)
                    .bearer_auth(api_token())
                    .json(snap)
                    .send()
                    .map_err(|e| e.to_string())?,
            )?;
            Ok(())
        })();
        log.push(match r {
            Ok(_) => "OK: POST API".into(),
            Err(e) => format!("Ошибка API: {e}"),
        });
    }
    if log.is_empty() {
        log.push("Не выбрано ни одного канала синхронизации".into())
    }
    log
}
pub fn parse_po(s: &str) -> Result<(String, String), String> {
    let (device, rest) = s
        .trim()
        .split_once('*')
        .ok_or("Ожидается device*position|extra")?;
    let pos = rest;
    if device.is_empty() || pos.is_empty() {
        return Err("Пустая позиция".into());
    }
    legacy_coordinates(pos)?;
    Ok((device.into(), pos.into()))
}
pub fn legacy_coordinates(raw: &str) -> Result<(i64, i64, i64, i64), String> {
    let (position, extra) = match raw.split_once('|') {
        Some((a, b)) => (
            a,
            Some(
                b.parse::<i64>()
                    .map_err(|_| "Некорректное дополнительное значение .po")?,
            ),
        ),
        None => (raw, None),
    };
    let number = |s: &str| {
        s.parse::<i64>()
            .map_err(|_| "Некорректная числовая позиция .po".to_string())
    };
    let (chapter, split, rest) = if let Some((prefix, rest)) = position.split_once('#') {
        let (chapter, split) = prefix.split_once('@').unwrap_or((prefix, "0"));
        (number(chapter)?, number(split)?, rest)
    } else {
        (0, 0, position)
    };
    let offset = number(rest.split(':').next().unwrap_or(rest))?.max(0);
    Ok((chapter, split, offset, extra.unwrap_or(-1)))
}
#[allow(dead_code)]
fn _progress_type(_: Progress) {}
