//! Writes the fixed test books to a folder, to load them into an emulator.
//!
//! `cargo run -p orbit-core --example fixtures -- <folder>`
use orbit_core::books::golden;
use std::{fs, path::PathBuf};

fn main() {
    let folder = PathBuf::from(std::env::args().nth(1).expect("output folder"));
    fs::create_dir_all(&folder).expect("folder can be created");
    for (name, bytes) in [
        ("golden.epub", golden::epub()),
        ("golden.fb2", golden::fb2()),
        ("golden.txt", golden::txt()),
    ] {
        fs::write(folder.join(name), bytes).expect("file can be written");
        println!("{}", folder.join(name).display());
    }
}
