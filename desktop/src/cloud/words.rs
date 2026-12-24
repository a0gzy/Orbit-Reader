//! What the core and Dropbox say when something does not work, as one sentence for a person: what is wrong, and whether he has to do
//! something about it.
use crate::ui::{fill, t};
use gpui::SharedString;
use orbit_core::{
    dropbox::{BROKEN_OFF, BUSY, CHANGED, LATE, NO_FOLDER, NO_KEY, OFFLINE, OTHER_FILE, RIVAL, SIGNED_OUT, VANISHED},
    shelf::NO_FILE,
};

/// The sentence, and whether Dropbox wants a new sign-in.
pub fn sentence(lines: &[String]) -> (SharedString, bool) {
    let says = |parts: &[&str]| lines.iter().any(|line| parts.iter().any(|part| line.contains(part)));
    if says(&[SIGNED_OUT]) {
        return (t("cloud.trouble.refused"), true);
    }
    // Its name stands at the end: whoever has mistyped it sees that at once.
    if let Some(folder) = lines.iter().find_map(|line| line.split_once(NO_FOLDER)) {
        return (fill("cloud.trouble.folder", &[("folder", folder.1.trim())]), false);
    }
    let known = match () {
        _ if says(&[OFFLINE, LATE, BROKEN_OFF]) => "cloud.trouble.network",
        _ if says(&["insufficient_space"]) => "cloud.trouble.full",
        _ if says(&["missing_scope", "no_permission", "HTTP 403"]) => "cloud.trouble.rights",
        _ if says(&[BUSY, "HTTP 5", "HTTP 429", "too_many_"]) => "cloud.trouble.later",
        _ if says(&[RIVAL]) => "cloud.trouble.again",
        _ if says(&[NO_KEY]) => "cloud.trouble.key",
        _ => return (fill("cloud.trouble.other", &[("error", lines.first().map_or("", String::as_str))]), false),
    };
    (t(known), false)
}

/// The same about one book that did not come or go.
pub fn about_book(error: &str) -> (SharedString, bool) {
    let known = match () {
        _ if error.contains(CHANGED) => "cloud.trouble.changed",
        _ if error.contains(VANISHED) => "cloud.trouble.gone",
        _ if error.contains(OTHER_FILE) => "cloud.trouble.name",
        _ if error.contains(NO_FILE) => "cloud.trouble.missing",
        // A round is tried again by itself, a book is not.
        _ if [OFFLINE, LATE, BROKEN_OFF].iter().any(|part| error.contains(part)) => "cloud.trouble.book",
        _ => return sentence(&[error.to_owned()]),
    };
    (t(known), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trouble_is_a_sentence_and_only_one_kind_needs_a_new_sign_in() {
        let of = |lines: &[&str]| sentence(&lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>());
        assert_eq!(of(&[&format!("x: {OFFLINE}")]), (t("cloud.trouble.network"), false));
        assert_eq!(of(&["a", SIGNED_OUT]), (t("cloud.trouble.refused"), true));
        assert_eq!(of(&["Dropbox HTTP 503 · internal_error/"]), (t("cloud.trouble.later"), false));
        assert_eq!(of(&["Dropbox HTTP 409 · path/insufficient_space/"]), (t("cloud.trouble.full"), false));
        // What nobody has thought of is said as it is.
        assert!(of(&["strange"]).0.contains("strange") && about_book("strange").0.contains("strange"));
        assert_eq!(about_book(OFFLINE), (t("cloud.trouble.book"), false));
        assert_ne!(t("cloud.trouble.network"), "cloud.trouble.network");
        let folder = of(&[&format!("{NO_FOLDER} /Apps/Bokks")]);
        assert!(folder.0.contains("/Apps/Bokks") && !folder.1, "{folder:?}");
    }
}
