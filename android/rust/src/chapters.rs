//! The chapters of a book as its reader knows them. The core counts in files, and in most books every chapter is one. But the maker of a book
//! may have cut a long chapter into several, in FB2 every scene and every note is one for itself, and the contents name only the first of them.
//! What they do not name goes on with the chapter before it, here as in the program for Windows.
use orbit_core::{books::TocEntry, shelf::Entry};
use std::ops::Range;

/// What stands before the first chapter that the contents name: a title page, a page of the publisher.
const FRONT: &str = "Начало";
/// With more characters than this it is worth a line of its own in the contents.
const WORTH: usize = 1500;
/// The name of a part stands over its chapters when not much more than itself is to be read before them, a motto at most: so many characters.
const MOTTO: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq)]
enum File {
    /// A line of the contents leads into it.
    Named,
    /// None does, but then more than half of the book would be without a way through it: it is a chapter all the same.
    Alone,
    /// It belongs to the chapter before it.
    GoesOn,
    /// There is none before it.
    Front,
}

/// A line of the contents.
#[derive(Clone, Debug, PartialEq)]
pub struct Line<'a> {
    pub title: &'a str,
    pub file: usize,
    pub offset: usize,
    /// How deep it lies in the contents: 0 for a part, 1 for a chapter in it.
    pub level: u8,
    /// It only stands over the lines after it, "Part one": nothing but its own name is to be read there.
    pub over: bool,
    /// Which chapter it is, counted from 1; 0 for what is none: a name over others, and what stands before the first chapter.
    pub number: u32,
    /// The contents of the book have it.
    written: bool,
}

pub struct Chapters<'a> {
    files: Vec<File>,
    /// The contents, in the order of the text.
    pub lines: Vec<Line<'a>>,
    /// For every file the name of the chapter it belongs to, and which one that is; 0 where it is none that is counted.
    pub titles: Vec<&'a str>,
    pub numbers: Vec<u32>,
}

/// The lines of the contents that lead into the text, without those that only stand for a file.
fn named(entry: &Entry) -> impl Iterator<Item = &TocEntry> {
    entry.toc.iter().filter(|line| !line.made && line.chapter < entry.chapters.len() && !line.title.trim().is_empty())
}

fn has_letters(title: &str) -> bool {
    title.contains(char::is_alphabetic)
}

/// Only a number, or "Chapter 5" and "Part 6" without a name.
fn is_bare(title: &str) -> bool {
    let words: Vec<&str> = title.split_whitespace().collect();
    let number = words.last().map_or("", |word| word.trim_end_matches(['.', ':']));
    words.len() < 3 && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
}

/// Whether two titles are the same, or one tells more than the other: "Chapter 1" and "Chapter 1. The sea".
fn alike(a: &str, b: &str) -> bool {
    let core = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let (a, b) = (core(a), core(b));
    !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a))
}

