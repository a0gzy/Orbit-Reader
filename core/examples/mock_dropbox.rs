//! A local stand-in for Dropbox, for checks of the sync code without a real
//! account: a folder on disk served with the few API calls the apps use
//! (token, list_folder, download with ranges, upload, get_metadata).
//!
//!   cargo run -p orbit-core --example mock_dropbox -- <folder> [port]
//!
//! Dropbox paths map onto the folder: `/Apps/Books/a.epub` is
//! `<folder>/Apps/Books/a.epub`. Sign-in at `/oauth2/authorize` shows the
//! code `mock-code`; any code and refresh token are accepted.
#![allow(dead_code)]
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

pub fn content_hash(bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    for block in bytes.chunks(4 * 1024 * 1024) {
        digest.update(Sha256::digest(block));
    }
    format!("{:x}", digest.finalize())
}

fn local(root: &Path, path: &str) -> Option<PathBuf> {
    let mut out = root.to_path_buf();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if part == ".." || part.contains('\\') {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

fn meta(path: &Path, shown: &str) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    let modified = fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(json!({
        ".tag": "file",
        "name": path.file_name()?.to_string_lossy(),
        "path_display": shown,
        "size": bytes.len(),
        "rev": content_hash(&bytes)[..16].to_owned(),
        "content_hash": content_hash(&bytes),
        "server_modified": stamp(modified),
    }))
}

fn stamp(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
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
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

fn not_found() -> (u16, Vec<(String, String)>, Vec<u8>) {
    (409, vec![], br#"{"error_summary":"path/not_found/.."}"#.to_vec())
}

fn reply(stream: &mut TcpStream, status: u16, headers: &[(String, String)], body: &[u8]) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        206 => "Partial Content",
        409 => "Conflict",
        _ => "Error",
    };
    write!(stream, "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\n", body.len())?;
    for (key, value) in headers {
        write!(stream, "{key}: {value}\r\n")?;
    }
    write!(stream, "\r\n")?;
    stream.write_all(body)?;
    stream.flush()
}

/// Non-ASCII characters in the result header are escaped, as Dropbox does.
fn header_json(value: &Value) -> String {
    let mut out = String::new();
    for ch in value.to_string().chars() {
        if ch.is_ascii() {
            out.push(ch);
        } else {
            for unit in ch.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

fn handle(root: &Path, method: &str, target: &str, headers: &[(String, String)], body: &[u8]) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let header = |name: &str| {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };
    let arg: Value = header("dropbox-api-arg")
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or(Value::Null);
    let rpc: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let path = target.split('?').next().unwrap_or(target);
    match (method, path) {
        ("GET", "/oauth2/authorize") => (
            200,
            vec![("Content-Type".into(), "text/html; charset=utf-8".into())],
            "<html><body style='font:24px sans-serif;padding:40px'>Тестовый Dropbox. Код входа:<h1>mock-code</h1></body></html>"
                .as_bytes()
                .to_vec(),
        ),
        ("POST", "/oauth2/token") => (
            200,
            vec![],
            json!({"access_token":"mock-access","refresh_token":"mock-refresh","token_type":"bearer","expires_in":14400})
                .to_string()
                .into_bytes(),
        ),
        ("POST", "/2/files/list_folder") => {
            let shown = rpc["path"].as_str().unwrap_or("");
            let Some(dir) = local(root, shown).filter(|d| d.is_dir()) else {
                return not_found();
            };
            let mut entries = Vec::new();
            if let Ok(read) = fs::read_dir(&dir) {
                for item in read.flatten() {
                    let name = item.file_name().to_string_lossy().into_owned();
                    let shown = format!("{shown}/{name}");
                    if item.path().is_dir() {
                        entries.push(json!({".tag":"folder","name":name,"path_display":shown}));
                    } else if let Some(m) = meta(&item.path(), &shown) {
                        entries.push(m);
                    }
                }
            }
            (200, vec![], json!({"entries":entries,"has_more":false,"cursor":"end"}).to_string().into_bytes())
        }
        ("POST", "/2/files/list_folder/continue") => {
            (200, vec![], json!({"entries":[],"has_more":false,"cursor":"end"}).to_string().into_bytes())
        }
        ("POST", "/2/files/get_metadata") => {
            let shown = rpc["path"].as_str().unwrap_or("");
            match local(root, shown).and_then(|p| meta(&p, shown)) {
                Some(m) => (200, vec![], m.to_string().into_bytes()),
                None => not_found(),
            }
        }
        ("POST", "/2/files/download") => {
            let shown = arg["path"].as_str().unwrap_or("");
            let Some(file) = local(root, shown).filter(|p| p.is_file()) else {
                return not_found();
            };
            let bytes = fs::read(&file).unwrap_or_default();
            let m = meta(&file, shown).unwrap();
            let mut headers = vec![("Dropbox-API-Result".to_owned(), header_json(&m))];
            if let Some(range) = header("range").and_then(|r| r.strip_prefix("bytes=")) {
                let (start, end) = range.split_once('-').unwrap_or((range, ""));
                let start: usize = start.parse().unwrap_or(0);
                let end: usize = end.parse().unwrap_or(bytes.len().saturating_sub(1));
                let end = end.min(bytes.len().saturating_sub(1));
                headers.push(("Content-Range".into(), format!("bytes {start}-{end}/{}", bytes.len())));
                let part = bytes.get(start..=end).unwrap_or(&[]).to_vec();
                return (206, headers, part);
            }
            (200, headers, bytes)
        }
        ("POST", "/2/files/upload") => {
            let shown = arg["path"].as_str().unwrap_or("");
            let Some(file) = local(root, shown) else {
                return not_found();
            };
            let existing = meta(&file, shown);
            let mode = &arg["mode"];
            let allowed = match (mode.as_str(), mode[".tag"].as_str(), &existing) {
                (Some("add"), _, None) => true,
                (Some("add"), _, Some(m)) => m["content_hash"] == content_hash(body),
                (_, Some("update"), Some(m)) => m["rev"] == mode["update"],
                (Some("overwrite"), _, _) => true,
                _ => false,
            };
            if !allowed {
                return (409, vec![], br#"{"error_summary":"path/conflict/file/.."}"#.to_vec());
            }
            if let Some(parent) = file.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if fs::write(&file, body).is_err() {
                return (500, vec![], b"{}".to_vec());
            }
            (200, vec![], meta(&file, shown).unwrap().to_string().into_bytes())
        }
        _ => (404, vec![], b"{}".to_vec()),
    }
}

fn connection(root: PathBuf, stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut stream = stream;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let mut parts = line.split_whitespace();
        let (method, target) = (parts.next().unwrap_or("").to_owned(), parts.next().unwrap_or("/").to_owned());
        let mut headers = Vec::new();
        loop {
            let mut header = String::new();
            reader.read_line(&mut header)?;
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((k, v)) = header.split_once(':') {
                headers.push((k.trim().to_owned(), v.trim().to_owned()));
            }
        }
        let size: usize = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0; size];
        reader.read_exact(&mut body)?;
        let (status, extra, out) = handle(&root, &method, &target, &headers, &body);
        reply(&mut stream, status, &extra, &out)?;
    }
}

/// Serves `root` on the listener until the process ends.
pub fn serve(root: PathBuf, listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        let root = root.clone();
        std::thread::spawn(move || {
            let _ = connection(root, stream);
        });
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().expect("usage: mock_dropbox <folder> [port]"));
    let port = args.next().unwrap_or_else(|| "8787".into());
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).expect("port is busy");
    println!("Mock Dropbox: {} on http://127.0.0.1:{port}", root.display());
    serve(root, listener);
}
