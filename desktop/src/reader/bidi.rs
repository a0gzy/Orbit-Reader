//! Scripts that are written from the right, Arabic and Hebrew. A text is kept, shaped and broken into lines in the order in which it is
//! read. Only when a line is ready its letters take the places where the eye looks for them; which of them go to the left is told by the
//! rules of Unicode (UAX 9).
use unicode_bidi::BidiInfo;

/// The direction of every character of a paragraph: even numbers go to the right, odd ones to the left, larger ones lie in smaller ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Levels {
    /// Of the paragraph as a whole: from its first letter that has a direction.
    pub base: u8,
    of: Vec<u8>,
}

fn is_from_the_right(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
}

impl Levels {
    /// `None` for a paragraph that goes to the right as a whole, as nearly all of them do.
    pub fn of(text: &[char]) -> Option<Self> {
        if !text.iter().copied().any(is_from_the_right) {
            return None;
        }
        let line: String = text.iter().collect();
        let info = BidiInfo::new(&line, None);
        let base = info.paragraphs.first().map_or(0, |paragraph| paragraph.level.number());
        let of = line.char_indices().map(|(byte, _)| info.levels.get(byte).map_or(base, |level| level.number())).collect();
        Some(Self { base, of })
    }

    /// Of a character; behind the last one that of the paragraph.
    pub fn at(&self, n: usize) -> u8 {
        self.of.get(n).copied().unwrap_or(self.base)
    }

    pub fn is_turned(&self) -> bool {
        self.base % 2 == 1
    }
}

/// In which order things with these levels stand on a line, from left to right: rule L2.
pub fn order(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    let most = levels.iter().copied().max().unwrap_or(0);
    for level in (1..=most).rev() {
        // Whatever lies as deep as this or deeper is turned round, piece by piece.
        for piece in order.chunk_by_mut(|&a, &b| (levels[a] >= level) == (levels[b] >= level)) {
            if levels[piece[0]] >= level {
                piece.reverse();
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The letters as they are seen from left to right.
    fn seen(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let Some(levels) = Levels::of(&chars) else { return text.to_owned() };
        let of: Vec<u8> = (0..chars.len()).map(|n| levels.at(n)).collect();
        order(&of).into_iter().map(|n| chars[n]).collect()
    }

    #[test]
    fn foreign_words_are_turned_in_their_place() {
        assert!(Levels::of(&['a', ' ', '\u{416}']).is_none());
        // Two words of Hebrew, the first one is read first and stands on the right.
        assert_eq!(seen("one \u{5d0}\u{5d1} \u{5d2}\u{5d3} two."), "one \u{5d3}\u{5d2} \u{5d1}\u{5d0} two.");
        // A paragraph that begins with them: its end is on the left, a number in it is read as everywhere.
        assert_eq!(seen("\u{5d0}\u{5d1} 12 \u{5d2}."), ".\u{5d2} 12 \u{5d1}\u{5d0}");
        let levels = Levels::of(&"\u{5d0} a".chars().collect::<Vec<_>>()).unwrap();
        assert_eq!((levels.is_turned(), levels.at(0), levels.at(2), levels.at(99)), (true, 1, 2, 1));
    }

    #[test]
    fn deeper_things_are_turned_first() {
        assert_eq!(order(&[0, 0, 0]), [0, 1, 2]);
        assert_eq!(order(&[1, 1, 2, 2, 1]), [4, 2, 3, 1, 0]);
        assert_eq!(order(&[0, 1, 1, 0, 1]), [0, 2, 1, 3, 4]);
        assert!(order(&[]).is_empty());
    }
}
