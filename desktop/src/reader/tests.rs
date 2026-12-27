//! The reader as a whole, with the real letters of Windows but without a window.
use super::{paint::Area, tests_support::*, *};
use crate::samples::{self, check};
// `gpui::*` has a `test` of its own that calls itself for ever.
use std::prelude::v1::test;

/// A reader of these chapters and what it tells its library.
fn run(chapters: Vec<StoredChapter>, test: impl AsyncFnOnce(Entity<Reader>, Rc<Shelf>, &mut AsyncApp) -> Result<(), String> + 'static) {
    samples::headless(async move |cx| {
        let shelf = Shelf::new(chapters);
        let reader = cx.update(|cx| cx.new(|_| Reader::new(shelf.clone(), None, None)));
        test(reader, shelf, cx).await
    });
}

fn style(size: f32, width: f32, height: f32, columns: usize) -> PageStyle {
    PageStyle { columns, turn: 0., ..PageStyle::new("Georgia", size, size * 1.7, width, height, black()) }
}

/// Waits until nothing is on its way any more.
async fn settled(reader: &Entity<Reader>, cx: &mut AsyncApp) -> Result<(), String> {
    for _ in 0..600 {
        if cx.update(|cx| reader.read_with(cx, |r, _| r.wanted.is_none() && r.busy.is_empty() && r.seen.is_some())) {
            return Ok(());
        }
        cx.background_executor().timer(Duration::from_millis(5)).await;
    }
    Err("the text does not come".into())
}

fn seen(reader: &Entity<Reader>, cx: &mut AsyncApp) -> (usize, Range<usize>) {
    cx.update(|cx| reader.read_with(cx, |r, _| r.spread().map_or((0, 0..0), |s| (s.chapter, s.chars()))))
}

/// How long whole books take to be set with the letters of the program, and to be counted: ORBIT_SHELF names a copy of a library.
/// Nothing of the books is printed but their numbers.
#[test]
#[ignore]
fn how_long_the_setting_takes() {
    struct Files(PathBuf);
    impl Store for Files {
        fn chapter(&self, index: usize) -> Result<StoredChapter, String> {
            let bytes = std::fs::read(self.0.join(format!("c{index}.json"))).map_err(|error| error.to_string())?;
            serde_json::from_slice(&bytes).map_err(|error| error.to_string())
        }
        fn picture(&self, file: &str) -> Result<Vec<u8>, String> {
            std::fs::read(self.0.join("img").join(file)).map_err(|error| error.to_string())
        }
    }
    let Ok(shelf) = std::env::var("ORBIT_SHELF") else { return };
    // The program of the other tests has no real letters. This one has, and opens no window either.
    let measure = async move |cx: &mut AsyncApp| {
        cx.update(|cx| crate::ui::fonts::load(false, cx));
        let system = cx.update(|cx| cx.text_system().clone());
        for (n, folder) in std::fs::read_dir(PathBuf::from(shelf).join("books")).unwrap().flatten().enumerate() {
            let chapters = (0..).take_while(|k| folder.path().join(format!("c{k}.json")).is_file()).count();
            let texts = Texts::new(Arc::new(Files(folder.path())), chapters, Arc::new([]));
            let letters: usize = (0..chapters).map(|k| texts.chapter(k).text.chars().count()).sum();
            for family in ["Spectral", "Literata"] {
                let layout = PageStyle::new(family, 19., 33., 500., 594., black()).layout();
                let time = |work: &dyn Fn(usize, &shape::Gpui) -> usize| {
                    let shaper = shape::Gpui::new(system.clone());
                    let begun = Instant::now();
                    let pages: usize = (0..chapters).map(|k| work(k, &shaper)).sum();
                    (begun.elapsed().as_secs_f32() * 1000., pages)
                };
                let set =
                    |k: usize, shaper: &shape::Gpui| set::set(&texts.chapter(k), k, &layout, 165., shaper, &|| true).unwrap().sheets.len();
                let count = |k: usize, shaper: &shape::Gpui| set::count(&texts.chapter(k), &layout, 165., shaper, &|| true).unwrap();
                let best =
                    |work: &dyn Fn(usize, &shape::Gpui) -> usize| (0..7).map(|_| time(work)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                let ((whole, pages), (only, _)) = (best(&set), best(&count));
                println!(
                    "book {n}: {chapters} chapters, {letters} letters, {pages} pages, {family}: set in {whole:.0} ms, counted in {only:.0} ms"
                );
            }
        }
        cx.update(|cx| cx.quit());
    };
    gpui_platform::application().run(move |cx| cx.spawn(async move |cx| measure(cx).await).detach());
}

#[test]
fn from_the_first_page_to_the_last_and_back() {
    run(story(&[30, 1, 0, 12]), async |reader, shelf, cx| {
        for columns in [2, 1] {
            cx.update(|cx| {
                reader.update(cx, |r, cx| {
                    r.set_style(style(19., 500., 594., columns), cx);
                    r.open(0, Some(Place::default()), cx);
                    r.go((0, 0), cx);
                })
            });
            settled(&reader, cx).await?;
            check!(!cx.update(|cx| reader.update(cx, |r, cx| r.prev(cx))), "there is a page before the first one");
            let mut spreads = vec![seen(&reader, cx)];
            loop {
                settled(&reader, cx).await?;
                if !cx.update(|cx| reader.update(cx, |r, cx| r.next(cx))) {
                    break;
                }
                settled(&reader, cx).await?;
                spreads.push(seen(&reader, cx));
                check!(spreads.len() < 500, "the book does not end");
            }
            // All characters of all chapters, each on one spread, in order.
            let mut at = (0, 0);
            for (chapter, chars) in &spreads {
                if *chapter != at.0 {
                    check!(at.1 == shelf.length(at.0) && *chapter == at.0 + 1, "chapter {} ends at {}", at.0, at.1);
                    at = (*chapter, 0);
                }
                check!(chars.start == at.1, "a gap before {chapter} {chars:?}");
                at.1 = chars.end;
            }
            check!(at == (3, shelf.length(3)), "the last page ends at {at:?}");
            // The book is finished, the last page stays; and the way back is the same.
            check!(shelf.is_read(), "the book is not finished");
            check!(!cx.update(|cx| reader.update(cx, |r, cx| r.next(cx))), "there is a page after the last one");
            check!(Some(&seen(&reader, cx)) == spreads.last(), "the last page went away");
            for before in spreads.iter().rev().skip(1) {
                check!(cx.update(|cx| reader.update(cx, |r, cx| r.prev(cx))), "no way back from {:?}", seen(&reader, cx));
                settled(&reader, cx).await?;
                check!(seen(&reader, cx) == *before, "{:?} instead of {before:?}", seen(&reader, cx));
            }
        }
        Ok(())
    });
}

/// The story ends before its notes, for a key and for a hand that pulls the page; and from there on the notes can be read.
#[test]
fn a_story_ends_before_its_notes() {
    let mut chapters = story(&[6, 40, 9]);
    chapters[2].title = crate::samples::rows::<String>("reader.behind")[0].clone();
    run(chapters, async |reader, shelf, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, Some(Place::default()), cx);
                r.go((1, shelf.length(1) - 1), cx);
            })
        });
        settled(&reader, cx).await?;
        let last = seen(&reader, cx);
        check!(last.0 == 1 && last.1.end == shelf.length(1) && !shelf.is_read(), "{last:?}");
        // The hand sees no page of the notes come in, and a short pull means nothing.
        for (by, read) in [(-0.1, false), (-0.5, true)] {
            cx.update(|cx| reader.update(cx, |r, cx| r.pull(by, cx)));
            check!(cx.update(|cx| reader.read(cx).pull.is_none()), "the notes come in with {by}");
            cx.update(|cx| reader.update(cx, |r, cx| r.let_go(cx)));
            settled(&reader, cx).await?;
            check!(shelf.is_read() == read && seen(&reader, cx) == last, "{by}: {:?}", seen(&reader, cx));
        }
        cx.update(|cx| reader.update(cx, |r, cx| r.go((1, 0), cx)));
        settled(&reader, cx).await?;
        check!(!shelf.is_read(), "still at the end");
        cx.update(|cx| reader.update(cx, |r, cx| r.go((1, shelf.length(1) - 1), cx)));
        settled(&reader, cx).await?;
        check!(!cx.update(|cx| reader.update(cx, |r, cx| r.next(cx))) && shelf.is_read(), "the key goes past the end");
        check!(cx.update(|cx| reader.read(cx).behind()).is_some(), "nobody knows of the notes");
        cx.update(|cx| reader.update(cx, |r, cx| r.go_behind(cx)));
        settled(&reader, cx).await?;
        check!(seen(&reader, cx).0 == 2 && seen(&reader, cx).1.start == 0, "{:?}", seen(&reader, cx));
        // Whoever is there already is not sent there again.
        check!(cx.update(|cx| reader.read(cx).behind()).is_none(), "the notes lead to the notes");
        // Read to the end from the last page of the story: that page stays in other letters, and is there when the book is opened again.
        cx.update(|cx| reader.update(cx, |r, cx| r.go((1, shelf.length(1) - 1), cx)));
        settled(&reader, cx).await?;
        cx.update(|cx| reader.update(cx, |r, cx| r.next(cx)));
        cx.update(|cx| reader.update(cx, |r, cx| r.set_style(style(26., 500., 594., 2), cx)));
        settled(&reader, cx).await?;
        let larger = seen(&reader, cx);
        check!(larger.0 == 1 && larger.1.end == shelf.length(1) && larger != last && shelf.is_read(), "{larger:?}");
        shelf.left.set(Place { chapter: 2, offset: shelf.length(2) });
        cx.update(|cx| reader.update(cx, |r, cx| r.reopen(0, cx)));
        settled(&reader, cx).await?;
        check!(seen(&reader, cx) == larger && shelf.is_read(), "opened at {:?}", seen(&reader, cx));
        // From the last page of the notes it is that page.
        cx.update(|cx| reader.update(cx, |r, cx| r.go((2, shelf.length(2) - 1), cx)));
        settled(&reader, cx).await?;
        check!(!cx.update(|cx| reader.update(cx, |r, cx| r.next(cx))) && shelf.is_read(), "the notes do not end");
        cx.update(|cx| reader.update(cx, |r, cx| r.set_style(style(19., 500., 594., 2), cx)));
        settled(&reader, cx).await?;
        check!(seen(&reader, cx).0 == 2 && seen(&reader, cx).1.end == shelf.length(2), "{:?}", seen(&reader, cx));
        Ok(())
    });
}

