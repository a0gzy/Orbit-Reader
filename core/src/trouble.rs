//! What went wrong, without a language: a code that the program can act on, the values that belong into its sentence, and some English for
//! the log. The words stand in `text/<language>/core.json`, one sentence for each `Code::key`; both apps take them from there.
//!
//! The holes of a sentence are its values, `{folder}`. One about a cloud also has the forms of its name, `{name}`, `{in}`, `{from}` and
//! `{to}`, which an app knows by the value `cloud`. The values go first: in `cloud.other_file` and `cloud.bad_name` `{name}` is the file.
use std::fmt;

macro_rules! codes {
    ($($(#[$about:meta])* $code:ident => $key:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Code {
            $($(#[$about])* $code,)*
        }

        impl Code {
            pub const ALL: &'static [Code] = &[$(Code::$code,)*];

            /// Its name in the files with the words.
            pub fn key(self) -> &'static str {
                match self {
                    $(Code::$code => $key,)*
                }
            }

            /// What was kept in a file under such a name.
            pub fn of(key: &str) -> Option<Code> {
                Self::ALL.iter().copied().find(|code| code.key() == key)
            }
        }
    };
}

codes! {
    // ---- A cloud. The value `cloud` names it: "dropbox" or "drive".
    /// No network, or nobody answers under that name.
    Offline => "cloud.offline",
    /// The answer did not come in time.
    Late => "cloud.late",
    /// A download or an upload ended in the middle.
    BrokenOff => "cloud.broken_off",
    /// Too much at once, or trouble on the other side; `status`.
    Busy => "cloud.busy",
    /// The sign-in is over: only a new one helps.
    SignedOut => "cloud.signed_out",
    /// The code of a sign-in was not taken; `status`.
    CodeRefused => "cloud.code_refused",
    /// The program was built without the name of the app, and nobody has given one.
    NoKey => "cloud.no_key",
    /// `folder`
    NoFolder => "cloud.no_folder",
    BadFolder => "cloud.bad_folder",
    /// The file is not there any more.
    Vanished => "cloud.gone",
    /// The file is another one than a moment ago.
    Changed => "cloud.changed",
    /// Another file lies there under this name; `name`.
    OtherFile => "cloud.other_file",
    /// Another device was faster, again and again.
    Rival => "cloud.rival",
    CloudTooLarge => "cloud.too_large",
    /// `name`
    BadName => "cloud.bad_name",
    /// An answer that nobody understands.
    Strange => "cloud.strange",
    /// Somebody has stopped it. Never shown.
    Stopped => "cloud.stopped",
    /// No room left there.
    Full => "cloud.full",
    /// The app may not do that there.
    NoRight => "cloud.no_right",
    /// Any other no; `status`.
    CloudRefused => "cloud.refused",

    // ---- The file with the places of all devices.
    ProgressUnknown => "progress.unknown",
    ProgressTooLarge => "progress.too_large",

    // ---- A book.
    Locked => "book.locked",
    NoText => "book.no_text",
    TooLarge => "book.too_large",
    TooMuch => "book.too_much",
    Unreadable => "book.unreadable",
    Encoding => "book.encoding",
    Unsupported => "book.unsupported",
    /// A ZIP file without a book in it, and one with several.
    NoneInside => "book.none_inside",
    Several => "book.several",
    NoName => "book.no_name",
    UnknownBook => "book.unknown",
    EditionConflict => "book.edition_conflict",
    NoChapter => "book.no_chapter",
    ChapterUnreadable => "book.chapter_unreadable",
    /// The original is not on this device.
    NoFile => "book.no_file",

    // ---- The disk. `detail` says what the system said.
    Save => "disk.save",
    SaveBook => "disk.save_book",
    SaveLibrary => "disk.save_library",
    Library => "disk.library",
    PlacesDamaged => "disk.places_damaged",
    PlacesHeld => "disk.places_held",
    Folder => "disk.folder",
    FileHeld => "disk.file",
    NoNameLeft => "disk.no_name_left",
    DeleteBook => "delete.book",
    DeleteFile => "delete.file",
    NotOurs => "delete.not_ours",
    ChangedSince => "delete.changed",

    // ---- The library of the old program for Windows.
    OldUnreadable => "old.unreadable",
    OldHeld => "old.held",
    OldAlready => "old.already",

    // ---- New versions.
    GithubOffline => "github.offline",
    GithubRefused => "github.refused",
    GithubStrange => "github.strange",

    // ---- Moon+ Reader: lines for the journal; `title` is the book.
    MoonSent => "moon.sent",
    /// `percent`
    MoonTaken => "moon.taken",
    MoonUnreadable => "moon.po_unreadable",
    MoonNoBook => "moon.no_book",
    MoonOtherFile => "moon.other_file",
    MoonOtherText => "moon.other_text",
    MoonBeginning => "moon.beginning",
    MoonNewer => "moon.newer",
    MoonNoSource => "moon.no_source",
    MoonSourceChanged => "moon.source_changed",
    MoonNoContents => "moon.no_contents",
    MoonSplit => "moon.split",
    MoonChapter => "moon.chapter",
    MoonNoFit => "moon.no_fit",

    /// Something of our own that nobody foresaw: only `detail` says what.
    Inner => "inner",
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub code: Code,
    /// What stands in the holes of its sentence.
    pub with: Vec<(&'static str, String)>,
    /// English, for the log: never a token, a code of a sign-in or the title of a book.
    pub detail: String,
}

impl Trouble {
    pub fn new(code: Code) -> Self {
        Self { code, with: Vec::new(), detail: String::new() }
    }

    pub fn with(mut self, name: &'static str, value: impl fmt::Display) -> Self {
        self.with.push((name, value.to_string()));
        self
    }

    pub fn because(mut self, detail: impl fmt::Display) -> Self {
        self.detail = detail.to_string();
        self
    }

    /// Whether it may be over by itself in a moment: no network, no answer, too much at once.
    pub fn is_passing(&self) -> bool {
        matches!(self.code, Code::Offline | Code::Late | Code::Busy | Code::BrokenOff)
    }
}

impl From<Code> for Trouble {
    fn from(code: Code) -> Self {
        Self::new(code)
    }
}

/// What the libraries say, and code that was not taken apart yet.
impl From<String> for Trouble {
    fn from(detail: String) -> Self {
        Self::new(Code::Inner).because(detail)
    }
}

impl From<&str> for Trouble {
    fn from(detail: &str) -> Self {
        detail.to_owned().into()
    }
}

/// A line of the journal of the exchange: what has happened, without a language. One about trouble has its code and its values, and the
/// trouble itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub code: Code,
    /// What stands in the holes of its sentence. With a `title` it is about the place of that book in Moon+ Reader, whatever the code is.
    pub with: Vec<(&'static str, String)>,
    pub about: Option<Trouble>,
}

impl Line {
    pub fn new(code: Code) -> Self {
        Self { code, with: Vec::new(), about: None }
    }

    pub fn with(mut self, name: &'static str, value: impl fmt::Display) -> Self {
        self.with.push((name, value.to_string()));
        self
    }
}

impl From<Trouble> for Line {
    fn from(trouble: Trouble) -> Self {
        Self { code: trouble.code, with: trouble.with.clone(), about: Some(trouble) }
    }
}

/// For the log: "cloud.busy (cloud dropbox, status 503): too many requests".
impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code.key())?;
        if !self.with.is_empty() {
            let with: Vec<String> = self.with.iter().map(|(name, value)| format!("{name} {value}")).collect();
            write!(f, " ({})", with.join(", "))?;
        }
        if !self.detail.is_empty() {
            write!(f, ": {}", self.detail)?;
        }
        Ok(())
    }
}

