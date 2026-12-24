//! How the letters of a file are written. A text that is UTF-8 comes out exactly as it lies there, with its mark if it has one:
//! places on every device are offsets into it. For the rest, which versions before parser 4 refused, it is told by the mark at the
//! beginning, then by what an XML says about itself, then by a careful guess: how often letters stand in Russian.
//!
//! What is found here must never change for a file that could be read once: the text would be another one, and places are lost.
use encoding_rs::{Encoding, IBM866, KOI8_R, UTF_16BE, UTF_16LE, UTF_8, WINDOWS_1251, WINDOWS_1252};
use std::borrow::Cow;

/// Nobody can tell what stands in the file, or it is no text at all.
pub(crate) const UNKNOWN: &str = "Не удалось понять, в какой кодировке этот файл. Сохраните его в UTF-8.";

/// How many Russian letters of a thousand are which, from the first letter of the alphabet to the last.
const OFTEN: [i64; 32] = [
    80, 16, 45, 17, 30, 85, 9, 17, 74, 12, 35, 44, 32, 67, 110, 28, 47, 55, 63, 26, 3, 10, 5, 14, 7, 4, 1, 19, 17, 3, 6, 20,
];
/// What a sign is worth that stands between the letters of any text: quotation marks, dashes, spaces.
const SIGN: i64 = 12;
/// And one that no story has: pieces of frames, control characters.
const STRANGE: i64 = -60;
/// In the right encoding a letter is worth 56 on average, a capital 47; read in another of the three at most 37.
const LEAST: i64 = 20;

/// The text of a plain file.
pub(crate) fn plain(bytes: &[u8]) -> Result<Cow<'_, str>, String> {
    decode(bytes, None)
}

/// The text of an XML file, FB2 or a part of an EPUB, which may say itself how it is written.
pub(crate) fn xml(bytes: &[u8]) -> Result<Cow<'_, str>, String> {
    decode(bytes, declared(bytes))
}

fn decode<'a>(bytes: &'a [u8], declared: Option<&'static Encoding>) -> Result<Cow<'a, str>, String> {
    if let Some(wide) = wide(bytes) {
        return Ok(wide.decode_with_bom_removal(bytes).0);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(Cow::Borrowed(text));
    }
    if let Some(encoding) = declared.filter(|encoding| *encoding != UTF_8 && *encoding != UTF_16LE && *encoding != UTF_16BE) {
        // With errors it is something else than it says.
        if let (text, false) = encoding.decode_without_bom_handling(bytes) {
            return Ok(text);
        }
    }
    guess(bytes).map(|encoding| encoding.decode_without_bom_handling(bytes).0).ok_or_else(|| UNKNOWN.into())
}

/// UTF-16, by its mark or by the bytes themselves: the letters of a language stand on one or two pages of 256 characters, so half of
/// the bytes are nearly all the same. In no other encoding does a text have bytes that are zero.
fn wide(bytes: &[u8]) -> Option<&'static Encoding> {
    match bytes {
        [0xff, 0xfe, ..] => return Some(UTF_16LE),
        [0xfe, 0xff, ..] => return Some(UTF_16BE),
        _ => {}
    }
    let sample = &bytes[..bytes.len().min(8192) & !1];
    if !sample.contains(&0) {
        return None;
    }
    // Latin letters and signs stand on the page 0, Cyrillic ones on the page 4.
    let pages = |first: usize| sample.iter().skip(first).step_by(2).filter(|byte| matches!(byte, 0 | 4)).count();
    let (even, odd, all) = (pages(0), pages(1), sample.len() / 2);
    let clear = |page: usize, other: usize| page * 100 >= all * 85 && other * 100 <= all * 15;
    if clear(odd, even) {
        Some(UTF_16LE)
    } else if clear(even, odd) {
        Some(UTF_16BE)
    } else {
        None
    }
}

/// What the first line of an XML, or the head of an HTML page, says: `encoding="windows-1251"`, `charset=koi8-r`.
fn declared(bytes: &[u8]) -> Option<&'static Encoding> {
    // The head of a file has only letters that are the same in all encodings.
    let head: String = bytes.iter().take(1024).map(|byte| char::from(*byte)).collect();
    let label = |after: &str| {
        let value = after.trim_start().strip_prefix('=')?.trim_start().trim_start_matches(['"', '\'']);
        let end = value.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))).unwrap_or(value.len());
        Encoding::for_label(&value.as_bytes()[..end])
    };
    let line = head.trim_start_matches('\u{feff}').trim_start();
    let first = line.strip_prefix("<?xml").and_then(|line| line.split_once("?>")).and_then(|(line, _)| line.split_once("encoding"));
    first.and_then(|(_, after)| label(after)).or_else(|| label(head.split_once("charset")?.1))
}