#[test]
fn a_place_survives_every_change_of_the_page() {
    run(story(&[8, 40, 8]), async |reader, _, cx| {
        let first = style(19., 500., 594., 2);
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(first.clone(), cx);
                r.open(0, None, cx);
                r.go((1, 3333), cx);
            })
        });
        settled(&reader, cx).await?;
        let there = seen(&reader, cx);
        check!(there.0 == 1 && there.1.contains(&3333), "{there:?}");
        for (size, width, height, columns) in [
            (24., 500., 594., 2),
            (19., 300., 594., 2),
            (15., 900., 700., 1),
            (30., 260., 300., 2),
            (19., 500., 300., 1),
            (12., 700., 900., 2),
        ] {
            cx.update(|cx| reader.update(cx, |r, cx| r.set_style(style(size, width, height, columns), cx)));
            settled(&reader, cx).await?;
            let (chapter, chars) = seen(&reader, cx);
            check!(chapter == 1 && chars.contains(&3333), "size {size}, {width} x {height}: {chapter} {chars:?}");
            let left = cx.update(|cx| reader.read_with(cx, |r, _| r.left()));
            check!(left.place == Place { chapter: 1, offset: 3333 }, "the place became {:?}", left.place);
        }
        cx.update(|cx| reader.update(cx, |r, cx| r.set_style(first, cx)));
        settled(&reader, cx).await?;
        check!(seen(&reader, cx) == there, "the first page is another one now");
        Ok(())
    });
}

