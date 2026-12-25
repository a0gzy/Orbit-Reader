//! Words of the interface, in the language that is chosen. `text/<language>/*.json` beside the three programs is the only place for them; the
//! keys of a file start with its name: `t("library.search")` stands in `text/ru/library.json`. A sentence that a language does not have yet
//! comes from the English table, then from the Russian one, which is always whole.
//!
//! In the files "~" is a space at which no line ends, and "|" stands between the forms of a word that is counted. Lists are arrays.
//! `core.json` has the sentences for the troubles of the core under the names of their codes, see `of_core`. `text/books.json` holds what does not
//! follow the language: words by which books are recognised, letters of keys. `text/check.js` compares the languages with each other.
use gpui::SharedString;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicU8, Ordering},
    },
};

include!(concat!(env!("OUT_DIR"), "/carried.rs"));

/// The font files that the program carries: name of the file without its ending, bytes.
pub(super) fn carried_fonts() -> &'static [(&'static str, &'static [u8])] {
    FONTS
}

/// A language in which the program can speak. Portuguese is that of Brazil, Chinese has the simplified letters.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Ru,
    En,
    De,
    Es,
    Fr,
    Pt,
    Zh,
}

/// Those that can be tried with `--language`, but are not offered to anybody before their pictures are right.
const NOT_YET: [Language; 1] = [Language::Zh];

impl Language {
    /// In the order in which they are offered, that of `books.languages`.
    pub const ALL: [Self; 7] = [Self::Ru, Self::En, Self::De, Self::Es, Self::Fr, Self::Pt, Self::Zh];

    /// The name of its folder.
    pub fn code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
            Self::De => "de",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::Pt => "pt",
            Self::Zh => "zh",
        }
    }

    pub fn by_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.code() == code)
    }

    /// As it calls itself, the same in every language.
    pub fn name(self) -> SharedString {
        list("books.languages").get(self as usize).cloned().unwrap_or_default()
    }

    /// It has words of its own.
    pub fn is_there(self) -> bool {
        WORDS.iter().any(|(language, ..)| *language == self.code())
    }

    /// The same, and it may be shown to everybody.
    pub fn is_offered(self) -> bool {
        !NOT_YET.contains(&self) && self.is_there()
    }

    /// The language that Windows calls by this name, "pt-PT" or "zh-Hans-CN". Whoever reads the traditional letters is not served with the
    /// simplified ones.
    fn of_windows(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        let mut parts = name.split(['-', '_']);
        let language = Self::by_code(parts.next()?)?;
        let traditional = parts.any(|part| ["hant", "tw", "hk", "mo"].contains(&part));
        (language != Self::Zh || !traditional).then_some(language)
    }

    /// The first of the languages of Windows that is there, otherwise English.
    pub fn of_system(names: &[String], is_there: impl Fn(Self) -> bool) -> Self {
        names.iter().filter_map(|name| Self::of_windows(name)).find(|language| is_there(*language)).unwrap_or(Self::En)
    }
}

/// The language now, as its place in `Language::ALL`. Words are asked for on every thread.
static NOW: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    /// Tests run beside each other in one process: none of them changes the language of the others.
    static HERE: std::cell::Cell<Option<Language>> = const { std::cell::Cell::new(None) };
}

pub fn language() -> Language {
    #[cfg(test)]
    if let Some(language) = HERE.get() {
        return language;
    }
    Language::ALL.get(usize::from(NOW.load(Ordering::Relaxed))).copied().unwrap_or(Language::Ru)
}

/// From now on every word is said in this language. Whoever has kept one asks for it anew: `Orbit::speak`.
pub fn set_language(language: Language) {
    NOW.store(language as u8, Ordering::Relaxed);
}

/// What a test does in another language than the others.
#[cfg(test)]
pub fn within<T>(language: Language, act: impl FnOnce() -> T) -> T {
    let before = HERE.replace(Some(language));
    let done = act();
    HERE.set(before);
    done
}