/// The encoding in which a text without any word about it is most likely written.
fn guess(bytes: &[u8]) -> Option<&'static Encoding> {
    // Something else than a text.
    let control = bytes.iter().filter(|byte| matches!(byte, 0..=8 | 14..=26 | 28..=31)).count();
    if control * 200 > bytes.len() {
        return None;
    }
    // UTF-8 in which a few letters were damaged.
    let (mut whole, mut broken) = (0, 0);
    for chunk in bytes.utf8_chunks() {
        whole += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        broken += usize::from(!chunk.invalid().is_empty());
    }
    if whole > broken * 10 {
        return Some(UTF_8);
    }
    let mut counts = [0_i64; 256];
    bytes.iter().for_each(|byte| counts[usize::from(*byte)] += 1);
    // Accents in a text of Latin letters: such a letter stands beside others of them, a Russian one hardly ever.
    let letters: i64 = counts[0xc0..].iter().sum();
    let latin = |byte: Option<&u8>| byte.is_some_and(u8::is_ascii_alphabetic);
    let among = |n: usize| latin(bytes.get(n + 1)) || n > 0 && latin(bytes.get(n - 1));
    let mixed = bytes.iter().enumerate().filter(|(n, byte)| **byte >= 0xc0 && among(*n)).count() as i64;
    let high: i64 = counts[0x80..].iter().sum();
    // Only quotation marks, dashes and spaces: they stand at the same places in the Russian encoding of Windows.
    let signs: i64 = [0x85, 0x91, 0x92, 0x93, 0x94, 0x96, 0x97, 0xa0, 0xa7, 0xa9, 0xab, 0xae, 0xb0, 0xb7, 0xbb].iter().map(|byte| counts[*byte]).sum();
    if mixed * 2 > letters || signs == high {
        return Some(WINDOWS_1252);
    }
    let worth = |encoding: &'static Encoding| (0x80..=0xff_u8).map(|byte| counts[usize::from(byte)] * value(encoding, byte)).sum::<i64>();
    let found = [WINDOWS_1251, KOI8_R, IBM866].map(|encoding| (worth(encoding), encoding));
    let (worth, encoding) = found.into_iter().rev().max_by_key(|(worth, _)| *worth)?;
    (worth > high * LEAST).then_some(encoding)
}

