//! What the clouds are called. A language may bend a name, so a sentence takes the form that it needs: `{name}` is "Google Drive", `{in}`, `{from}`
//! and `{to}` are the same with the little word before it, and `{service}` is who one speaks to there, "Google", a word that no language bends.
use super::Kind;
use crate::{
    model::Away,
    ui::{fill, t},
};
use gpui::SharedString;
use orbit_core::trouble::Trouble;

const HOLES: [&str; 5] = ["name", "in", "from", "to", "service"];

fn keys(cloud: Kind) -> [&'static str; 5] {
    match cloud {
        Kind::Dropbox => [
            "cloud.name.dropbox",
            "cloud.name.dropbox.in",
            "cloud.name.dropbox.from",
            "cloud.name.dropbox.to",
            "cloud.name.dropbox.service",
        ],
        Kind::Drive => {
            ["cloud.name.drive", "cloud.name.drive.in", "cloud.name.drive.from", "cloud.name.drive.to", "cloud.name.drive.service"]
        }
    }
}

/// "Google Drive".
pub fn name(cloud: Kind) -> SharedString {
    t(keys(cloud)[0])
}

/// Every hole for its name, with what goes into it.
pub fn holes_of(cloud: Kind) -> [(&'static str, SharedString); 5] {
    let keys = keys(cloud);
    std::array::from_fn(|n| (HOLES[n], t(keys[n])))
}

/// `fill` for a sentence about this cloud. What else stands in it goes first: `{name}` may be a file.
pub fn fill_of(cloud: Kind, key: &str, values: &[(&str, &str)]) -> SharedString {
    let names = holes_of(cloud);
    let all: Vec<(&str, &str)> = values.iter().copied().chain(names.iter().map(|(hole, name)| (*hole, name.as_ref()))).collect();
    fill(key, &all)
}

/// The cloud that a trouble is about.
pub fn cloud_of(trouble: &Trouble) -> Option<Kind> {
    let (_, key) = trouble.with.iter().find(|(name, _)| *name == "cloud")?;
    Kind::ALL.into_iter().find(|cloud| cloud.key() == key)
}

/// Where a book lies that is in one cloud or in several: "in Google Drive", "in the clouds".
pub fn within(away: Away) -> SharedString {
    t(away.only().map_or("cloud.both.in", |cloud| keys(cloud)[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_has_the_name_in_the_form_it_needs() {
        for cloud in Kind::ALL {
            let said = fill_of(cloud, "cloud.trouble.name", &[]);
            assert!(said.contains(t(keys(cloud)[1]).as_ref()) && !said.contains('{'), "{said}");
            assert!(keys(cloud).iter().all(|key| t(key) != *key), "{cloud:?} has no name");
        }
        // The value of the sentence, and not the cloud.
        assert_eq!(fill_of(Kind::Drive, "{name} {to}", &[("name", "a.epub")]), format!("a.epub {}", t("cloud.name.drive.to")));
        let one = Away::of([Kind::Drive]);
        assert_eq!((within(one), within(one.and(Kind::Dropbox))), (t("cloud.name.drive.in"), t("cloud.both.in")));
    }
}
