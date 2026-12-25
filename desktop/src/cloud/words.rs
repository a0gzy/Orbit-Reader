//! Trouble with a cloud in a round, or with one book on its way, as one sentence for a person: what is wrong, and whether he has to do
//! something about it.
use super::names::{cloud_of, fill_of};
use crate::{
    told::{has_own, told},
    ui::{fill, t},
};
use gpui::SharedString;
use orbit_core::trouble::{Code, Trouble};

/// The sentence, and whether the cloud wants a new sign-in.
pub fn sentence(trouble: &Trouble) -> (SharedString, bool) {
    let said = match trouble.code {
        // The work broke, and nobody can say why.
        Code::Inner if trouble.detail.is_empty() => t("cloud.trouble.broken"),
        _ if has_own(trouble) => told(trouble),
        _ => fill("cloud.trouble.other", &[("error", &told(trouble))]),
    };
    (said, trouble.code == Code::SignedOut)
}

/// The same about one book that did not come or go.
pub fn about_book(trouble: &Trouble) -> (SharedString, bool) {
    match (trouble.code, cloud_of(trouble)) {
        (Code::NoFile, _) => (t("cloud.trouble.missing"), false),
        // A round is tried again by itself, a book is not.
        (Code::Offline | Code::Late | Code::BrokenOff, Some(cloud)) => (fill_of(cloud, "cloud.trouble.book", &[]), false),
        _ => sentence(trouble),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::Kind;

    #[test]
    fn trouble_is_a_sentence_and_only_one_kind_needs_a_new_sign_in() {
        for cloud in Kind::ALL {
            let of = |code: Code| sentence(&cloud.trouble(code));
            assert_eq!(of(Code::Offline), (fill_of(cloud, "cloud.trouble.network", &[]), false));
            assert_eq!(of(Code::SignedOut), (fill_of(cloud, "cloud.trouble.refused", &[]), true));
            assert_eq!(of(Code::Busy), (fill_of(cloud, "cloud.trouble.later", &[]), false));
            assert_eq!(of(Code::Inner), (t("cloud.trouble.broken"), false));
            assert_eq!(about_book(&cloud.trouble(Code::Offline)), (fill_of(cloud, "cloud.trouble.book", &[]), false));
            assert!(about_book(&cloud.trouble(Code::SignedOut)).1);
        }
        // Whoever is signed in to both hears which one it is.
        assert_ne!(sentence(&Kind::Dropbox.trouble(Code::Offline)), sentence(&Kind::Drive.trouble(Code::Offline)));
        // What nobody has thought of is said as it is.
        let strange = Trouble::from("strange");
        assert!(sentence(&strange).0.contains("strange") && about_book(&strange).0.contains("strange"));
        assert_ne!(t("cloud.trouble.network"), "cloud.trouble.network");
        let folder = sentence(&Kind::Dropbox.trouble(Code::NoFolder).with("folder", "/Apps/Bokks"));
        assert!(folder.0.contains("/Apps/Bokks") && !folder.1, "{folder:?}");
    }
}
