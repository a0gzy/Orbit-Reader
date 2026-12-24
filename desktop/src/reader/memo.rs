//! Page numbers remembered from one start of the program to the next: a book of 1.6 million letters is set in about a second
//! only to count them, and until then they would be guesses.
use super::set::Layout;
use crate::disk;
use gpui::{App, AppContext as _};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

/// Settings that are remembered: book by size of the text by size of the page.
const MOST: usize = 40;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    clock: u64,
    /// Key -> when it was used, pages of every chapter.
    pages: BTreeMap<String, (u64, Vec<u32>)>,
}

pub struct Memo {
    file: Option<PathBuf>,
    kept: Kept,
}

impl Memo {
    pub fn new(file: Option<PathBuf>) -> Self {
        Self { kept: file.as_deref().and_then(disk::read).unwrap_or_default(), file }
    }

    /// Everything that decides where the pages end, in a short name.
    pub fn key(book: &str, layout: &Layout, openings: &[f32]) -> String {
        // The number says how pages are made: it goes up when the same settings give other pages.
        format!("{book:.16}-{:016x}", disk::name(&format!("6 {layout:?} {openings:?}")))
    }

    /// The book was read anew: its pages may end elsewhere now.
    pub fn forget(&mut self, book: &str) {
        let own = format!("{book:.16}-");
        self.kept.pages.retain(|key, _| !key.starts_with(&own));
    }

    pub fn recall(&mut self, key: &str) -> Option<Vec<u32>> {
        self.kept.clock += 1;
        let clock = self.kept.clock;
        self.kept.pages.get_mut(key).map(|(used, pages)| {
            *used = clock;
            pages.clone()
        })
    }

    pub fn remember(&mut self, key: String, pages: Vec<u32>, cx: &App) {
        self.kept.clock += 1;
        self.kept.pages.insert(key, (self.kept.clock, pages));
        while self.kept.pages.len() > MOST {
            let Some(oldest) = self.kept.pages.iter().min_by_key(|(_, v)| v.0).map(|(k, _)| k.clone()) else { break };
            self.kept.pages.remove(&oldest);
        }
        if let Some(file) = self.file.clone() {
            let kept = self.kept.clone();
            cx.background_spawn(async move {
                if let Err(error) = disk::write_json(&file, &kept) {
                    eprintln!("page numbers are not remembered: {error}");
                }
            })
            .detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_tell_settings_apart() {
        let layout = |size: f32| Layout { size, ..Default::default() };
        let key = Memo::key("0123456789abcdef0123", &layout(19.), &[165.; 3]);
        assert_eq!(key, Memo::key("0123456789abcdef0123", &layout(19.), &[165.; 3]));
        assert_ne!(key, Memo::key("0123456789abcdef0123", &layout(20.), &[165.; 3]));
        assert_ne!(key, Memo::key("0123456789abcdef0123", &layout(19.), &[0.; 3]));
        assert_ne!(key, Memo::key("fedcba9876543210", &layout(19.), &[165.; 3]));
        assert!(key.starts_with("0123456789abcdef-") && key.len() == 33);
        let mut memo = Memo::new(None);
        for key in [&key, &Memo::key("fedcba9876543210", &layout(19.), &[165.; 3])] {
            memo.kept.pages.insert(key.clone(), (1, vec![3]));
        }
        memo.forget("0123456789abcdef0123");
        assert_eq!((memo.recall(&key), memo.kept.pages.len()), (None, 1));
    }
}
