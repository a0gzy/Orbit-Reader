//! What the core says when something does not work, as a sentence for a person. The core gives a code with its values and knows no language;
//! its sentences stand in `text/ru/core.json` at the top of the repository, one for each code. For some of them this program has a better one,
//! because it knows what comes next here, and Windows has words of its own for trouble with a disk.
use crate::cloud::{
    Kind,
    names::{cloud_of, holes_of},
};
use crate::ui::text::of_core;
use crate::ui::{fill, t};
use gpui::SharedString;
use orbit_core::trouble::{Code, Trouble};

/// The sentence of this program, where it has a better one. Dropbox shows a code and has a folder, Google neither.
fn own(code: Code, cloud: Option<Kind>) -> Option<&'static str> {
    let drive = cloud == Some(Kind::Drive);
    Some(match code {
        Code::CodeRefused if drive => "cloud.trouble.page",
        Code::NoRight if drive => "cloud.trouble.rights.drive",
        Code::NoKey | Code::NoFolder if drive => return None,
        Code::SignedOut => "cloud.trouble.refused",
        Code::CodeRefused => "cloud.trouble.code",
        Code::NoKey => "cloud.trouble.key",
        Code::NoFolder => "cloud.trouble.folder",
        Code::Offline | Code::Late | Code::BrokenOff => "cloud.trouble.network",
        Code::Busy => "cloud.trouble.later",
        Code::Rival => "cloud.trouble.again",
        Code::Full => "cloud.trouble.full",
        Code::NoRight => "cloud.trouble.rights",
        Code::Changed => "cloud.trouble.changed",
        Code::Vanished => "cloud.trouble.gone",
        Code::OtherFile => "cloud.trouble.name",
        _ => return None,
    })
}

pub fn has_own(trouble: &Trouble) -> bool {
    own(trouble.code, cloud_of(trouble)).is_some()
}

/// The sentence for a person.
pub fn told(trouble: &Trouble) -> SharedString {
    let sentence = alone(trouble);
    match by_windows(trouble) {
        Some(why) => format!("{}: {}.", sentence.trim_end_matches('.'), inside(why)).into(),
        None => sentence,
    }
}

/// The same without what Windows says.
pub fn alone(trouble: &Trouble) -> SharedString {
    // What nobody has thought of is said as it is.
    if trouble.code == Code::Inner && !trouble.detail.is_empty() {
        return trouble.detail.clone().into();
    }
    let cloud = cloud_of(trouble);
    let names = cloud.map(holes_of);
    // The values go first: in some sentences `{name}` is a file.
    let mut values: Vec<(&str, &str)> = trouble.with.iter().map(|(name, value)| (*name, value.as_str())).collect();
    values.extend(names.iter().flatten().map(|(hole, name)| (*hole, name.as_ref())));
    match own(trouble.code, cloud) {
        Some(key) => fill(key, &values),
        None => of_core(trouble.code.key(), &values),
    }
}

/// The same as the end of a sentence that says what did not work: only why, and what Windows says about it where it was Windows.
pub fn reason(trouble: &Trouble) -> String {
    let why = match by_windows(trouble) {
        Some(why) => return inside(why),
        None if trouble.code == Code::Inner => t("model.trouble.broken"),
        None => alone(trouble),
    };
    inside(why.trim_end_matches('.'))
}

/// What Windows says about its disk. For everything else the detail is English and for the log.
fn by_windows(trouble: &Trouble) -> Option<&str> {
    use Code::*;
    let disk = [Save, SaveBook, SaveLibrary, Library, PlacesHeld, Folder, FileHeld, DeleteBook, DeleteFile, OldHeld].contains(&trouble.code);
    Some(of_windows(&trouble.detail)).filter(|why| disk && !why.is_empty())
}

/// An error of Windows without its number and its full stop.
pub fn of_windows(error: &str) -> &str {
    error.split(" (os error").next().unwrap_or(error).trim().trim_end_matches('.')
}

/// Inside of a sentence the first letter is small.
fn inside(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_lowercase().chain(letters).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trouble_is_a_whole_sentence() {
        for (code, cloud) in Code::ALL.iter().flat_map(|code| Kind::ALL.map(|cloud| (code, cloud))) {
            let trouble = cloud.trouble(*code).with("status", 503).with("folder", "/Apps/Bokks");
            let trouble = trouble.with("title", "Sea").with("percent", "34.5");
            let trouble = if matches!(code, Code::OtherFile | Code::BadName) { trouble.with("name", "a.epub") } else { trouble };
            for said in [told(&trouble), reason(&trouble).into()] {
                assert!(!said.contains(['{', '}']) && !said.contains(code.key()) && said.chars().count() > 10, "{code:?}: {said}");
                // A sentence about Google does not speak of Dropbox. Only Moon+ Reader has its files there and nowhere else.
                let other = cloud == Kind::Drive && said.contains("Dropbox") && !code.key().starts_with("moon.");
                assert!(!other, "{code:?}: {said}");
            }
        }
        // The file, and not the cloud.
        let name = |code: Code| told(&Trouble::new(code).with("cloud", "dropbox").with("name", "a.epub"));
        assert!(name(Code::BadName).contains("a.epub") && !name(Code::BadName).contains("Dropbox"));
        assert!(told(&Trouble::new(Code::Strange).with("cloud", "dropbox")).contains("Dropbox"));
    }

    #[test]
    fn windows_says_what_is_wrong_with_a_disk_and_a_parser_is_for_the_log() {
        let full = Trouble::new(Code::SaveBook).because("There is not enough space on the disk. (os error 112)");
        let alone = alone(&full);
        assert_eq!(told(&full), format!("{}: there is not enough space on the disk.", alone.trim_end_matches('.')));
        assert_eq!(reason(&full), "there is not enough space on the disk");
        let damaged = Trouble::new(Code::PlacesDamaged).because("expected value at line 1 column 1");
        assert!(!told(&damaged).contains("column") && !reason(&damaged).contains("column") && !reason(&damaged).ends_with('.'));
        // Nobody has thought of this one.
        assert_eq!(told(&"strange".into()), "strange");
    }
}