/// What stands behind a key.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
enum Entry {
    One(String),
    List(Vec<String>),
    /// Several words for each of some things.
    Lists(Vec<Vec<String>>),
}

/// The same with the spaces that it shall have on the screen.
enum Words {
    One(SharedString),
    List(Vec<SharedString>),
    Lists(Vec<Vec<SharedString>>),
}

impl From<Entry> for Words {
    fn from(entry: Entry) -> Self {
        let dressed = |text: String| SharedString::from(text.replace('~', "\u{a0}"));
        let all = |words: Vec<String>| words.into_iter().map(dressed).collect();
        match entry {
            Entry::One(text) => Self::One(dressed(text)),
            Entry::List(words) => Self::List(all(words)),
            Entry::Lists(lists) => Self::Lists(lists.into_iter().map(all).collect()),
        }
    }
}

type Table = HashMap<String, Words>;

/// The tables of a language, all files in one.
fn table(language: &str) -> Table {
    let read = |(_, file, json): &(&str, &str, &str)| -> HashMap<String, Entry> {
        serde_json::from_str(json).unwrap_or_else(|error| panic!("text/{language}/{file}.json: {error}"))
    };
    let own = WORDS.iter().filter(|(of, ..)| *of == language);
    own.flat_map(|one| read(one).into_iter().map(|(key, entry)| (named(one.1, key), entry.into()))).collect()
}

/// The codes of the core have names like those of other files, "cloud.busy": in one table with them they stand behind the name of theirs.
fn named(file: &str, key: String) -> String {
    if file == CORE { format!("{CORE}.{key}") } else { key }
}

const CORE: &str = "core";

/// Each is read when the first word of it is asked for.
static TABLES: [LazyLock<Table>; 7] = [
    LazyLock::new(|| table("ru")),
    LazyLock::new(|| table("en")),
    LazyLock::new(|| table("de")),
    LazyLock::new(|| table("es")),
    LazyLock::new(|| table("fr")),
    LazyLock::new(|| table("pt")),
    LazyLock::new(|| table("zh")),
];
/// What is the same in all of them.
static BOOKS: LazyLock<Table> = LazyLock::new(|| {
    let all: HashMap<String, Entry> = serde_json::from_str(BOOK_WORDS).unwrap_or_else(|error| panic!("text/books.json: {error}"));
    all.into_iter().map(|(key, entry)| (key, entry.into())).collect()
});

fn find(language: Language, key: &str) -> Option<&'static Words> {
    [language, Language::En, Language::Ru].into_iter().find_map(|language| LazyLock::force(&TABLES[language as usize]).get(key))
}

/// The words for a key in a language; the key itself when there are none, so a gap is seen on the screen.
pub fn t_in(language: Language, key: &str) -> SharedString {
    match find(language, key) {
        Some(Words::One(text)) => text.clone(),
        _ => key.to_owned().into(),
    }
}

/// The words for a key.
pub fn t(key: &str) -> SharedString {
    t_in(language(), key)
}

/// The sentence for a code of the core, `Code::key`, with its values.
#[allow(dead_code)]
pub fn of_core(code: &str, values: &[(&str, &str)]) -> SharedString {
    fill(&format!("{CORE}.{code}"), values)
}

/// A list of `text/books.json`.
pub fn list(key: &str) -> &'static [SharedString] {
    if let Some(Words::List(words)) = BOOKS.get(key) { words } else { &[] }
}

/// One with several words for each thing.
pub fn lists(key: &str) -> &'static [Vec<SharedString>] {
    if let Some(Words::Lists(lists)) = BOOKS.get(key) { lists } else { &[] }
}

/// A text of `text/books.json`.
pub fn plain(key: &str) -> &'static str {
    if let Some(Words::One(text)) = BOOKS.get(key) { text } else { "" }
}

