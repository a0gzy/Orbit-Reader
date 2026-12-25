//! Words that a compositor treats in their own way: names of the parts of a book, small words that lean on their neighbours,
//! abbreviations. They are those of the books, whatever the program speaks, and stand in `text/books.json`.
use crate::ui::text;
use std::sync::LazyLock;

/// Several words, each as characters.
#[derive(Debug, Default)]
pub struct Words(Vec<Vec<char>>);

impl Words {
    pub fn has(&self, word: &[char]) -> bool {
        self.0.iter().any(|w| w == word)
    }

    pub fn has_text(&self, word: &str) -> bool {
        self.0.iter().any(|w| w.iter().copied().eq(word.chars()))
    }

    /// Whether some text begins with one of them.
    pub fn begin(&self, text: &str) -> bool {
        self.0.iter().any(|word| text.chars().take(word.len()).eq(word.iter().copied()))
    }
}

#[derive(Debug, Default)]
pub struct Lists {
    /// Parts of a book that have numbers, and what may stand there instead of one: "the last".
    pub numbered: Words,
    pub last: Words,
    /// Parts that stand without a number: a prologue.
    pub alone: Words,
    /// Words of three letters that belong to the next word.
    pub lean: Words,
    /// Particles that belong to the word before.
    pub follow: Words,
    /// Abbreviations that belong to the next word; the second halves of "i. e."; and single letters that may also end a
    /// sentence, so that a capital after them means nothing.
    pub abbreviations: Words,
    pub second_abbreviations: Words,
    pub end_a_sentence: Words,
    /// Chapters where the footnotes stand.
    pub notes: Words,
    /// Beginnings of words in the names of chapters behind the story.
    pub behind: Words,
    /// Behind these a figure above the line is a power and no footnote.
    pub units: Words,
}

pub fn lists() -> &'static Lists {
    static LISTS: LazyLock<Lists> = LazyLock::new(|| {
        let list = |key: &str| Words(text::list(key).iter().map(|word| word.chars().collect()).collect());
        Lists {
            numbered: list("books.words.numbered"),
            last: list("books.words.last"),
            alone: list("books.words.alone"),
            lean: list("books.words.lean"),
            follow: list("books.words.follow"),
            abbreviations: list("books.words.abbreviations"),
            second_abbreviations: list("books.words.second_abbreviations"),
            end_a_sentence: list("books.words.end_a_sentence"),
            notes: list("books.words.notes"),
            behind: list("books.words.behind"),
            units: list("books.words.units"),
        }
    });
    &LISTS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_list_is_there() {
        let l = lists();
        let all =
            [&l.numbered, &l.last, &l.alone, &l.lean, &l.follow, &l.abbreviations, &l.second_abbreviations, &l.end_a_sentence, &l.units];
        assert!(all.iter().all(|list| list.0.len() > 1) && l.notes.begin("notes of a sailor") && !l.notes.begin("not"));
        assert!(l.numbered.has_text("chapter") && l.abbreviations.has(&['M', 'r', '.']) && !l.lean.has(&[]));
    }
}