#[test]
fn a_plain_text_has_its_headings_for_contents() {
    let paragraph = samples::prose()[0];
    let titles = ["One", "Two", "Three"];
    let text = titles.map(|title| format!("{title}\n\n{}", vec![paragraph; 25].join("\n\n"))).join("\n\n");
    let chapter = StoredChapter { text, typed: true, ..Default::default() };
    run(vec![chapter], async move |reader, shelf, cx| {
        let text = shelf.chapters.borrow()[0].text.clone();
        let at = titles.map(|title| text[..text.find(title).unwrap()].chars().count());
        let entry = |(title, offset): (&str, usize)| orbit_core::books::TocEntry { title: title.into(), offset, ..Default::default() };
        *shelf.toc.borrow_mut() = titles.into_iter().zip(at).map(entry).collect();
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, Some((0, at[1] + 700).into()), cx);
            })
        });
        settled(&reader, cx).await?;
        let rows = cx.update(|cx| reader.read_with(cx, |r, _| r.contents()));
        let told: Vec<_> = rows.iter().map(|row| (row.heading.name.to_string(), row.place.offset)).collect();
        check!(told == [("One".to_owned(), at[0]), ("Two".to_owned(), at[1]), ("Three".to_owned(), at[2])], "{told:?}");
        check!(rows.iter().map(|row| row.words).sum::<usize>() == shelf.words(), "{rows:?}");
        check!(rows[0].read == 1. && rows[1].read > 0. && rows[1].read < 1. && rows[2].read == 0., "{rows:?}");
        // The keys for chapters go from heading to heading, back from the middle of a part to its own.
        let go = async |forward: bool, cx: &mut AsyncApp| {
            cx.update(|cx| reader.update(cx, |r, cx| r.go_chapter(forward, cx)));
            settled(&reader, cx).await.map(|()| seen(&reader, cx).1)
        };
        for (forward, part) in [(true, 2), (true, 2), (false, 1), (false, 0), (false, 0), (true, 1)] {
            let chars = go(forward, cx).await?;
            check!(chars.contains(&at[part]), "{forward}: {chars:?} without {}", at[part]);
        }
        Ok(())
    });
}

#[test]
fn the_footer_counts_the_open_chapter_and_keeps_physical_page_numbers() {
    run(story(&[25, 30, 18]), async |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, Some((1, 0).into()), cx);
            })
        });
        settled(&reader, cx).await?;
        let (footer, fixed, left, count) = cx.update(|cx| {
            reader.read_with(cx, |r, _| {
                (r.footer(false).unwrap(), r.footer(true).unwrap(), r.left(), r.seen.as_ref().unwrap().set.sheets.len())
            })
        });
        check!(left.page > 2 && (footer.first, footer.last, footer.total) == (1, 2, count), "{left:?} {footer:?}");
        check!(footer.from == footer.share && footer.share < footer.to && footer.to < 1., "{footer:?}");
        check!(footer.book_minutes > footer.chapter_minutes && footer.chapter_minutes > 0, "{footer:?}");
        check!((fixed.first, fixed.last, fixed.total, fixed.chapter_minutes, fixed.book_minutes) == (2, 2, 3, 0, 0), "{fixed:?}");
        Ok(())
    });
}

#[test]
fn the_gallery_is_lazy_ordered_and_does_not_move_the_reader() {
    let image = |offset, file: &str| orbit_core::shelf::StoredImage { offset, file: file.into(), alt: String::new() };
    let mut chapters = story(&[2, 2]);
    chapters[0].images = vec![image(42, "later"), image(7, "first")];
    chapters[1].images = vec![image(0, "last")];
    run(chapters, async |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 1), cx);
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        let before = seen(&reader, cx);
        let task = cx.update(|cx| {
            reader.update(cx, |r, cx| {
                assert!(r.gallery().is_none());
                r.index_pictures(cx);
                r.indexing.take().unwrap()
            })
        });
        task.await;
        let items = cx.update(|cx| reader.read_with(cx, |r, _| r.gallery().unwrap()));
        let order: Vec<_> = items.iter().map(|p| (p.place.chapter, p.place.offset, p.file.as_ref())).collect();
        check!(order == [(0, 7, "first"), (0, 42, "later"), (1, 0, "last")], "{order:?}");
        check!(seen(&reader, cx) == before, "the gallery changed pages");
        cx.update(|cx| reader.update(cx, |r, cx| r.open(1, None, cx)));
        check!(cx.update(|cx| reader.read_with(cx, |r, _| r.gallery().is_none())), "the old gallery stayed");
        Ok(())
    });
}

#[test]
fn several_chapters_in_one_file_are_chapters() {
    let paragraph = samples::prose()[0];
    let body = vec![paragraph; 30].join("\n\n");
    let file = |titles: &[&str]| titles.iter().map(|title| format!("{title}\n\n{body}\n\n")).collect::<String>();
    let files = [("A file", file(&["Part One\n\nFirst", "Second"])), ("Third", file(&["Third"]))];
    let chapters = files.map(|(title, text)| StoredChapter { title: title.into(), text: text.trim_end().into(), ..Default::default() });
    run(chapters.to_vec(), async move |reader, shelf, cx| {
        let text = shelf.chapters.borrow()[0].text.clone();
        let at = |title: &str| text[..text.find(title).unwrap()].chars().count();
        let entry = |title: &str, chapter: usize, offset: usize, level: u8| orbit_core::books::TocEntry {
            title: title.into(),
            chapter,
            offset,
            level,
            ..Default::default()
        };
        let (first, second) = (at("First"), at("Second"));
        *shelf.toc.borrow_mut() =
            vec![entry("Part One", 0, 0, 0), entry("First", 0, first, 1), entry("Second", 0, second, 1), entry("Third", 1, 0, 1)];
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, Some((0, first + 900).into()), cx);
            })
        });
        settled(&reader, cx).await?;
        let (rows, sections, left, head) =
            cx.update(|cx| reader.read_with(cx, |r, _| (r.contents(), r.sections(), r.left(), r.spread().unwrap().head)));
        let told: Vec<_> = rows.iter().map(|row| (row.heading.name.to_string(), row.level, row.over)).collect();
        let wanted = [("Part One", 0, true), ("First", 1, false), ("Second", 1, false), ("Third", 1, false)];
        check!(told == wanted.map(|(name, level, over)| (name.to_owned(), level, over)), "{told:?}");
        check!((sections.len(), left.section, head.name.as_ref()) == (3, 0, "First"), "{} {} {head:?}", sections.len(), left.section);
        // The end of the chapter is where the next one begins, and not the end of the file or of the book.
        let minutes = |n: usize| sections[n].minutes;
        check!(left.chapter_minutes <= minutes(0) && left.book_minutes >= minutes(1) + minutes(2), "{left:?} {sections:?}");
        let places =
            cx.update(|cx| reader.read_with(cx, |r, _| [(0, 0), (0, first), (0, second), (1, 7)].map(|place| r.section_of(place.into()))));
        check!(places == [0, 0, 1, 2], "{places:?}");
        // To the next one in the same file, and from there over its end into the other.
        for (chapter, section) in [(0, 1), (1, 2)] {
            cx.update(|cx| reader.update(cx, |r, cx| r.go_chapter(true, cx)));
            settled(&reader, cx).await?;
            let left = cx.update(|cx| reader.read_with(cx, |r, _| r.left()));
            check!((seen(&reader, cx).0, left.section) == (chapter, section), "{:?} {left:?}", seen(&reader, cx));
            let foot = cx.update(|cx| reader.read_with(cx, |r, _| r.footer(false).unwrap()));
            check!(foot.first == 1 && foot.total < left.pages && foot.total >= foot.last, "{foot:?} {left:?}");
            check!(foot.from == sections[section].share && foot.to > foot.from, "{foot:?}");
        }
        Ok(())
    });
}