impl std::error::Error for Trouble {}

impl From<Trouble> for String {
    fn from(trouble: Trouble) -> Self {
        trouble.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_has_a_name_of_its_own() {
        let names: std::collections::BTreeSet<&str> = Code::ALL.iter().map(|code| code.key()).collect();
        assert_eq!(names.len(), Code::ALL.len());
        assert!(Code::ALL.iter().all(|code| Code::of(code.key()) == Some(*code)));
        let trouble = Trouble::new(Code::Busy).with("cloud", "dropbox").with("status", 503).because("too many requests");
        assert_eq!(trouble.to_string(), "cloud.busy (cloud dropbox, status 503): too many requests");
        assert!(trouble.is_passing() && !Trouble::from(Code::SignedOut).is_passing());
        let line = Line::from(trouble.clone());
        assert_eq!((line.code, &line.with, line.about.as_ref()), (Code::Busy, &trouble.with, Some(&trouble)));
        assert_eq!(Line::new(Code::MoonSent).with("title", "Sea").with, [("title", "Sea".to_owned())]);
    }

    /// What may stand in the holes of a sentence: the values of its code, and the forms of the name of a cloud.
    fn holes(code: Code) -> Vec<&'static str> {
        let own: &[&str] = match code {
            Code::NoFolder => &["folder"],
            Code::Busy | Code::CodeRefused | Code::CloudRefused | Code::GithubRefused => &["status"],
            Code::MoonTaken => &["title", "percent"],
            _ if code.key().starts_with("moon.") => &["title"],
            _ => &[],
        };
        let cloud: &[&str] = if code.key().starts_with("cloud.") { &["name", "in", "from", "to"] } else { &[] };
        [own, cloud].concat()
    }

    #[test]
    fn every_code_has_a_sentence_in_every_language_and_nothing_else_has() {
        let folders = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../text")).unwrap();
        let mut languages = Vec::new();
        for folder in folders.flatten().map(|folder| folder.path()) {
            let Ok(text) = std::fs::read_to_string(folder.join("core.json")) else { continue };
            let language = folder.file_name().unwrap().to_string_lossy().into_owned();
            let sentences: std::collections::BTreeMap<String, String> = serde_json::from_str(&text).unwrap();
            // A key that stands there twice hides the first of its sentences.
            assert_eq!(text.lines().filter(|line| line.trim_start().starts_with('"')).count(), sentences.len(), "{language}");
            let unknown: Vec<&String> = sentences.keys().filter(|key| Code::of(key).is_none()).collect();
            assert!(unknown.is_empty(), "{language}: no code is called {unknown:?}");
            for code in Code::ALL {
                let sentence = sentences.get(code.key()).map_or("", |sentence| sentence.trim());
                assert!(!sentence.is_empty(), "{language}: no sentence for {}", code.key());
                let known = holes(*code);
                let strange = |hole: &&str| !known.contains(&hole.split('}').next().unwrap_or_default());
                let strange: Vec<&str> = sentence.split('{').skip(1).filter(strange).collect();
                assert!(strange.is_empty(), "{language}: nothing fills {strange:?} in {}", code.key());
                // It holds for every cloud: only a hole names one.
                let names_one = ["Dropbox", "Google"].iter().any(|name| sentence.contains(name));
                assert!(!code.key().starts_with("cloud.") || !names_one, "{language}: {} names a cloud", code.key());
            }
            languages.push(language);
        }
        assert!(languages.iter().any(|language| language == "ru"), "{languages:?}");
    }
}