/// What a file is called into which the contents lead: `own` are its lines. The title that is printed there may tell more than the contents, or
/// it is only a number; and where one file holds several chapters the first of them gives the name.
fn name<'a>(title: &'a str, own: &[Line<'a>]) -> &'a str {
    let Some(line) = own.iter().find(|line| line.number > 0).or(own.last()) else { return title };
    let itself = line.offset == 0 && (own.iter().filter(|line| line.written).count() == 1 || alike(title, line.title));
    if itself && (is_bare(line.title) || !is_bare(title)) { title } else { line.title }
}

impl<'a> Chapters<'a> {
    pub fn of(entry: &'a Entry) -> Self {
        let starts = entry.starts();
        let all = starts.last().copied().unwrap_or(0);
        let line = |title: &'a str, file, offset, level, written| Line { title, file, offset, level, over: false, number: 0, written };
        let mut lines: Vec<Line> = named(entry).map(|one| line(&one.title, one.chapter, one.offset, one.level, true)).collect();
        // Those at the same place stay as they are: the name of a part stands before its first chapter.
        lines.sort_by_key(|line| (line.file, line.offset));
        let mut files = vec![File::GoesOn; entry.chapters.len()];
        lines.iter().for_each(|line| files[line.file] = File::Named);
        let bare = lines.is_empty();
        let mut at = 0;
        while at < files.len() {
            let end = (at..files.len()).find(|&next| files[next] != files[at]).unwrap_or(files.len());
            if files[at] == File::GoesOn {
                let alone = bare || (starts[end] - starts[at]) * 2 > all;
                files[at..end].fill(if alone { File::Alone } else if at == 0 { File::Front } else { File::GoesOn });
                if alone {
                    // As deep as the deeper one of its neighbours: otherwise the last of them would stand over the line after it.
                    let after = lines.partition_point(|line| line.file < at);
                    let near = [after.checked_sub(1), Some(after)].into_iter().flatten().filter_map(|n| lines.get(n));
                    let level = near.map(|line| line.level).max().unwrap_or(0);
                    let own = (at..end).map(|file| line(&entry.chapters[file].title, file, 0, level, bare)).collect::<Vec<_>>();
                    lines.splice(after..after, own);
                }
            }
            at = end;
        }
        let place = |line: &Line| starts[line.file] + line.offset;
        for n in 1..lines.len() {
            let (before, after) = (&lines[n - 1], &lines[n]);
            let room = place(after).saturating_sub(place(before));
            let over = room == 0 || after.level > before.level && room <= before.title.chars().count() + MOTTO;
            lines[n - 1].over = over;
        }
        let mut count = 0;
        for line in lines.iter_mut().filter(|line| !line.over) {
            count += 1;
            line.number = count;
        }
        if let Some(first) = lines.first().filter(|first| place(first) > WORTH) {
            lines.insert(0, line(FRONT, 0, 0, first.level, false));
        }
        let (mut titles, mut numbers) = (Vec::with_capacity(files.len()), Vec::with_capacity(files.len()));
        let mut rest = &lines[..];
        for (at, (file, kind)) in entry.chapters.iter().zip(&files).enumerate() {
            let (own, after) = rest.split_at(rest.partition_point(|line| line.file <= at));
            rest = after;
            titles.push(match kind {
                // A plain text with all its chapters: the first of them is not where the reader is.
                File::Named if files.len() == 1 && own.len() > 1 => &file.title,
                File::Named => name(&file.title, own),
                File::Alone => &file.title,
                File::GoesOn => titles[at - 1],
                File::Front => FRONT,
            });
            numbers.push(match kind {
                File::GoesOn => numbers[at - 1],
                _ => own.iter().map(|line| line.number).find(|number| *number > 0).unwrap_or(0),
            });
        }
        Self { files, lines, titles, numbers }
    }

    /// Whether a chapter begins with this file, as the contents have it.
    pub fn begins(&self, file: usize) -> bool {
        file == 0 || matches!(self.files.get(file), Some(File::Named | File::Alone))
    }

    /// Whether the first words of a file may be the title of a chapter. Where the contents lead only into its middle they are the end of the
    /// chapter before. Notes are called "1" and "2", and stand under one line of the contents.
    pub fn opens(&self, file: usize, title: &str) -> bool {
        self.files.len() < 2 || !has_letters(title) || self.lines.iter().any(|line| (line.file, line.offset, line.written) == (file, 0, true))
    }

    /// The name of the line of the contents that a place lies under.
    pub fn title_at(&self, file: usize, offset: usize) -> String {
        let before = self.lines.partition_point(|line| (line.file, line.offset) <= (file, offset));
        let line = before.checked_sub(1).map(|at| self.lines[at].title);
        line.or(self.titles.get(file).copied()).unwrap_or_default().to_owned()
    }

    /// The files of every chapter.
    pub fn ranges(&self) -> Vec<Range<usize>> {
        let starts: Vec<usize> = (0..self.files.len()).filter(|&file| self.begins(file)).collect();
        let ends = starts.iter().skip(1).copied().chain([self.files.len()]);
        starts.iter().zip(ends).map(|(from, to)| *from..to).collect()
    }

    /// How many chapters there are, each with a file of its own to begin with.
    pub fn count(&self) -> usize {
        (0..self.files.len()).filter(|&file| self.begins(file) && self.numbers[file] > 0).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::shelf::ChapterEntry;

    /// A book of files, each with its title and its length, and with the contents: title, file, offset, level, whether nobody has written the line.
    fn book(files: &[(&str, usize)], toc: &[(&str, usize, usize, u8, bool)]) -> Entry {
        let chapters = files.iter().map(|&(title, length)| ChapterEntry { title: title.into(), length }).collect();
        let line = |&(title, chapter, offset, level, made): &(&str, usize, usize, u8, bool)| TocEntry { title: title.into(), chapter, offset, level, made };
        Entry {
            id: "a".into(),
            title: "Маяк".into(),
            author: String::new(),
            format: "EPUB".into(),
            description: String::new(),
            filename: None,
            size: 0,
            parser: 4,
            text_revision: String::new(),
            chapters,
            toc: toc.iter().map(line).collect(),
            moon_chapters: Vec::new(),
            dropbox_hash: None,
            cover: None,
            added_at: 0,
            meta: None,
            edits: Default::default(),
            hidden: false,
            original: None,
            missing: 0,
        }
    }

    /// Title, file, offset, level, number; the names over others have a sign.
    fn told(chapters: &Chapters) -> Vec<String> {
        let sign = |line: &Line| if line.over { "over " } else { "" };
        chapters.lines.iter().map(|line| format!("{}{} {}:{} {} n{}", sign(line), line.title, line.file, line.offset, line.level, line.number)).collect()
    }

    #[test]
    fn a_book_with_a_line_for_every_file_stays_as_it_is() {
        let toc = [("Пролог", 0, 0, 0, false), ("Часть 1", 1, 0, 0, false), ("Глава 1", 1, 9, 1, false), ("Глава 2", 2, 0, 1, false)];
        let book = book(&[("Пролог", 4000), ("Глава 1", 9000), ("Глава 2", 8000)], &toc);
        let chapters = Chapters::of(&book);
        assert_eq!(told(&chapters), ["Пролог 0:0 0 n1", "over Часть 1 1:0 0 n0", "Глава 1 1:9 1 n2", "Глава 2 2:0 1 n3"]);
        assert_eq!((chapters.titles.join("|").as_str(), chapters.count()), ("Пролог|Глава 1|Глава 2", 3));
        assert_eq!((chapters.ranges(), &chapters.numbers[..]), (vec![0..1, 1..2, 2..3], &[1, 2, 3][..]));
        assert!((0..3).all(|file| chapters.begins(file) && chapters.opens(file, "Глава")));
        assert_eq!([chapters.title_at(1, 8), chapters.title_at(1, 9)], ["Часть 1", "Глава 1"]);
    }

    #[test]
    fn a_chapter_that_was_cut_is_one() {
        // A title page, a chapter in three files, and the end of the next one in the file of the last.
        let files = [("Маяк", 90), ("Лёд", 9000), ("Маяк", 9000), ("Маяк", 3000), ("Паром", 7000), ("Соль", 8000)];
        let toc = [
            ("Маяк", 0, 0, 0, true), ("Лёд", 1, 0, 0, false), ("Маяк", 2, 0, 0, true), ("Маяк", 3, 0, 0, true),
            ("Паром", 4, 0, 0, false), ("Соль", 5, 200, 0, false),
        ];
        let book = book(&files, &toc);
        let chapters = Chapters::of(&book);
        assert_eq!(told(&chapters), ["Лёд 1:0 0 n1", "Паром 4:0 0 n2", "Соль 5:200 0 n3"]);
        assert_eq!(chapters.titles, ["Начало", "Лёд", "Лёд", "Лёд", "Паром", "Соль"]);
        // The title page is none of the chapters: strip and contents count alike.
        assert_eq!((chapters.ranges(), &chapters.numbers[..], chapters.count()), (vec![0..1, 1..4, 4..5, 5..6], &[0, 1, 1, 1, 2, 3][..], 3));
        // Nobody has written the titles of the others, and the last file begins with the end of a chapter.
        assert_eq!((0..6).filter(|&file| chapters.opens(file, "Маяк")).collect::<Vec<_>>(), [1, 4]);
        assert_eq!([chapters.title_at(0, 5), chapters.title_at(3, 299), chapters.title_at(5, 100), chapters.title_at(5, 200)], ["Начало", "Лёд", "Паром", "Соль"]);
    }

    #[test]
    fn what_the_contents_forget_keeps_a_way_through_it() {
        // They name only the cover and what follows the story: more than half of the book lies between.
        let files = [("Роман", 10), ("Пролог", 300), ("Раз", 5000), ("Роман", 5000), ("Три", 5000), ("Эпилог", 3000)];
        let toc = [("Роман", 0, 0, 0, false), ("Пролог", 1, 0, 1, false), ("Раз", 2, 0, 1, true), ("Роман", 3, 0, 1, true), ("Эпилог", 5, 0, 1, false)];
        let long = book(&files, &toc);
        let forgotten = Chapters::of(&long);
        // The last of them is no part with the epilogue in it.
        assert_eq!(told(&forgotten), ["over Роман 0:0 0 n0", "Пролог 1:0 1 n1", "Раз 2:0 1 n2", "Роман 3:0 1 n3", "Три 4:0 1 n4", "Эпилог 5:0 1 n5"]);
        assert_eq!((forgotten.ranges().len(), &forgotten.numbers[..]), (6, &[0, 1, 2, 3, 4, 5][..]));
        // A title that nobody has written is none, also when the text begins with the same word.
        assert_eq!((0..6).filter(|&file| forgotten.opens(file, "Роман")).collect::<Vec<_>>(), [0, 1, 5]);
        // Without contents every file is a chapter with the title it has.
        let bare = book(&files, &[]);
        let bare = Chapters::of(&bare);
        assert_eq!((bare.lines.len(), bare.ranges().len(), bare.titles[4], bare.count()), (6, 6, "Три", 6));
        assert!(bare.opens(4, "Три"));
    }

    #[test]
    fn long_words_before_the_first_chapter_have_a_line() {
        let files = [("a", 900), ("b", 700), ("Глава 1", 9000)];
        let long = book(&files, &[("Глава 1", 2, 0, 1, false)]);
        let chapters = Chapters::of(&long);
        assert_eq!(told(&chapters), ["Начало 0:0 1 n0", "Глава 1 2:0 1 n1"]);
        assert_eq!((chapters.ranges(), chapters.titles[1], chapters.count()), (vec![0..2, 2..3], "Начало", 1));
        assert!(!chapters.opens(0, "a") && chapters.title_at(1, 3) == "Начало");
        // The same in a single file, a plain text with a foreword.
        let plain = book(&[("Текст книги", 90_000)], &[("Глава 1", 0, 9000, 0, false), ("Глава 2", 0, 40_000, 0, false)]);
        let plain = Chapters::of(&plain);
        assert_eq!(told(&plain), ["Начало 0:0 0 n0", "Глава 1 0:9000 0 n1", "Глава 2 0:40000 0 n2"]);
        assert_eq!((plain.count(), plain.titles[0], plain.title_at(0, 300).as_str()), (1, "Текст книги", "Начало"));
        // Lines that lead nowhere are none, and neither is a book without a file.
        let nowhere = book(&files[2..], &[("Глава 7", 6, 0, 0, false), (" ", 0, 0, 0, false)]);
        assert_eq!(told(&Chapters::of(&nowhere)), ["Глава 1 0:0 0 n1"]);
        let empty = book(&[], &[]);
        assert_eq!((Chapters::of(&empty).count(), Chapters::of(&empty).ranges().len(), Chapters::of(&empty).title_at(3, 4).as_str()), (0, 0, ""));
    }

    #[test]
    fn a_chapter_has_the_name_that_tells_more() {
        let name = |title: &str, toc: &[(&str, usize, usize, u8, bool)]| Chapters::of(&book(&[(title, 9000)], toc)).titles[0].to_owned();
        // Printed in the chapter with its name, and only with its number.
        assert_eq!(name("Глава 5. Соль", &[("Глава 5", 0, 0, 0, false)]), "Глава 5. Соль");
        assert_eq!(name("Глава 5", &[("Глава 5. Соль", 0, 0, 0, false)]), "Глава 5. Соль");
        assert_eq!(name("5", &[("5", 0, 0, 0, false)]), "5");
        // The first note, and the part that is printed over the first chapter in it.
        assert_eq!(name("1", &[("Примечания", 0, 0, 0, false)]), "Примечания");
        assert_eq!(name("Примечание 1", &[("Примечания", 0, 0, 0, false)]), "Примечания");
        let two = |title: &str, toc: &[(&str, usize, usize, u8, bool)]| Chapters::of(&book(&[(title, 9000), ("Соль", 9000)], &[toc, &[("Соль", 1, 0, 0, false)]].concat())).titles[0].to_owned();
        assert_eq!(two("Часть первая", &[("Часть первая", 0, 0, 0, false), ("Глава 1", 0, 14, 1, false)]), "Глава 1");
        // Several chapters in one file: the first of them.
        assert_eq!(two("Маяк", &[("Лёд", 0, 0, 0, false), ("Паром", 0, 3000, 0, false)]), "Лёд");
    }

    #[test]
    fn a_part_stands_over_its_chapters() {
        // On a page of its own, with a motto or without one; a chapter with sections in it is one all the same.
        let files = [("Часть первая", 12), ("Лёд", 5000), ("Часть вторая", 300), ("Паром", 5000), ("Соль", 7000), ("Море", 4000)];
        let toc = [("Часть первая", 0, 0, 0, false), ("Лёд", 1, 0, 1, false), ("Часть вторая", 2, 0, 0, false), ("Паром", 3, 0, 1, false), ("Соль", 4, 0, 0, false), ("Море", 5, 0, 1, false)];
        let parts = book(&files, &toc);
        let chapters = Chapters::of(&parts);
        assert_eq!(chapters.lines.iter().filter(|line| line.over).map(|line| line.title).collect::<Vec<_>>(), ["Часть первая", "Часть вторая"]);
        assert_eq!((&chapters.numbers[..], chapters.count()), (&[0, 1, 0, 2, 3, 4][..], 4));
    }
}