#[test]
fn what_is_copied_is_plain_text() {
    use orbit_core::books::{Run, Style};
    // Signs that nobody sees, a word in italics with the sign of a footnote, a line that ended only on the screen.
    let chapter = StoredChapter {
        text: "# Sea\n\nThe ship12 came  home.\n\nLate.".into(),
        runs: vec![
            Run { from: 0, to: 2, style: Style { hidden: true, ..Style::default() } },
            Run { from: 11, to: 15, style: Style { italic: true, ..Style::default() } },
            Run { from: 15, to: 17, style: Style { raised: true, ..Style::default() } },
        ],
        ..Default::default()
    };
    run(vec![chapter], async |reader, shelf, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 1), cx);
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        let page = cx.update(|cx| reader.read_with(cx, |r, _| r.spread().unwrap().pages[0].clone()));
        check!(page.text(0..shelf.length(0)) == "Sea\nThe ship12 came  home.\nLate.", "{:?}", page.text(0..shelf.length(0)));
        // The figures are no letters of the word before them.
        check!((page.word(12), page.word(16), page.sign(16)) == (11..15, 15..17, Some(15..17)), "{:?} {:?}", page.word(12), page.word(16));
        Ok(())
    });
}

#[test]
fn cells_and_lines_of_a_program_are_copied_apart() {
    use orbit_core::books::Form;
    let text = "Before.\n\nTownYear\nsea 1900\n\nif a { go; }";
    let form = |words: &str, form: Form| {
        let from = text.find(words).unwrap();
        Form { from, to: from + words.len(), ..form }
    };
    let (cell, code) = (|column| Form { column, ..Form::default() }, || Form { code: true, ..Form::default() });
    let cells = [form("Town", cell(1)), form("Year", cell(2)), form("sea", cell(1)), form("1900", cell(2))];
    let forms = cells.into_iter().chain([form("if a {", code()), form("go; }", code())]).collect();
    run(vec![StoredChapter { text: text.into(), forms, ..Default::default() }], async |reader, shelf, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 1), cx);
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        let page = cx.update(|cx| reader.read_with(cx, |r, _| r.spread().unwrap().pages[0].clone()));
        let copied = page.text(0..shelf.length(0));
        check!(copied == "Before.\nTown\tYear\nsea\t1900\nif a {\ngo; }", "{copied:?}");
        Ok(())
    });
}

#[test]
fn a_book_that_is_read_anew_does_not_disturb_its_reader() {
    use orbit_core::books::{Run, Style};
    run(story(&[30, 30]), async |reader, shelf, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, None, cx);
                r.go((1, 2222), cx);
            })
        });
        settled(&reader, cx).await?;
        let there = seen(&reader, cx);
        // The same text, and now it is known that all of it was struck out.
        for chapter in shelf.chapters.borrow_mut().iter_mut() {
            let all = chapter.text.chars().count();
            chapter.runs = vec![Run { from: 0, to: all, style: Style { struck: true, ..Style::default() } }];
        }
        shelf.left.set((0, 0).into());
        let strokes =
            |cx: &mut AsyncApp| cx.update(|cx| reader.read_with(cx, |r, _| r.seen.as_ref().map_or(0, |seen| seen.set.strokes.len())));
        check!(strokes(cx) == 0, "struck out before");
        cx.update(|cx| reader.update(cx, |r, cx| r.reopen(0, cx)));
        // Not for one moment there is no page.
        check!(cx.update(|cx| reader.read_with(cx, |r, _| r.spread().is_some())), "the page went away");
        settled(&reader, cx).await?;
        let (chapter, chars) = seen(&reader, cx);
        check!(chapter == 1 && chars.contains(&2222), "{chapter} {chars:?} after {there:?}");
        check!(strokes(cx) > 0, "it looks as before");
        check!(cx.update(|cx| reader.read_with(cx, |r, _| r.left())).place == (1, 2222).into(), "another place");
        // Another text: then the library knows the place.
        shelf.chapters.borrow_mut()[0].text += " More.";
        cx.update(|cx| reader.update(cx, |r, cx| r.reopen(0, cx)));
        settled(&reader, cx).await?;
        check!(seen(&reader, cx).0 == 0, "{:?}", seen(&reader, cx));
        Ok(())
    });
}