/// What a byte is worth if the text is written so.
fn value(encoding: &'static Encoding, byte: u8) -> i64 {
    let one = [byte];
    let (text, _) = encoding.decode_without_bom_handling(&one);
    match text.chars().next().unwrap_or('\0') {
        c @ '\u{430}'..='\u{44f}' => OFTEN[c as usize - 0x430],
        // Capitals are rare, but a page may have nothing else.
        c @ '\u{410}'..='\u{42f}' => OFTEN[c as usize - 0x410] * 17 / 20,
        // The seldom written "yo", and letters of the neighbours.
        '\u{400}'..='\u{45f}' | '\u{490}' | '\u{491}' => 5,
        '\u{ab}' | '\u{bb}' | '\u{a0}' | '\u{ad}' | '\u{a7}' | '\u{b0}' | '\u{b7}' | '\u{2010}'..='\u{2026}' | '\u{2116}' => SIGN,
        _ => STRANGE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prose with talk, names, numbers, signs and a foreign word: 260 letters.
    const STORY: &str = "Лодка пришла к вечеру. «Вы опоздали, — сказал смотритель, — маяк уже горит».\n\nОн поставил на стол чайник, \
        две кружки и ещё одну, для брата; брат жил в Архангельске с 1904 года. За окном шумело море, и никто не говорил ни слова. \
        Потом Анна открыла журнал: «Ветер северный, 7 баллов… Видимость плохая». Подпись была короткой — Lars.\n";

    fn written(encoding: &'static Encoding, text: &str) -> Vec<u8> {
        // 866 has neither these quotation marks nor the long dash: people typed others.
        let text = if encoding == IBM866 || encoding == KOI8_R {
            text.replace(['«', '»'], "\"").replace('—', "-").replace('…', "...")
        } else {
            text.to_owned()
        };
        let (bytes, _, lost) = encoding.encode(&text);
        assert!(!lost, "{}", encoding.name());
        bytes.into_owned()
    }

    fn utf16(text: &str, little: bool, mark: bool) -> Vec<u8> {
        let units = mark.then_some(0xfeff).into_iter().chain(text.encode_utf16());
        units.flat_map(|unit| if little { unit.to_le_bytes() } else { unit.to_be_bytes() }).collect()
    }

    #[test]
    fn russian_letters_are_recognised_without_a_word_about_them() {
        for encoding in [WINDOWS_1251, KOI8_R, IBM866] {
            let bytes = written(encoding, STORY);
            assert_eq!(guess(&bytes).map(Encoding::name), Some(encoding.name()));
            let text = plain(&bytes).unwrap();
            assert!(text.contains("смотритель") && text.contains("Архангельске") && text.contains("ещё одну"), "{}: {text}", encoding.name());
            // Two or three sentences are enough, and so is one line of a talk.
            for part in ["Лодка пришла к вечеру, и никто не говорил ни слова.", "Он поставил на стол чайник и две кружки.", "Потом Анна открыла журнал."] {
                assert_eq!(plain(&written(encoding, part)).unwrap(), part, "{}", encoding.name());
            }
        }
        assert_eq!(plain(&written(WINDOWS_1251, STORY)).unwrap(), STORY);
        // A neighbour of the Russian language.
        let other = "Човен прийшов увечері. Ніхто не казав ані слова, і тільки їхній старий їжак шукав щось під ґанком.";
        assert_eq!(plain(&written(WINDOWS_1251, other)).unwrap(), other);
    }

    #[test]
    fn wide_letters_are_recognised_with_and_without_a_mark() {
        for text in [STORY, "Only Latin letters here, and a dash \u{2014} or two.", "Да.\r\n"] {
            for (little, mark) in [(true, true), (true, false), (false, true), (false, false)] {
                assert_eq!(plain(&utf16(text, little, mark)).unwrap(), text, "little: {little}, mark: {mark}");
            }
        }
    }

    #[test]
    fn what_is_utf8_stays_as_it_lies_there() {
        for text in [STORY, "", "ASCII only", "\u{feff}С пометкой в начале", "Ёж\u{0}ик"] {
            assert_eq!(plain(text.as_bytes()).unwrap(), text);
            assert_eq!(xml(text.as_bytes()).unwrap(), text);
        }
        // Whatever it says about itself.
        let wrong = "<?xml version=\"1.0\" encoding=\"windows-1251\"?><a>Буквы</a>";
        assert_eq!(xml(wrong.as_bytes()).unwrap(), wrong);
        // A letter was cut in half somewhere: the rest is as good as it was.
        let mut cut = STORY.as_bytes().to_vec();
        cut.remove(201);
        let text = plain(&cut).unwrap();
        assert!(text.matches('\u{fffd}').count() == 1 && text.contains("Видимость плохая"), "{text}");
    }

    #[test]
    fn an_xml_says_how_it_is_written() {
        // So short that nobody could guess it.
        for (label, encoding) in [("windows-1251", WINDOWS_1251), ("KOI8-R", KOI8_R), ("cp866", IBM866), ("windows-1252", WINDOWS_1252)] {
            let word = if encoding == WINDOWS_1252 { "é" } else { "ЩЪ" };
            for quote in ['"', '\''] {
                let text = format!("<?xml version='1.0' encoding = {quote}{label}{quote} standalone='yes'?>\n<a>{word}</a>");
                assert_eq!(xml(&encoding.encode(&text).0).unwrap(), text);
            }
        }
        let page = "<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=windows-1251\"/></head><body>ЩЪ</body></html>";
        assert_eq!(xml(&WINDOWS_1251.encode(page).0).unwrap(), page);
        // It says something else than is true, or nothing that is known.
        for label in ["utf-8", "UTF-16", "none"] {
            let text = format!("<?xml version=\"1.0\" encoding=\"{label}\"?>\n<a>{STORY}</a>");
            assert_eq!(xml(&WINDOWS_1251.encode(&text).0).unwrap(), text, "{label}");
        }
        assert_eq!(xml(&utf16("<?xml version=\"1.0\" encoding=\"UTF-16\"?><a>Да</a>", true, true)).unwrap().chars().next(), Some('<'));
    }

    #[test]
    fn latin_letters_with_accents_are_no_russian_ones() {
        for text in ["Le garçon a mangé une crêpe à la fenêtre, où il était déjà allé l’été dernier.", "“Wait” — he said… it’s late.", "Größe, Übermut, Straße."] {
            assert_eq!(plain(&WINDOWS_1252.encode(text).0).unwrap(), text);
        }
    }

    #[test]
    fn what_is_no_text_is_refused() {
        let noise: Vec<u8> = (0..4000_u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        assert!(plain(&noise).is_err());
        assert!(plain(b"PK\x03\x04\x14\x00\x00\x00\x08\x00\xff\xfe\xfd\xfc\xfb\xfa").is_err());
        // Letters, but of nobody this reader knows.
        let strange: Vec<u8> = (0..900).map(|n| 0x81 + (n * 37 % 120) as u8).collect();
        assert!(plain(&strange).is_err());
    }
}
