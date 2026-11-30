//! Reading progress, the `orbit-progress-v1.json` snapshot and the rule that
//! merges snapshots from other devices into the local state.
use crate::statistics::{ByBook, Counters};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Progress {
    pub book_id: String,
    pub title: String,
    pub chapter: usize,
    pub offset: usize,
    pub percent: f32,
    pub updated_at: u64,
    pub device: String,
    #[serde(default)]
    pub bookmarks: Vec<(usize, usize)>,
    #[serde(default)]
    pub moon_raw: Option<String>,
    #[serde(default)]
    pub text_revision: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u32,
    pub progress: Vec<Progress>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub statistics: ByBook,
    /// Changes readers made to the description of books (series, tags…), by
    /// book id; the later change of a book wins.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub edits: BTreeMap<String, crate::catalog::Edits>,
}

/// Positions replaced by a newer one are kept, at most this many.
pub const ARCHIVE_LIMIT: usize = 50;

fn validate(v: Snapshot) -> Result<Snapshot, String> {
    if v.version != 1
        || v.progress
            .iter()
            .any(|p| !p.percent.is_finite() || p.percent < 0.0 || p.percent > 1.0)
        || v.statistics.values().flat_map(|devices| devices.values())
            .any(|s| !s.seconds.is_finite() || s.seconds < 0.0)
    {
        return Err("Неподдерживаемый формат прогресса".into());
    }
    Ok(v)
}

pub fn read_snapshot(path: &Path) -> Result<Snapshot, String> {
    let b = fs::read(path).map_err(|e| e.to_string())?;
    decode_snapshot(&b)
}

pub fn decode_snapshot(b: &[u8]) -> Result<Snapshot, String> {
    if b.len() > 8_000_000 {
        return Err("Файл прогресса слишком большой".into());
    }
    validate(serde_json::from_slice(b).map_err(|e| e.to_string())?)
}

/// Validates a snapshot that was decoded by other means (an HTTP JSON body).
pub fn checked_snapshot(v: Snapshot) -> Result<Snapshot, String> {
    validate(v)
}

/// Remembers a position that is being replaced, so the reader can return to
/// it. The very start of a book is not worth keeping.
pub fn archive(archive: &mut Vec<Progress>, old: Progress) {
    if old.chapter != 0 || old.offset != 0 {
        archive.push(old);
        let extra = archive.len().saturating_sub(ARCHIVE_LIMIT);
        archive.drain(..extra);
    }
}

fn own_counters(
    seconds: &BTreeMap<String, f64>,
    words: &BTreeMap<String, usize>,
    book_id: &str,
) -> Counters {
    Counters {
        seconds: seconds.get(book_id).copied().unwrap_or_default(),
        words: words.get(book_id).copied().unwrap_or_default(),
    }
}

/// Everything a device knows, in the form sent to the other devices: its
/// positions, its own counters and the counters the others reported.
pub fn snapshot(
    device: &str,
    progress: &BTreeMap<String, Progress>,
    seconds: &BTreeMap<String, f64>,
    words: &BTreeMap<String, usize>,
    peers: &ByBook,
) -> Snapshot {
    let mut statistics = peers.clone();
    for book_id in seconds.keys().chain(words.keys()) {
        statistics
            .entry(book_id.clone())
            .or_default()
            .insert(device.to_owned(), own_counters(seconds, words, book_id));
    }
    Snapshot {
        version: 1,
        progress: progress.values().cloned().collect(),
        statistics,
        edits: BTreeMap::new(),
    }
}

/// The reading state one device keeps between sessions, borrowed for a merge.
pub struct Local<'a> {
    /// Identifier of this device in the statistics.
    pub device: &'a str,
    pub progress: &'a mut BTreeMap<String, Progress>,
    /// Seconds and words read on this device, by book.
    pub seconds: &'a mut BTreeMap<String, f64>,
    pub words: &'a mut BTreeMap<String, usize>,
    /// Counters reported by the other devices, by book and device.
    pub peers: &'a mut ByBook,
    /// Positions that lost to a newer one or do not fit the local text.
    pub archive: &'a mut Vec<Progress>,
}