#[test]
fn whoever_begins_elsewhere_than_he_left_finds_the_way_back() {
    run(story(&[30, 30, 30]), async |reader, shelf, cx| {
        let back = |cx: &mut AsyncApp| cx.update(|cx| reader.read_with(cx, |r, _| r.back().map(|back| back.place)));
        let act = |cx: &mut AsyncApp, act: fn(&mut Reader, &mut Context<Reader>)| cx.update(|cx| reader.update(cx, act));
        act(cx, |r, cx| {
            r.set_style(style(19., 500., 594., 2), cx);
            // Where it was left a book needs no way back, and the beginning is worth none.
            r.open(0, None, cx);
        });
        settled(&reader, cx).await?;
        check!(back(cx).is_none(), "back from where?");
        // A book that was read, opened from its beginning, as somebody does who reads it again; and one that was not begun.
        act(cx, |r, cx| r.open(1, Some((1, 0).into()), cx));
        settled(&reader, cx).await?;
        check!(seen(&reader, cx).0 == 1 && back(cx).is_none(), "{:?}", back(cx));
        shelf.left.set((2, 2000).into());
        act(cx, |r, cx| r.open(2, Some(Place::default()), cx));
        settled(&reader, cx).await?;
        check!(seen(&reader, cx).0 == 0 && back(cx) == Some((2, 2000).into()), "{:?}", back(cx));
        act(cx, |r, cx| r.go_back(cx));
        settled(&reader, cx).await?;
        check!(seen(&reader, cx).1.contains(&2000) && back(cx).is_none(), "{:?}", seen(&reader, cx));
        // A place that another device brought, and one that is before the eyes already.
        act(cx, |r, cx| r.offer_back((2, 2001).into(), cx));
        check!(back(cx).is_none(), "the way back leads here");
        act(cx, |r, cx| r.offer_back((1, 10).into(), cx));
        check!(back(cx) == Some((1, 10).into()), "{:?}", back(cx));
        act(cx, |r, cx| r.follow((0, 900).into(), cx));
        settled(&reader, cx).await?;
        check!(back(cx) == Some((2, 2000).into()), "from the page that was seen: {:?}", back(cx));
        // Whoever goes there by himself has no need of it any more.
        act(cx, |r, cx| r.go((2, 2000), cx));
        settled(&reader, cx).await?;
        check!(back(cx).is_none(), "he is there: {:?}", back(cx));
        Ok(())
    });
}

/// In the library, for the next start and for the time after another book.
#[test]
fn the_way_back_is_told_and_leads_to_where_somebody_was_reading() {
    run(story(&[30, 30, 30, 30]), async |reader, shelf, cx| {
        let back = |cx: &mut AsyncApp| cx.update(|cx| reader.read_with(cx, |r, _| r.back().map(|back| back.place)));
        let act = |cx: &mut AsyncApp, act: fn(&mut Reader, &mut Context<Reader>)| cx.update(|cx| reader.update(cx, act));
        shelf.left.set((3, 1000).into());
        act(cx, |r, cx| {
            r.set_style(style(19., 500., 594., 2), cx);
            r.open(0, None, cx);
        });
        settled(&reader, cx).await?;
        check!(shelf.back.get() == (None, 0), "told without a jump: {:?}", shelf.back.get());
        // The page of last week, offered after another device has read on up to here. The library knows of it.
        act(cx, |r, cx| r.offer_back((0, 900).into(), cx));
        check!(back(cx) == Some((0, 900).into()) && shelf.back.get().1 == 0, "{:?}", shelf.back.get());
        // He looks something up. A moment ago he was reading here, and not last week.
        let here: Option<Place> = Some((3, 1000).into());
        act(cx, |r, cx| r.go((1, 0), cx));
        settled(&reader, cx).await?;
        check!((back(cx), shelf.back.get().0) == (here, here), "{:?} {:?}", back(cx), shelf.back.get());
        // Once more from there: the first page that he left counts.
        act(cx, |r, cx| r.go((0, 0), cx));
        settled(&reader, cx).await?;
        check!((back(cx), shelf.back.get().0) == (here, here), "{:?} {:?}", back(cx), shelf.back.get());
        // He reads on there: then nobody needs it any more, also not the library.
        for page in 0..SETTLED {
            check!(back(cx).is_some(), "gone after {page} pages");
            act(cx, |r, cx| _ = r.next(cx));
            settled(&reader, cx).await?;
        }
        check!((back(cx), shelf.back.get().0) == (None, None), "{:?} {:?}", back(cx), shelf.back.get());
        // A place from another device before his eyes, and one jump from there.
        act(cx, |r, cx| r.follow((0, 2000).into(), cx));
        settled(&reader, cx).await?;
        let (told, there) = (shelf.back.get(), Some((0, 2000).into()));
        check!(back(cx).is_some() && told.0.is_none(), "the library knows where he was: {told:?}");
        act(cx, |r, cx| r.go((1, 0), cx));
        settled(&reader, cx).await?;
        check!((back(cx), shelf.back.get().0) == (there, there), "{:?} {:?}", back(cx), shelf.back.get());
        act(cx, |r, cx| r.go_back(cx));
        settled(&reader, cx).await?;
        check!((back(cx), shelf.back.get().0) == (None, None), "{:?} {:?}", back(cx), shelf.back.get());
        // The next day he is still where he looked something up, and looks up more: his page is the one he left yesterday.
        act(cx, |r, cx| r.bring_back((3, 1000).into(), cx));
        act(cx, |r, cx| r.go((2, 0), cx));
        settled(&reader, cx).await?;
        check!((back(cx), shelf.back.get().0) == (here, here), "{:?} {:?}", back(cx), shelf.back.get());
        Ok(())
    });
}

#[test]
fn old_pages_stay_until_the_new_ones_are_set() {
    // One chapter as long as a book: it takes longer than somebody can wait for within a frame.
    run(story(&[2500]), async |reader, _, cx| {
        let is_set = |cx: &mut AsyncApp| cx.update(|cx| reader.read_with(cx, |r, _| (r.is_set(), r.spread().is_some())));
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        check!(is_set(cx) == (true, true), "not there");
        let other = PageStyle { space: 0.5, indent: 0., justify: false, family: "Arial".into(), ..style(23., 500., 594., 2) };
        cx.update(|cx| reader.update(cx, |r, cx| r.set_style(other, cx)));
        check!(is_set(cx) == (false, true), "the old pages went away, or it was quick: {:?}", is_set(cx));
        settled(&reader, cx).await?;
        check!(is_set(cx) == (true, true), "still the old pages");
        Ok(())
    });
}

