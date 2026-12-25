//! Dropbox and Google Drive on one port, for checks of an app that is signed in
//! to both: `mock_dropbox` and `mock_drive` behind one address. Theirs do not
//! meet: `/2/...` and `/oauth2/...` are Dropbox, everything else is Google.
//!
//!   cargo run -p orbit-core --example mock_clouds -- <folder> [port]
//!
//! Books of Dropbox lie in `<folder>/Apps/Books`, those of Drive in
//! `<folder>/Drive/<id>`. The environment works for both, see there.
#![allow(dead_code)]
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
};

#[path = "mock_drive.rs"]
pub mod drive;
#[path = "mock_dropbox.rs"]
pub mod dropbox;

/// Hands a request on to the server at `there`, and its answer back as it comes: slowly, or only its beginning.
fn hand_on(there: SocketAddr, request: &drive::Request, stream: &mut TcpStream) -> std::io::Result<()> {
    let mut other = TcpStream::connect(there)?;
    let mut head = format!("{} {} HTTP/1.1\r\n", request.method, request.target);
    request.headers.iter().for_each(|(key, value)| head.push_str(&format!("{key}: {value}\r\n")));
    other.write_all(format!("{head}\r\n").as_bytes())?;
    other.write_all(&request.body)?;
    let mut other = BufReader::new(other);
    let mut left = 0;
    loop {
        let mut line = String::new();
        if other.read_line(&mut line)? == 0 {
            return Err(broken_off(stream));
        }
        stream.write_all(line.as_bytes())?;
        match line.trim_end().split_once(':') {
            Some((key, value)) if key.eq_ignore_ascii_case("content-length") => left = value.trim().parse().unwrap_or(0),
            _ if line.trim_end().is_empty() => break,
            _ => {}
        }
    }
    let mut piece = [0; 16 * 1024];
    while left > 0 {
        let count = other.read(&mut piece[..left.min(16 * 1024)])?;
        if count == 0 {
            return Err(broken_off(stream));
        }
        stream.write_all(&piece[..count])?;
        left -= count;
    }
    stream.flush()
}

fn broken_off(stream: &TcpStream) -> std::io::Error {
    let _ = stream.shutdown(std::net::Shutdown::Both);
    std::io::Error::other("broken off for the check")
}

/// Serves both on the listener until the process ends.
pub fn serve(root: PathBuf, listener: TcpListener, dropbox: dropbox::Shared, drive: drive::Shared) {
    let inner = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let there = inner.local_addr().expect("its address");
    drive.lock().open(&root);
    std::thread::spawn(move || dropbox::serve(root, inner, dropbox));
    for stream in listener.incoming().flatten() {
        let drive = drive.clone();
        std::thread::spawn(move || {
            let _ = drive::connection(stream, &|request, stream| match request.target.starts_with("/2/") || request.target.starts_with("/oauth2/") {
                true => hand_on(there, request, stream),
                false => drive::answer(&drive, request, stream),
            });
        });
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().expect("usage: mock_clouds <folder> [port]"));
    let port = args.next().unwrap_or_else(|| "8787".into());
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).expect("port is busy");
    let (dropbox, drive) = (dropbox::Shared::default(), drive::Shared::default());
    let (lifetime, pace, cut) = drive::wanted();
    {
        let (mut dropbox, mut drive) = (dropbox.lock(), drive.lock());
        dropbox.lifetime = lifetime.unwrap_or(dropbox.lifetime);
        drive.lifetime = lifetime.unwrap_or(drive.lifetime);
        (dropbox.pace, dropbox.cut) = (pace, cut);
        (drive.pace, drive.cut) = (pace, cut);
    }
    println!("Mock Dropbox and Google Drive: {} on http://127.0.0.1:{port}", root.display());
    serve(root, listener, dropbox, drive);
}
