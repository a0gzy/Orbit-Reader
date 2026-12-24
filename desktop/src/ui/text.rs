//! Words of the interface. `text/*.json` is the only place for them; the keys of a file start with its name, so every screen
//! has a file of its own: `t("library.search")` stands in `text/library.json`.
use gpui::SharedString;
use std::{collections::HashMap, sync::LazyLock};

include!(concat!(env!("OUT_DIR"), "/carried.rs"));

/// The font files that the program carries: name of the file without its ending, bytes.
pub(super) fn carried_fonts() -> &'static [(&'static str, &'static [u8])] {
    FONTS
}

static STRINGS: LazyLock<HashMap<String, SharedString>> = LazyLock::new(|| {
    let read = |(file, json): &(&str, &str)| -> HashMap<String, SharedString> {
        serde_json::from_str(json).unwrap_or_else(|error| panic!("text/{file}.json: {error}"))
    };
    WORDS.iter().flat_map(read).collect()
});

/// The words for a key; the key itself when there are none, so a gap is seen on the screen.
pub fn t(key: &str) -> SharedString {
    STRINGS.get(key).cloned().unwrap_or_else(|| key.to_owned().into())
}

fn holes(text: &str, holes: &[(&str, &str)]) -> SharedString {
    let mut text = text.to_owned();
    for (name, value) in holes {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text.into()
}

/// `t` with the holes `{name}` filled in.
pub fn fill(key: &str, values: &[(&str, &str)]) -> SharedString {
    holes(&t(key), values)
}

/// The number with its word in the right form: "1 day|2 days|5 days" in Russian. The three forms stand in one string,
/// divided by `|`, each with the hole `{n}`; further holes are filled by `values`.
pub fn plural_with(key: &str, n: u64, values: &[(&str, &str)]) -> SharedString {
    let form = match (n % 10, n % 100) {
        (1, h) if h != 11 => 0,
        (2..=4, h) if !(12..=14).contains(&h) => 1,
        _ => 2,
    };
    let text = t(key);
    let number = super::numbers::grouped(n);
    let mut all = vec![("n", number.as_ref())];
    all.extend_from_slice(values);
    holes(text.split('|').nth(form).unwrap_or(&text), &all)
}

pub fn plural(key: &str, n: u64) -> SharedString {
    plural_with(key, n, &[])
}

/// First letter in upper case.
pub fn sentence(text: &str) -> SharedString {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect()).into()
}

/// Word number `index` of a string that is a list.
pub fn pick(key: &str, index: usize) -> SharedString {
    t(key).split(' ').nth(index).unwrap_or_default().to_owned().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    /// All sources of the program in one string.
    fn sources(folder: &Path) -> String {
        let read = |path: &Path| if path.is_dir() { sources(path) } else { fs::read_to_string(path).unwrap() };
        fs::read_dir(folder).unwrap().map(|entry| read(&entry.unwrap().path())).collect()
    }

    /// Words that nobody shows any more go out of the files, and no key is written wrong.
    #[test]
    fn the_program_uses_every_key_and_no_other() {
        let code = sources(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")));
        let unused: Vec<&String> = STRINGS.keys().filter(|key| !code.contains(&format!("\"{key}\""))).collect();
        assert!(unused.is_empty(), "nobody shows {unused:?}");
        for call in ["t", "fill", "plural", "plural_with", "pick"] {
            for (at, start) in code.match_indices(&format!("{call}(\"")) {
                let key = code[at + start.len()..].split('"').next().unwrap_or_default();
                let another = code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
                let ours = WORDS.iter().any(|(file, _)| key.strip_prefix(file).is_some_and(|rest| rest.starts_with('.')));
                assert!(another || !ours || STRINGS.contains_key(key), "no words for {key}");
            }
        }
    }

    #[test]
    fn keys_start_with_the_name_of_their_file() {
        for (file, json) in WORDS {
            let words: HashMap<String, String> = serde_json::from_str(json).unwrap();
            for (key, text) in words {
                assert!(key.starts_with(&format!("{file}.")), "{file}.json: {key}");
                assert!(!text.is_empty() && matches!(text.split('|').count(), 1 | 3) || text.contains(' '), "{file}.json: {key}");
            }
        }
    }

    #[test]
    fn a_missing_key_is_seen() {
        assert_eq!(t("no.such.key"), "no.such.key");
        assert_eq!(fill("no.such.key", &[("n", "1")]), "no.such.key");
        assert_eq!(pick("no such key", 1), "such");
        assert_eq!(sentence("abc"), "Abc");
    }
}