#[test]
fn the_same_style_again_changes_nothing() {
    run(story(&[400]), async |reader, _, cx| {
        let told = Rc::new(std::cell::Cell::new(0));
        let count = told.clone();
        cx.update(|cx| cx.observe(&reader, move |_, _| count.set(count.get() + 1)).detach());
        cx.update(|cx| reader.update(cx, |r, cx| r.open(0, None, cx)));
        // A screen that says its style with every frame, also while a long chapter is still being set.
        for _ in 0..40 {
            cx.update(|cx| reader.update(cx, |r, cx| r.set_style(style(19., 500., 594., 2), cx)));
            cx.background_executor().timer(Duration::from_millis(5)).await;
        }
        settled(&reader, cx).await?;
        let before = told.get();
        for _ in 0..10 {
            cx.update(|cx| reader.update(cx, |r, cx| r.set_style(style(19., 500., 594., 2), cx)));
        }
        check!(told.get() == before, "{} calls for nothing", told.get() - before);
        cx.update(|cx| reader.update(cx, |r, cx| r.set_style(PageStyle { ink: white(), ..style(19., 500., 594., 2) }, cx)));
        check!(told.get() > before, "another colour is not shown");
        Ok(())
    });
}

#[test]
fn quick_turning_and_changes_never_lose_the_page() {
    run(story(&[14; 9]), async |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(PageStyle { turn: 0.3, ..style(19., 500., 594., 2) }, cx);
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        let mut turned = 0;
        // Faster than anything can be set, with a change of the size in between.
        for n in 0..60 {
            turned += cx.update(|cx| {
                reader.update(cx, |r, cx| {
                    if n == 20 {
                        r.set_style(PageStyle { turn: 0.3, ..style(21., 500., 594., 2) }, cx);
                    }
                    r.next(cx)
                })
            }) as usize;
            cx.background_executor().timer(Duration::from_millis(3)).await;
        }
        settled(&reader, cx).await?;
        check!(turned > 15, "only {turned} of 60 steps turned a page");
        let (chapter, chars) = seen(&reader, cx);
        let left = cx.update(|cx| reader.read_with(cx, |r, _| r.left()));
        check!(
            left.place.chapter == chapter && chars.contains(&left.place.offset) || left.share == 1.,
            "{left:?} is not in {chapter} {chars:?}"
        );
        Ok(())
    });
}

#[test]
fn numbers_become_exact_and_the_contents_agree_with_them() {
    run(story(&[20, 3, 11]), async |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        for _ in 0..400 {
            if cx.update(|cx| reader.read_with(cx, |r, _| r.left().exact)) {
                break;
            }
            cx.background_executor().timer(Duration::from_millis(10)).await;
        }
        let mut next = 1;
        loop {
            let (numbers, left, rows, chapter) = cx.update(|cx| {
                reader.read_with(cx, |r, _| (r.spread().unwrap().numbers, r.left(), r.chapters(), r.spread().unwrap().chapter))
            });
            check!(left.exact, "still guessed");
            check!(numbers[0] == next && left.page == next, "page {numbers:?} instead of {next}");
            next += numbers.len();
            check!(rows[chapter].page <= numbers[0], "{rows:?}");
            check!(
                !cx.update(|cx| reader.read_with(cx, |r, _| r.spread().unwrap().chars().start == 0)) || rows[chapter].page == numbers[0],
                "{rows:?}"
            );
            if !cx.update(|cx| reader.update(cx, |r, cx| r.next(cx))) {
                check!(next == left.pages + 1, "{next} of {}", left.pages);
                break;
            }
            settled(&reader, cx).await?;
        }
        Ok(())
    });
}

#[test]
fn found_words_lie_on_their_letters_also_across_lines() {
    let word = samples::text("reader.word");
    let mut chapters = story(&[6, 6]);
    let more = samples::text("reader.word_around").replace("{}", &word).repeat(30);
    chapters[1].text = format!("{}\n\n{}", chapters[1].text, more.trim());
    run(chapters, async move |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 300., 400., 2), cx);
                r.open(0, None, cx);
                r.search(&samples::text("reader.word_mixed"), cx);
            })
        });
        for _ in 0..400 {
            if !cx.update(|cx| reader.read_with(cx, |r, _| r.is_searching())) {
                break;
            }
            cx.background_executor().timer(Duration::from_millis(5)).await;
        }
        let hits = cx.update(|cx| reader.read_with(cx, |r, _| r.found().to_vec()));
        check!(hits.len() == 60, "{} hits", hits.len());
        let mut broken = 0;
        for hit in hits {
            cx.update(|cx| reader.update(cx, |r, cx| r.go(hit.place(), cx)));
            settled(&reader, cx).await?;
            let (bands, holds) = cx.update(|cx| {
                reader.read_with(cx, |r, _| {
                    let spread = r.spread().unwrap();
                    let bands: Vec<(usize, Area)> = spread
                        .pages
                        .iter()
                        .enumerate()
                        .flat_map(|(n, p)| p.bands(hit.chars.clone()).into_iter().map(move |b| (n, b)))
                        .collect();
                    (bands, spread.pages.iter().any(|p| r.hits_on(p).contains(&hit.chars)))
                })
            });
            check!(holds, "the page does not know its hit");
            let wide: f32 = bands.iter().map(|b| b.1.w).sum();
            // 24 letters of about half the size each, unless the rest is on the next pages.
            let whole = seen(&reader, cx).1.end >= hit.chars.end;
            check!((150. ..320.).contains(&wide) || !whole, "{bands:?}");
            broken += (bands.len() > 1) as usize;
        }
        check!(broken > 10, "only {broken} words were cut by the end of a line");
        cx.update(|cx| reader.update(cx, |r, cx| r.search(&samples::text("reader.word_soft"), cx)));
        for _ in 0..400 {
            if !cx.update(|cx| reader.read_with(cx, |r, _| r.is_searching())) {
                break;
            }
            cx.background_executor().timer(Duration::from_millis(5)).await;
        }
        check!(cx.update(|cx| reader.read_with(cx, |r, _| r.found().len())) == 30, "soft hyphens hide a word");
        Ok(())
    });
}

#[test]
fn points_and_characters_go_there_and_back() {
    run(story(&[25]), async |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(
                    PageStyle {
                        opening: Rc::new(|_| 160.),
                        drop_cap: Some(DropCap { family: "Georgia".into(), weight: 400., lines: 3, gap: 6. }),
                        ..style(19., 500., 594., 2)
                    },
                    cx,
                );
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        let wrong = cx.update(|cx| {
            reader.read_with(cx, |r, _| {
                let (mut wrong, mut all) = (vec![], 0);
                for page in &r.spread().unwrap().pages {
                    for offset in page.chars() {
                        let one = page.text(offset..offset + 1);
                        if one.trim().is_empty() || page.chars().start == 0 && offset < 40 {
                            continue;
                        }
                        let Some(area) = page.bands(offset..offset + 1).first().copied() else {
                            wrong.push(format!("{offset} {one:?} is nowhere"));
                            continue;
                        };
                        all += 1;
                        let hit = page.hit(area.x + area.w * 0.4, area.y + area.h / 2.);
                        if hit != Some(offset) {
                            wrong.push(format!("{offset} {one:?} at {area:?} gives {hit:?}"));
                        }
                    }
                }
                if all < 800 {
                    wrong.push(format!("only {all} letters"));
                }
                wrong
            })
        });
        check!(wrong.is_empty(), "{} letters: {:?}", wrong.len(), &wrong[..wrong.len().min(6)]);
        Ok(())
    });
}