impl Local<'_> {
    /// Everything this device knows, in the form sent to the other devices.
    pub fn snapshot(&self) -> Snapshot {
        snapshot(self.device, self.progress, self.seconds, self.words, self.peers)
    }

    /// Takes over what another device reported. Counters of one device are
    /// combined by maximum; the most recently read position of a book wins and
    /// the one it replaces goes to the archive. `revisions` holds the text
    /// revision of every book loaded here: a remote position made for another
    /// text cannot be applied and is archived instead.
    ///
    /// Returns the ids of the books whose position was replaced.
    pub fn merge(&mut self, revisions: &BTreeMap<String, String>, snap: Snapshot) -> Vec<String> {
        for (book_id, devices) in snap.statistics {
            for (device, counters) in devices {
                if device == self.device {
                    let local = own_counters(self.seconds, self.words, &book_id);
                    self.seconds
                        .insert(book_id.clone(), local.seconds.max(counters.seconds));
                    self.words
                        .insert(book_id.clone(), local.words.max(counters.words));
                } else {
                    self.peers
                        .entry(book_id.clone())
                        .or_default()
                        .entry(device)
                        .or_default()
                        .merge(counters);
                }
            }
        }
        let mut replaced = Vec::new();
        for remote in snap.progress {
            if self.progress.get(&remote.book_id).is_some_and(|local| {
                remote.device == self.device
                    && local.device == self.device
                    && remote.updated_at <= local.updated_at
            }) {
                continue;
            }
            if let Some(expected) = revisions.get(&remote.book_id) {
                if remote.text_revision.as_ref() != Some(expected) {
                    if !self.archive.contains(&remote) {
                        self.archive.push(remote);
                    }
                    continue;
                }
            }
            // The most recently read position wins; the other one is kept in the archive.
            let newer = self.progress.get(&remote.book_id).is_none_or(|local| {
                remote.updated_at > local.updated_at
                    && (local.chapter, local.offset, &local.bookmarks)
                        != (remote.chapter, remote.offset, &remote.bookmarks)
            });
            if newer {
                let id = remote.book_id.clone();
                if let Some(old) = self.progress.insert(id.clone(), remote) {
                    archive(self.archive, old);
                }
                replaced.push(id);
            }
        }
        replaced
    }
}

pub fn parse_po(s: &str) -> Result<(String, String), String> {
    let (device, rest) = s
        .trim()
        .split_once('*')
        .ok_or("Ожидается device*position|extra")?;
    let pos = rest;
    if device.is_empty() || pos.is_empty() {
        return Err("Пустая позиция".into());
    }
    legacy_coordinates(pos)?;
    Ok((device.into(), pos.into()))
}