fn holes(text: &str, holes: &[(&str, &str)]) -> SharedString {
    let mut out = String::with_capacity(text.len() + 24);
    let mut rest = text;
    // One after the other: what is put in may have brackets of its own.
    while let Some((before, name)) = rest.split_once('{') {
        out += before;
        let filled = name.split_once('}').and_then(|(name, after)| Some((holes.iter().find(|hole| hole.0 == name)?.1, after)));
        rest = match filled {
            Some((value, after)) => {
                out += value;
                after
            }
            None => {
                out.push('{');
                name
            }
        };
    }
    out += rest;
    out.into()
}

/// `t` with the holes `{name}` filled in.
pub fn fill(key: &str, values: &[(&str, &str)]) -> SharedString {
    holes(&t(key), values)
}

/// Two things after each other, as this language divides them: "a, b".
pub fn listed(first: &str, second: &str) -> SharedString {
    fill("ui.list", &[("a", first), ("b", second)])
}

/// Which of the forms of a word belongs to a number. A sentence from another table brings its own number of forms, so the rule goes by the
/// text too: an English one in a Chinese window has two.
fn form(language: Language, n: u64, forms: usize) -> usize {
    match (language, forms) {
        (_, 0 | 1) => 0,
        (_, 3..) => match (n % 10, n % 100) {
            (1, h) if h != 11 => 0,
            (2..=4, h) if !(12..=14).contains(&h) => 1,
            _ => 2,
        },
        (Language::Fr | Language::Pt, _) => usize::from(n > 1),
        _ => usize::from(n != 1),
    }
}

/// The text of a key in the form that belongs to a number, its holes still open.
fn formed(key: &str, n: u64) -> SharedString {
    let text = t(key);
    let forms = text.split('|').count();
    if forms == 1 {
        return text;
    }
    text.split('|').nth(form(language(), n, forms)).unwrap_or(&text).to_owned().into()
}

/// The number with its word in the right form: "{n} day|{n} days". Every form stands with all its holes; those besides `{n}` are filled by
/// `values`.
pub fn plural_with(key: &str, n: u64, values: &[(&str, &str)]) -> SharedString {
    let number = super::numbers::grouped(n);
    let mut all = vec![("n", number.as_ref())];
    all.extend_from_slice(values);
    holes(&formed(key, n), &all)
}

pub fn plural(key: &str, n: u64) -> SharedString {
    plural_with(key, n, &[])
}

/// The same in its parts, for a number that is drawn larger than its words: what stands before it, the number, what stands behind it.
/// "250 words a minute" has nothing before it, in Chinese there is something on both sides.
pub fn counted(key: &str, n: u64) -> [SharedString; 3] {
    let text = formed(key, n);
    let (before, after) = text.split_once("{n}").unwrap_or(("", &text));
    [before.trim().to_owned().into(), super::numbers::grouped(n), after.trim().to_owned().into()]
}

/// First letter in upper case, for words that begin a line of their own.
pub fn sentence(text: &str) -> SharedString {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect()).into()
}