#[test]
fn marked_words_are_whole_and_are_copied_as_paragraphs() {
    run(story(&[25]), async |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        let (page, next) = cx.update(|cx| {
            let pages = reader.read_with(cx, |r, _| r.spread()).unwrap().pages;
            (pages[0].clone(), pages[1].clone())
        });
        // Outside of the lines the nearest one counts: over the page its first character, far below it the last one.
        let chars = page.chars();
        let ends = (page.nearest_to(-900., -50.), page.nearest_to(900., 5_000.));
        check!(ends.0 <= chars.start + 1 && chars.end - ends.1 <= 3, "{ends:?} of {chars:?}");
        for offset in chars.clone().step_by(7) {
            let word = page.word_near(offset);
            if word.is_empty() {
                // The end of a paragraph: no hand comes there, a line ends with its last letter.
                continue;
            }
            let text = page.text(word.clone());
            check!(!text.contains(char::is_whitespace), "{offset}: {text:?}");
            let whole = page.paragraph(word.clone());
            let copied = page.text(whole.clone());
            check!(whole.start <= word.start && whole.end >= word.end && !copied.contains('\n'), "{offset}: {copied:?}");
            check!(copied.trim() == copied && !copied.is_empty(), "{offset}: {copied:?}");
        }
        // From one page to the next one: as many lines as paragraphs, and nothing empty between them.
        let both = page.text(chars.start..next.chars().end);
        check!(both.lines().count() > 6 && both.lines().all(|line| !line.trim().is_empty()), "{} lines", both.lines().count());
        Ok(())
    });
}

#[test]
fn bookmarks_and_reading_reach_the_library() {
    run(story(&[20, 5]), async |reader, shelf, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, None, cx);
                r.present(true, cx);
            })
        });
        settled(&reader, cx).await?;
        cx.background_executor().timer(Duration::from_millis(250)).await;
        cx.update(|cx| reader.update(cx, |r, cx| r.next(cx)));
        settled(&reader, cx).await?;
        let (seconds, words) = shelf.read();
        check!((0.2..2.).contains(&seconds), "{seconds} seconds");
        // Six words in a quarter of a second, not the whole page.
        check!((1..60).contains(&words), "{words} words");
        cx.update(|cx| reader.update(cx, |r, cx| r.toggle_mark(cx)));
        let start = seen(&reader, cx).1.start;
        let marks = cx.update(|cx| reader.read_with(cx, |r, _| r.marks()));
        check!(marks.len() == 1 && marks[0].place == Place { chapter: 0, offset: start } && marks[0].words.len() > 20, "{marks:?}");
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.prev(cx);
            })
        });
        settled(&reader, cx).await?;
        check!(
            cx.update(|cx| reader.read_with(cx, |r, _| r.spread().unwrap().pages.iter().all(|p| r.marks_on(p).count() == 0))),
            "a mark on the wrong page"
        );
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.next(cx);
                r.toggle_mark(cx);
            })
        });
        check!(cx.update(|cx| reader.read_with(cx, |r, _| r.marks().is_empty())), "the mark stays");
        Ok(())
    });
}

#[test]
fn a_chosen_speed_stays_and_forecasts_follow_what_goes_on() {
    run(story(&[60, 60]), async |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, None, cx);
            })
        });
        settled(&reader, cx).await?;
        let get = |cx: &mut AsyncApp| cx.update(|cx| reader.read_with(cx, |r, _| (r.auto_speed(), r.left().book_minutes)));
        let (measured, usual) = get(cx);
        check!(measured == 220, "measured {measured}");
        // Chosen while the light is off: the time that is left is still that of the reader.
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_speed(440, cx);
                r.next(cx);
            })
        });
        settled(&reader, cx).await?;
        let (chosen, left) = get(cx);
        check!(chosen == 440 && left + 2 >= usual, "{chosen} words a minute, {left} minutes");
        cx.update(|cx| reader.update(cx, |r, cx| r.toggle_auto(cx)));
        let (_, fast) = get(cx);
        check!((fast * 2).abs_diff(left) <= 2, "{fast} minutes at twice the speed of {left}");
        Ok(())
    });
}

#[test]
fn another_book_forgets_what_was_wanted() {
    run(story(&[300, 5]), async |reader, shelf, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, Some(Place { chapter: 1, offset: 10 }), cx);
                // Still on its way when the other book is opened.
                r.go((0, 9_000), cx);
                r.open(1, None, cx);
            })
        });
        settled(&reader, cx).await?;
        let left = cx.update(|cx| reader.read_with(cx, |r, _| (r.book(), r.left().place)));
        check!(left == (Some(1), Place::default()), "{left:?}");
        check!(shelf.length(0) > 9_000, "the test needs a longer chapter");
        Ok(())
    });
}

#[test]
fn the_light_stays_on_its_words_when_the_page_changes() {
    run(story(&[30]), async |reader, _, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, None, cx);
                r.toggle_auto(cx);
            })
        });
        settled(&reader, cx).await?;
        // Far down on the right page.
        let target = seen(&reader, cx).1.end - 60;
        cx.update(|cx| reader.update(cx, |r, cx| r.auto_from(target, cx)));
        let line = cx.update(|cx| reader.read_with(cx, |r, _| r.lit())).map(|p| p.offset);
        check!(line.is_some_and(|at| at <= target && target - at < 80), "the light is at {line:?}, not at {target}");
        for size in [26., 15., 19.] {
            cx.update(|cx| reader.update(cx, |r, cx| r.set_style(style(size, 500., 594., 2), cx)));
            settled(&reader, cx).await?;
            let now = cx.update(|cx| reader.read_with(cx, |r, _| r.lit())).map(|p| p.offset);
            check!(now.is_some_and(|at| at.abs_diff(target) < 160), "size {size}: the light went to {now:?} from {target}");
        }
        Ok(())
    });
}

