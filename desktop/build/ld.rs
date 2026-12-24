//! Stands between gcc and the fast linker of the Rust toolchain. gcc writes its long command line into a file and marks
//! spaces with backslashes, as GNU does; the linker reads such files as Windows does and takes "Moon\ Reader" for two
//! names. This reads the one and writes the other. Compiled by `main.rs`, which also tells where the linker is.
use std::{
    env, fs,
    process::{Command, exit},
};

/// Arguments of a response file of GNU: divided by white space, a backslash before a sign that is meant as it is.
fn split(text: &str) -> Vec<String> {
    let (mut all, mut one, mut quote) = (Vec::new(), None::<String>, None);
    let mut signs = text.chars();
    while let Some(c) = signs.next() {
        match (c, quote) {
            ('\\', _) => one.get_or_insert_default().extend(signs.next()),
            (c, Some(q)) if c == q => quote = None,
            ('"' | '\'', None) => {
                quote = Some(c);
                one.get_or_insert_default();
            }
            (c, None) if c.is_whitespace() => all.extend(one.take()),
            _ => one.get_or_insert_default().push(c),
        }
    }
    all.extend(one);
    all
}

fn gather(args: impl Iterator<Item = String>, all: &mut Vec<String>) {
    for arg in args {
        match arg.strip_prefix('@').and_then(|file| fs::read_to_string(file).ok()) {
            Some(text) => gather(split(&text).into_iter(), all),
            None => all.push(arg),
        }
    }
}

fn main() {
    let mut args = Vec::new();
    gather(env::args().skip(1), &mut args);
    let file = env::temp_dir().join(format!("orbit-ld-{}.txt", std::process::id()));
    // Slashes, so that no backslash can come before a quotation mark.
    let lines: Vec<String> = args.iter().map(|arg| format!("\"{}\"", arg.replace('\\', "/").replace('"', "\\\""))).collect();
    fs::write(&file, lines.join("\n")).expect("write the arguments");
    let status = Command::new(env!("ORBIT_LLD")).arg(format!("@{}", file.display())).status();
    let _ = fs::remove_file(&file);
    exit(status.ok().and_then(|status| status.code()).unwrap_or(1));
}