/// Word number `index` of a list.
pub fn pick(key: &str, index: usize) -> SharedString {
    match find(language(), key) {
        Some(Words::List(words)) => words.get(index).cloned().unwrap_or_default(),
        _ => key.to_owned().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs, path::Path};

    /// All sources of the program in one string.
    fn sources(folder: &Path) -> String {
        let read = |path: &Path| if path.is_dir() { sources(path) } else { fs::read_to_string(path).unwrap() };
        fs::read_dir(folder).unwrap().map(|entry| read(&entry.unwrap().path())).collect()
    }

    /// All that stands in the files of a language, but for the sentences of the core: those have a test there.
    fn entries(language: Language) -> impl Iterator<Item = (&'static str, String, Entry)> {
        let own = WORDS.iter().filter(move |(of, file, _)| *of == language.code() && *file != CORE);
        own.flat_map(|(_, file, json)| {
            let words: HashMap<String, Entry> = serde_json::from_str(json).unwrap();
            words.into_iter().map(|(key, entry)| (*file, key, entry))
        })
    }

    /// Words that nobody shows any more go out of the files, and no key is written wrong. Some of them only the program for Android shows.
    #[test]
    fn the_program_uses_every_key_and_no_other() {
        let code = sources(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")));
        let android = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../android/app/src/main/java"));
        let elsewhere = if android.is_dir() { sources(android) } else { String::new() };
        let known: BTreeSet<String> = entries(Language::Ru).map(|(_, key, _)| key).chain(BOOKS.keys().cloned()).collect();
        let files: BTreeSet<&str> = WORDS.iter().map(|(_, file, _)| *file).chain(["books"]).collect();
        let mut asked = BTreeSet::new();
        for call in ["t", "fill", "plural", "plural_with", "counted", "pick", "list", "lists", "plain"] {
            for (at, start) in code.match_indices(&format!("{call}(\"")) {
                let key = code[at + start.len()..].split('"').next().unwrap_or_default();
                let another = code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
                let ours = files.iter().any(|file| key.strip_prefix(file).is_some_and(|rest| rest.starts_with('.')));
                assert!(another || !ours || known.contains(key), "no words for {key}");
                asked.insert(key);
            }
        }
        let shown = |key: &str| [&code, &elsewhere].iter().any(|code| code.contains(&format!("\"{key}\"")));
        let unused: Vec<&String> = known.iter().filter(|key| !asked.contains(key.as_str()) && !shown(key)).collect();
        assert!(unused.is_empty(), "nobody shows {unused:?}");
    }

    #[test]
    fn keys_start_with_the_name_of_their_file() {
        for language in Language::ALL {
            for (file, key, _) in entries(language) {
                assert!(key.starts_with(&format!("{file}.")), "text/{}/{file}.json: {key}", language.code());
            }
        }
        assert!(BOOKS.keys().all(|key| key.starts_with("books.")));
    }

    /// As many forms as the language has, as many words in a list as the Russian one, and the same holes.
    #[test]
    fn every_language_says_the_same() {
        let names = |text: &str| -> BTreeSet<String> {
            text.split('{').skip(1).filter_map(|rest| rest.split_once('}')).map(|(name, _)| name.to_owned()).collect()
        };
        let russian: HashMap<String, Entry> = entries(Language::Ru).map(|(_, key, entry)| (key, entry)).collect();
        for language in Language::ALL {
            let forms = match language {
                Language::Ru => 3,
                Language::Zh => 1,
                _ => 2,
            };
            for (_, key, own) in entries(language) {
                let place = format!("{} {key}", language.code());
                match (&own, russian.get(&key).unwrap_or_else(|| panic!("{place}: Russian does not have it"))) {
                    (Entry::List(own), Entry::List(source)) => assert_eq!(own.len(), source.len(), "{place}"),
                    (Entry::One(own), Entry::One(source)) => {
                        let (count, plural) = (own.split('|').count(), source.contains('|'));
                        // A sentence that goes without its number needs no forms.
                        let bare = !names(own).contains("n");
                        assert!(count == if plural { forms } else { 1 } || plural && bare && count == 1, "{place}: {count} forms");
                        assert!(own.split('|').all(|form| names(form).is_subset(&names(source))), "{place}: other holes");
                    }
                    _ => panic!("{place}: a list in one of them"),
                }
            }
        }
    }

    /// "cloud.busy" is a word of the interface, and also the name of a trouble.
    #[test]
    fn the_codes_of_the_core_do_not_mix_with_the_keys() {
        assert_eq!((named("core", "cloud.busy".into()), named("cloud", "cloud.busy".into())), ("core.cloud.busy".into(), "cloud.busy".into()));
        assert_eq!(of_core("no.such.code", &[]), "core.no.such.code");
    }

    #[test]
    fn a_missing_key_is_seen() {
        assert_eq!(t("no.such.key"), "no.such.key");
        assert_eq!(fill("no.such.key", &[("n", "1")]), "no.such.key");
        assert_eq!((pick("no.such.key", 1).as_ref(), list("no.such.key").len()), ("no.such.key", 0));
        assert_eq!(sentence("abc"), "Abc");
    }

    #[test]
    fn a_missing_sentence_is_said_in_english_and_then_in_russian() {
        // English has the names of the screens, and not yet everything.
        assert_ne!(t_in(Language::En, "ui.nav.library"), t_in(Language::Ru, "ui.nav.library"));
        for (_, key, _) in entries(Language::Ru).filter(|(_, _, entry)| matches!(entry, Entry::One(_))) {
            let own = |language: Language| matches!(TABLES[language as usize].get(&key), Some(Words::One(_)));
            for language in Language::ALL.into_iter().filter(|language| !own(*language)) {
                let from = if own(Language::En) { Language::En } else { Language::Ru };
                assert_eq!(t_in(language, &key), t_in(from, &key), "{key}");
            }
        }
    }

    #[test]
    fn every_language_counts_in_its_own_way() {
        use Language::*;
        let of = |language, forms, numbers: &[u64]| numbers.iter().map(|&n| form(language, n, forms)).collect::<Vec<_>>();
        assert_eq!(of(Ru, 3, &[1, 2, 5, 11, 12, 21, 104, 111]), [0, 1, 2, 2, 2, 0, 1, 2]);
        for language in [En, De, Es] {
            assert_eq!(of(language, 2, &[0, 1, 2, 21]), [1, 0, 1, 1]);
        }
        for language in [Fr, Pt] {
            assert_eq!(of(language, 2, &[0, 1, 2, 21]), [0, 0, 1, 1]);
        }
        assert_eq!(of(Zh, 1, &[0, 1, 2]), [0, 0, 0]);
        // A borrowed sentence brings its own forms.
        assert_eq!((of(Zh, 2, &[1, 2]), of(De, 3, &[1, 2, 5])), (vec![0, 1], vec![0, 1, 2]));
    }

    #[test]
    fn holes_are_filled_once() {
        assert_eq!(holes("{a}, {b} {c}", &[("a", "{b}"), ("b", "x")]), "{b}, x {c}");
        assert_eq!(holes("{ {a", &[("a", "x")]), "{ {a");
    }

    #[test]
    fn a_counted_thing_has_its_number_apart() {
        assert_eq!(counted("ui.days", 5)[1], "5");
        assert!(counted("ui.speed", 250)[0].is_empty() && !counted("ui.speed", 250)[2].is_empty());
        assert_eq!(counted("stats.of.month", 5), ["".into(), "5".into(), t("stats.of.month")]);
    }

    #[test]
    fn windows_names_its_languages_in_many_ways() {
        let of = |names: &[&str]| Language::of_system(&names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>(), |_| true);
        assert_eq!((of(&["ru-RU"]), of(&["pt-PT", "en-US"]), of(&["de-AT"])), (Language::Ru, Language::Pt, Language::De));
        assert_eq!((of(&["zh-Hans-CN"]), of(&["zh-SG"]), of(&["zh-CN"])), (Language::Zh, Language::Zh, Language::Zh));
        // The traditional letters are another matter, and so is every language that is not there.
        assert_eq!((of(&["zh-TW"]), of(&["zh-Hant-HK", "fr-FR"]), of(&["uk-UA"]), of(&[])), (Language::En, Language::Fr, Language::En, Language::En));
        // One without words yet is passed over.
        let names = ["zh-CN".to_owned(), "es-MX".to_owned()];
        assert_eq!(Language::of_system(&names, |language| language != Language::Zh), Language::Es);
        assert!(Language::ALL.iter().all(|language| Language::by_code(language.code()) == Some(*language) && !language.name().is_empty()));
        assert_eq!((list("books.languages").len(), Language::Zh.is_offered()), (Language::ALL.len(), false));
    }

    #[test]
    fn a_test_speaks_another_language_alone() {
        assert_eq!(within(Language::En, || (language(), t("ui.nav.library"))), (Language::En, t_in(Language::En, "ui.nav.library")));
        assert_eq!(language(), Language::Ru);
    }
}