/// He goes to supper: the pages wait for him, whatever stands before them.
#[test]
fn the_light_waits_while_nobody_sees_the_book() {
    run(story(&[30, 30]), async |reader, _, cx| {
        let light = |cx: &mut AsyncApp| cx.update(|cx| reader.read_with(cx, |r, _| r.auto().map(|auto| auto.held)));
        let act = |cx: &mut AsyncApp, act: fn(&mut Reader, &mut Context<Reader>)| cx.update(|cx| reader.update(cx, act));
        act(cx, |r, cx| {
            // Small pages that are read in half a second.
            r.set_style(style(19., 160., 40., 1), cx);
            r.open(0, None, cx);
            r.present(true, cx);
            r.set_speed(FASTEST, cx);
            r.toggle_auto(cx);
        });
        settled(&reader, cx).await?;
        cx.background_executor().timer(Duration::from_millis(1800)).await;
        let turned = seen(&reader, cx);
        check!(turned.1.start > 0 && light(cx) == Some(false), "the light does not go: {turned:?}");
        act(cx, |r, cx| r.present(false, cx));
        let before = seen(&reader, cx);
        // Something that lay over the page is closed on the way out: that is no reason to go on.
        act(cx, |r, cx| r.hold_auto(false, cx));
        cx.background_executor().timer(Duration::from_millis(1800)).await;
        check!(
            seen(&reader, cx) == before && light(cx) == Some(true),
            "pages were turned behind the library: {before:?} {:?}",
            seen(&reader, cx)
        );
        // He is back.
        act(cx, |r, cx| r.present(true, cx));
        check!(light(cx) == Some(false), "it does not go on");
        cx.background_executor().timer(Duration::from_millis(1000)).await;
        check!(seen(&reader, cx) == before, "the page goes before he has found his line");
        cx.background_executor().timer(Duration::from_millis(2400)).await;
        check!(seen(&reader, cx).1.start > before.1.start, "it stands");
        // Held by his own hand it stays held.
        act(cx, |r, cx| r.hold_auto(true, cx));
        act(cx, |r, cx| r.present(false, cx));
        act(cx, |r, cx| r.present(true, cx));
        check!(light(cx) == Some(true), "it goes on by itself");
        // No hand for a long time: he may be asleep. The light waits at its page, and the last one he has touched is one press away.
        // It is asked for before: at the very end of a page the light turns it as soon as it is let go.
        let last = cx.update(|cx| reader.read_with(cx, |r, _| r.left().place));
        act(cx, |r, cx| r.hold_auto(false, cx));
        cx.background_executor().timer(Duration::from_millis(1800)).await;
        let rests = Rc::new(std::cell::Cell::new(0));
        let count = rests.clone();
        cx.update(|cx| cx.subscribe(&reader, move |_, _: &Rests, _| count.set(count.get() + 1)).detach());
        let Some(long_ago) = Instant::now().checked_sub(Duration::from_secs(3 * 3600)) else { return Ok(()) };
        cx.update(|cx| reader.update(cx, |r, _| r.hand.0 = long_ago));
        cx.background_executor().timer(Duration::from_millis(1800)).await;
        let back = cx.update(|cx| reader.read_with(cx, |r, _| r.back().map(|back| back.place)));
        check!((light(cx), rests.get(), back) == (Some(true), 1, Some(last)), "{:?} {} {back:?}, not {last:?}", light(cx), rests.get());
        Ok(())
    });
}

#[test]
fn the_light_turns_the_pages_and_stops_at_the_end() {
    run(story(&[1, 1]), async |reader, shelf, cx| {
        cx.update(|cx| {
            reader.update(cx, |r, cx| {
                r.set_style(style(19., 500., 594., 2), cx);
                r.open(0, None, cx);
                r.set_speed(FASTEST, cx);
                r.toggle_auto(cx);
            })
        });
        settled(&reader, cx).await?;
        let begun = Instant::now();
        let words = shelf.words();
        let mut lines = vec![];
        while let Some(light) = cx.update(|cx| reader.read_with(cx, |r, _| r.auto())) {
            let chapter = seen(&reader, cx).0;
            if lines.last() != Some(&(chapter, light.page, light.line)) {
                lines.push((chapter, light.page, light.line));
            }
            check!(begun.elapsed().as_secs() < 60, "the light never stops");
            cx.background_executor().timer(Duration::from_millis(15)).await;
        }
        check!(lines.is_sorted() && lines.first() == Some(&(0, 0, 0)) && lines.last().is_some_and(|l| l.0 == 1), "{lines:?}");
        // The words at this speed, and three seconds at the end of both chapters.
        let expected = words as f32 * 60. / FASTEST as f32 + 6.;
        let took = begun.elapsed().as_secs_f32();
        check!((took - expected).abs() < 1.5, "{took} seconds instead of {expected} for {words} words");
        check!(shelf.is_read(), "the book is not finished");
        Ok(())
    });
}

/// A backup or a scanner has the file of a chapter for itself while the book is opened: it is no chapter without words.
#[test]
fn a_chapter_that_somebody_holds_for_a_moment() {
    use orbit_core::{books::golden, shelf::Shelf};
    use std::{fs, os::windows::fs::OpenOptionsExt, sync::Arc, thread, time::Duration};
    let folder = std::env::temp_dir().join(format!("orbit-reader-held-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let mut shelf = Shelf::open(&folder, "desktop").unwrap();
    let entry = shelf.add("golden.epub", &golden::epub()).unwrap();
    let file = folder.join("books").join(&entry.id).join("c1.json");
    let files = crate::model::Texts::new(&folder, &entry.id);
    let texts = super::source::Texts::new(files.into_store(), entry.chapters.len(), Arc::new([]));
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
    let ends = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        drop(held);
    });
    let first = texts.chapter(1).text.len();
    ends.join().unwrap();
    let later = texts.chapter(1).text.len();
    drop(shelf);
    let _ = fs::remove_dir_all(&folder);
    assert!(first > 0 && first == later, "{first} letters while it is held, {later} when it is free again");
}
