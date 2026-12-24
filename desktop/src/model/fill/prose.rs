//! Pages for the invented books: paragraphs of `text/example/prose.json` in an order of their own for every book, so that nothing
//! comes back before everything else had its turn and no chapter begins like the one before.
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct Prose {
    openings: Vec<String>,
    paragraphs: Vec<String>,
    /// Lines that belong together.
    talks: Vec<Vec<String>>,
    endings: Vec<String>,
}

/// Splitmix64: the same book on every computer.
struct Dice(u64);

impl Dice {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, count: usize) -> usize {
        (self.draw() % count.max(1) as u64) as usize
    }
}

/// Cards that are dealt until none is left, then shuffled again.
struct Deck {
    count: usize,
    left: Vec<usize>,
    /// The last ones of a round lie at the bottom of the next: a page must not say the same twice.
    dealt: Vec<usize>,
}

impl Deck {
    fn new(count: usize) -> Self {
        Self { count, left: Vec::new(), dealt: Vec::new() }
    }

    fn deal(&mut self, dice: &mut Dice) -> usize {
        if self.left.is_empty() {
            self.left = (0..self.count).collect();
            for i in (1..self.count).rev() {
                self.left.swap(i, dice.below(i + 1));
            }
            let fresh = self.dealt.split_off(self.dealt.len().saturating_sub(self.count / 3));
            self.left.sort_by_key(|card| !fresh.contains(card));
            self.dealt.clear();
        }
        let card = self.left.pop().unwrap_or(0);
        self.dealt.push(card);
        card
    }
}

pub struct Writer<'a> {
    prose: &'a Prose,
    own: &'a [String],
    cast: &'a HashMap<String, String>,
    dice: Dice,
    openings: Deck,
    paragraphs: Deck,
    talks: Deck,
    endings: Deck,
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

impl<'a> Writer<'a> {
    pub fn new(prose: &'a Prose, own: &'a [String], cast: &'a HashMap<String, String>, seed: &str) -> Self {
        let seed = seed.bytes().fold(7, |seed: u64, byte| seed.wrapping_mul(31).wrapping_add(u64::from(byte)));
        Self {
            openings: Deck::new(prose.openings.len()),
            paragraphs: Deck::new(prose.paragraphs.len() + own.len()),
            talks: Deck::new(prose.talks.len()),
            endings: Deck::new(prose.endings.len()),
            prose,
            own,
            cast,
            dice: Dice(seed),
        }
    }

    fn named(&self, text: &str) -> String {
        self.cast.iter().fold(text.to_owned(), |text, (role, name)| text.replace(&format!("{{{role}}}"), name))
    }

    /// Paragraphs of about this many words. `fixed` stands at the beginning instead of an opening.
    pub fn chapter(&mut self, length: usize, fixed: &[String]) -> Vec<String> {
        let mut text: Vec<String> = fixed.to_vec();
        if text.is_empty() {
            let opening = self.openings.deal(&mut self.dice);
            text.push(self.named(&self.prose.openings[opening]));
        }
        let ending = self.endings.deal(&mut self.dice);
        let ending = self.named(&self.prose.endings[ending]);
        let mut count: usize = text.iter().map(|p| words(p)).sum::<usize>() + words(&ending);
        while count + 20 < length {
            let mut next: Vec<String> = Vec::new();
            for _ in 0..1 + self.dice.below(4) {
                let i = self.paragraphs.deal(&mut self.dice);
                let paragraph = self.named(self.prose.paragraphs.get(i).unwrap_or_else(|| &self.own[i - self.prose.paragraphs.len()]));
                // Now and then two of them are one long paragraph, as in every book.
                match next.last_mut().filter(|last| words(last) < 60) {
                    Some(last) if self.dice.below(5) < 2 => *last = format!("{last} {paragraph}"),
                    _ => next.push(paragraph),
                }
            }
            if self.dice.below(5) < 2 {
                let talk = self.talks.deal(&mut self.dice);
                next.extend(self.prose.talks[talk].iter().map(|line| self.named(line)));
            }
            for paragraph in next {
                // A talk may be left unfinished, a chapter must not become half as long again.
                if count + 20 < length {
                    count += words(&paragraph);
                    text.push(paragraph);
                }
            }
        }
        text.push(ending);
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapters_have_their_length_and_begin_differently() {
        let prose: Prose = serde_json::from_str(include_str!("../../../text/example/prose.json")).unwrap();
        let cast = ["he", "he_d", "he_a", "she"].map(|role| (role.to_owned(), role.to_uppercase())).into();
        let own = ["Own {he}.".to_owned()];
        let mut writer = Writer::new(&prose, &own, &cast, "a");
        let mut before = String::new();
        for length in [2000, 300, 7000, 2500, 2500, 60].into_iter().cycle().take(90) {
            let text = writer.chapter(length, &[]);
            let count: usize = text.iter().map(|p| words(p)).sum();
            assert!(count.abs_diff(length) < 140, "{count} words instead of {length}");
            assert_ne!(text[0], before);
            assert!(text.iter().all(|p| !p.contains(['{', '}'])));
            // Nobody reads the same words twice on one page.
            assert!(text.windows(8).all(|page| (1..8).all(|i| page[0] != page[i] || page[0].chars().count() < 60)));
            before = text[0].clone();
        }
        assert_eq!(writer.chapter(100, &["Fixed.".into()])[0], "Fixed.");
        let again = Writer::new(&prose, &own, &cast, "a").chapter(500, &[]);
        assert_eq!(again, Writer::new(&prose, &own, &cast, "a").chapter(500, &[]));
        assert_ne!(again, Writer::new(&prose, &own, &cast, "b").chapter(500, &[]));
    }
}
