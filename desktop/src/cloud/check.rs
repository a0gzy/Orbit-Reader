//! `--moon-check <report.txt> [--cloud] [chapter@split#offset:percent ...]`: how places of Moon+ Reader fall onto the books of this library.
//! Nothing is written, neither into the library nor into Dropbox. The report holds titles and pieces of text: it is for the owner of the books.
use super::{Kind, door::Door, with};
use crate::prefs::Prefs;
use orbit_core::{
    moon::{BookVersion, Position, encode, locate},
    shelf::Shelf,
};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path};

/// The first letters of a place, on one line.
fn piece(shelf: &Shelf, id: &str, chapter: usize, offset: usize) -> (String, String) {
    let Ok(found) = shelf.chapter(id, chapter) else { return Default::default() };
    let text = found.text.chars().skip(offset).take(90).map(|letter| if letter == '\n' { '/' } else { letter });
    (found.title, text.collect())
}

fn describe(report: &mut String, shelf: &Shelf, version: &BookVersion, position: &Position) -> std::fmt::Result {
    match locate(version, position) {
        Ok(found) => {
            let back = encode(&BookVersion { spacing: Some(found.spacing), ..version.clone() }, found.chapter, found.offset);
            let (title, text) = piece(shelf, &version.id, found.chapter, found.offset);
            let (raw, decisive) = (&position.raw, found.decisive);
            writeln!(
                report,
                "  {raw} -> chapter {} offset {} ({:?}, decisive={decisive}) | back: {back:?}",
                found.chapter, found.offset, found.spacing
            )?;
            writeln!(report, "    title: {title}\n    text:  {text}")
        }
        Err(error) => writeln!(report, "  {} -> ERROR {error}", position.raw),
    }
}

/// The report about the library in this folder. `cloud` asks Dropbox for the files of Moon+ Reader too.
fn report(folder: &Path, prefs: &Prefs, cloud: bool, samples: &[String]) -> Result<String, String> {
    if !folder.join("reading.json").is_file() {
        return Err(format!("{}: no library", folder.display()));
    }
    let shelf = Shelf::open(folder, "desktop")?;
    let mut report = String::new();
    let names: BTreeMap<String, BookVersion> = shelf.moon_names();
    let say = |report: &mut String| -> std::fmt::Result {
        for (name, version) in &names {
            let Ok(entry) = shelf.book(&version.id) else { continue };
            let (chapters, toc, link) = (entry.chapters.len(), entry.moon_chapters.len(), shelf.moon_links().get(&version.id));
            writeln!(report, "BOOK {} | chapters {chapters} | moon toc entries {toc} | file {name:?} | link {link:?}", entry.title)?;
            if let Some(place) = shelf.progress(&version.id) {
                let (_, text) = piece(&shelf, &version.id, place.chapter, place.offset);
                let there = encode(version, place.chapter, place.offset);
                writeln!(report, "  local: chapter {} offset {} -> moon {there:?}\n    text:  {text}", place.chapter, place.offset)?;
            }
            for raw in samples {
                match Position::parse(&format!("check*{raw}")) {
                    Some(position) => describe(report, &shelf, version, &position)?,
                    None => writeln!(report, "  {raw} -> not a position")?,
                }
            }
        }
        Ok(())
    };
    say(&mut report).map_err(|error| error.to_string())?;
    if cloud {
        let client = Door::new(with(Kind::Dropbox, &prefs.cloud)).open(shelf.device())?;
        let Some(client) = client.dropbox() else { return Ok(report) };
        let say = |report: &mut String| -> Result<(), String> {
            let failed = |error: std::fmt::Error| error.to_string();
            writeln!(report, "CLOUD").map_err(failed)?;
            for found in client.moon_positions(&names, &BTreeMap::new())? {
                let title = shelf.book(&found.book_id).map(|book| book.title.clone()).unwrap_or_default();
                writeln!(report, " {title} | rev {} | modified {} | device {:?}", found.revision, found.modified, found.writer())
                    .map_err(failed)?;
                if let Err(error) = &found.target {
                    writeln!(report, "  target: ERROR {error}").map_err(failed)?;
                }
                if let (Some(position), Some(version)) = (&found.position, names.values().find(|version| version.id == found.book_id)) {
                    describe(report, &shelf, version, position).map_err(failed)?;
                }
            }
            Ok(())
        };
        say(&mut report)?;
    }
    Ok(report)
}

/// Runs the check when the command line asks for it. `data` is the folder of the library.
pub fn asked(args: &[String], data: &Path, prefs: &Prefs) -> Option<Result<String, String>> {
    let at = args.iter().position(|arg| arg == "--moon-check")?;
    let Some(out) = args.get(at + 1).filter(|out| !out.starts_with("--")) else {
        return Some(Err("--moon-check <report.txt> [--cloud] [chapter@split#offset:percent ...]".into()));
    };
    let samples: Vec<String> = args[at + 2..].iter().filter(|arg| arg.contains('#')).cloned().collect();
    let made = report(data, prefs, args.iter().any(|arg| arg == "--cloud"), &samples);
    Some(made.and_then(|text| {
        fs::write(out, &text).map(|()| format!("{out}: {} lines", text.lines().count())).map_err(|error| format!("{out}: {error}"))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::books::golden;

    #[test]
    fn the_report_tells_where_places_fall_and_changes_nothing() {
        let folder = std::env::temp_dir().join(format!("orbit-moon-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        assert!(report(&folder, &Prefs::default(), false, &[]).is_err() && !folder.exists());
        let mut shelf = Shelf::open(&folder, "desktop").unwrap();
        let id = shelf.add("golden.epub", &golden::epub()).unwrap().id;
        shelf.set_position(&id, 1, 4).unwrap();
        let before = fs::read(folder.join("reading.json")).unwrap();
        let text = report(&folder, &Prefs::default(), false, &["1@0#10:3.0%".into(), "nonsense".into()]).unwrap();
        assert!(
            text.contains("local: chapter 1 offset 4 -> moon") && text.contains("1@0#10") && text.contains("nonsense -> not a position"),
            "{text}"
        );
        assert_eq!(fs::read(folder.join("reading.json")).unwrap(), before);
        let args = |list: &[&str]| list.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        assert!(asked(&args(&["orbit"]), &folder, &Prefs::default()).is_none());
        assert!(asked(&args(&["orbit", "--moon-check", "--cloud"]), &folder, &Prefs::default()).unwrap().is_err());
        let out = folder.join("report.txt").to_string_lossy().into_owned();
        assert!(asked(&args(&["orbit", "--moon-check", &out]), &folder, &Prefs::default()).unwrap().is_ok() && Path::new(&out).is_file());
        fs::remove_dir_all(folder).unwrap();
    }
}