pub fn legacy_coordinates(raw: &str) -> Result<(i64, i64, i64, i64), String> {
    let (position, extra) = match raw.split_once('|') {
        Some((a, b)) => (
            a,
            Some(
                b.parse::<i64>()
                    .map_err(|_| "Некорректное дополнительное значение .po")?,
            ),
        ),
        None => (raw, None),
    };
    let number = |s: &str| {
        s.parse::<i64>()
            .map_err(|_| "Некорректная числовая позиция .po".to_string())
    };
    let (chapter, split, rest) = if let Some((prefix, rest)) = position.split_once('#') {
        let (chapter, split) = prefix.split_once('@').unwrap_or((prefix, "0"));
        (number(chapter)?, number(split)?, rest)
    } else {
        (0, 0, position)
    };
    let offset = number(rest.split(':').next().unwrap_or(rest))?.max(0);
    Ok((chapter, split, offset, extra.unwrap_or(-1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(book: &str, chapter: usize, offset: usize, updated_at: u64, device: &str) -> Progress {
        Progress {
            book_id: book.into(),
            title: book.into(),
            chapter,
            offset,
            percent: 0.5,
            updated_at,
            device: device.into(),
            bookmarks: vec![],
            moon_raw: None,
            text_revision: Some("rev".into()),
        }
    }

    #[derive(Default)]
    struct State {
        progress: BTreeMap<String, Progress>,
        seconds: BTreeMap<String, f64>,
        words: BTreeMap<String, usize>,
        peers: ByBook,
        archive: Vec<Progress>,
    }

    impl State {
        fn local(&mut self) -> Local<'_> {
            Local {
                device: "tablet",
                progress: &mut self.progress,
                seconds: &mut self.seconds,
                words: &mut self.words,
                peers: &mut self.peers,
                archive: &mut self.archive,
            }
        }
    }

    fn snapshot(progress: Vec<Progress>) -> Snapshot {
        Snapshot {
            version: 1,
            progress,
            statistics: Default::default(),
            edits: Default::default(),
        }
    }

    fn revisions() -> BTreeMap<String, String> {
        BTreeMap::from([("book".to_owned(), "rev".to_owned())])
    }

    #[test]
    fn the_most_recently_read_position_wins_and_the_loser_is_archived() {
        let mut state = State::default();
        state.progress.insert("book".into(), at("book", 2, 100, 50, "tablet"));
        // An older position from the computer changes nothing.
        let replaced = state.local().merge(&revisions(), snapshot(vec![at("book", 1, 5, 40, "pc")]));
        assert!(replaced.is_empty());
        assert_eq!(state.progress["book"].chapter, 2);
        assert!(state.archive.is_empty());
        // A newer one is adopted; the tablet position can be returned to.
        let replaced = state.local().merge(&revisions(), snapshot(vec![at("book", 3, 7, 60, "pc")]));
        assert_eq!(replaced, ["book"]);
        assert_eq!((state.progress["book"].chapter, state.progress["book"].offset), (3, 7));
        assert_eq!(state.progress["book"].device, "pc");
        assert_eq!(state.archive, [at("book", 2, 100, 50, "tablet")]);
        // The same place with a newer stamp is not a move.
        let replaced = state.local().merge(&revisions(), snapshot(vec![at("book", 3, 7, 90, "phone")]));
        assert!(replaced.is_empty());
        assert_eq!(state.progress["book"].updated_at, 60);
        // A book unknown here is simply taken.
        let replaced = state.local().merge(&revisions(), snapshot(vec![at("other", 1, 1, 10, "pc")]));
        assert_eq!(replaced, ["other"]);
    }

    #[test]
    fn own_echo_and_foreign_text_are_not_applied() {
        let mut state = State::default();
        state.progress.insert("book".into(), at("book", 2, 100, 50, "tablet"));
        // Our own earlier report coming back from the cloud.
        state.local().merge(&revisions(), snapshot(vec![at("book", 1, 0, 50, "tablet")]));
        assert_eq!(state.progress["book"].chapter, 2);
        // A position made for a different extraction of the text.
        let mut foreign = at("book", 9, 9, 999, "pc");
        foreign.text_revision = Some("other".into());
        for _ in 0..2 {
            let replaced = state.local().merge(&revisions(), snapshot(vec![foreign.clone()]));
            assert!(replaced.is_empty());
        }
        assert_eq!(state.progress["book"].chapter, 2);
        assert_eq!(state.archive, [foreign]);
        // The start of a book is not worth archiving.
        state.progress.insert("book".into(), at("book", 0, 0, 50, "tablet"));
        state.archive.clear();
        state.local().merge(&revisions(), snapshot(vec![at("book", 4, 4, 70, "pc")]));
        assert!(state.archive.is_empty());
    }

    #[test]
    fn archive_keeps_the_latest_positions_only() {
        let mut state = State::default();
        for step in 0..(ARCHIVE_LIMIT as u64 + 5) {
            state.local().merge(&revisions(), snapshot(vec![at("book", 1, step as usize + 1, step + 1, "pc")]));
        }
        assert_eq!(state.archive.len(), ARCHIVE_LIMIT);
        assert_eq!(state.archive.last().unwrap().offset, ARCHIVE_LIMIT + 4);
    }

    #[test]
    fn statistics_merge_by_device_and_survive_a_round_trip() {
        let mut state = State::default();
        state.seconds.insert("book".into(), 100.);
        state.words.insert("book".into(), 400);
        let mut remote = snapshot(vec![]);
        remote.statistics.insert(
            "book".into(),
            BTreeMap::from([
                ("tablet".to_owned(), Counters { seconds: 80., words: 500 }),
                ("pc".to_owned(), Counters { seconds: 30., words: 90 }),
            ]),
        );
        state.local().merge(&revisions(), remote.clone());
        state.local().merge(&revisions(), remote);
        // Own counters: the maximum of what is stored here and in the cloud.
        assert_eq!((state.seconds["book"], state.words["book"]), (100., 500));
        assert_eq!(state.peers["book"]["pc"], Counters { seconds: 30., words: 90 });
        let sent = state.local().snapshot();
        assert_eq!(sent.statistics["book"]["tablet"], Counters { seconds: 100., words: 500 });
        assert_eq!(sent.statistics["book"]["pc"], Counters { seconds: 30., words: 90 });
        let bytes = serde_json::to_vec(&sent).unwrap();
        assert_eq!(decode_snapshot(&bytes).unwrap().statistics, sent.statistics);
    }

    #[test]
    fn snapshot_format_is_the_documented_one() {
        let text = r#"{"version":1,"progress":[{"book_id":"sha256-of-source-bytes","title":"Book","chapter":0,"offset":123,"percent":0.2,"updated_at":1795590000,"device":"desktop-id","bookmarks":[[0,123]],"moon_raw":null}]}"#;
        let snap = decode_snapshot(text.as_bytes()).unwrap();
        assert_eq!(snap.progress[0].bookmarks, [(0, 123)]);
        assert_eq!(snap.progress[0].text_revision, None);
        let again: serde_json::Value = serde_json::to_value(&snap).unwrap();
        assert_eq!(again["progress"][0]["offset"], 123);
        assert!(again.get("statistics").is_none());
        assert!(decode_snapshot(br#"{"version":2,"progress":[]}"#).is_err());
        assert!(decode_snapshot(text.replace("0.2", "1.5").as_bytes()).is_err());
    }
}
