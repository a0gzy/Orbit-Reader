//! What the screen shows: pages, numbers, contents, bookmarks, found words.
use super::*;
use crate::book::Heading;

/// The last contents that were made, and from what.
pub(super) struct Contents {
    key: Key,
    rows: Rc<[Row]>,
}

type Key = (usize, Place, u32, usize, bool, usize);

impl Reader {
    pub(super) fn spread_of(&self, seen: &Seen) -> Spread {
        let chapter = seen.set.chapter;
        let heading = self.book.as_ref().and_then(|b| b.chapters.get(chapter)).map(|c| c.heading.clone()).unwrap_or_default();
        let last = seen.pages.last().map_or(0, |page| page.chars().start);
        Spread {
            chapter,
            heading,
            head: self.heading_at(Place { chapter, offset: last }),
            pages: seen.pages.clone(),
            numbers: seen.pages.iter().map(|p| self.numbers.number(chapter, p.index)).collect(),
        }
    }

    /// The pages on the screen; `None` for the moment before the first chapter of a book is set.
    pub fn spread(&self) -> Option<Spread> {
        self.seen.as_ref().map(|seen| self.spread_of(seen))
    }

    /// Whether this file begins with a chapter of the book, see `Texts::begins`.
    pub fn begins(&self, chapter: usize, title: &str) -> bool {
        self.book.as_ref().is_none_or(|book| book.texts.begins(chapter, title))
    }

    /// Room that the present style keeps free above the first page of a chapter, for its title.
    pub fn opening(&self, chapter: usize) -> f32 {
        self.openings.get(chapter).copied().unwrap_or(0.)
    }

    /// Whether the pages on the screen are set as `set_style` wants them. Another setting takes a moment, a long chapter a second: until
    /// then the old pages stay, and the screen leaves them where they are.
    pub fn is_set(&self) -> bool {
        self.seen.as_ref().is_none_or(|seen| seen.era == self.era)
    }

    /// How large the pages are now.
    pub fn size(&self) -> PageSize {
        let Layout { width, height, columns, .. } = *self.layout;
        PageSize { width, height, columns: columns.max(1) }
    }

    /// Draws a page: its letters and pictures, and bands of colour behind ranges of characters (found words, a quotation).
    /// The element is as wide and as high as the style says.
    pub fn page(&self, page: &Rc<Page>, tints: &[(Range<usize>, Hsla)]) -> impl IntoElement + use<> {
        self.lit_page(page, tints, None)
    }

    /// The same with a lamp over one of its lines.
    pub fn lit_page(&self, page: &Rc<Page>, tints: &[(Range<usize>, Hsla)], light: Option<Light>) -> impl IntoElement + use<> {
        let clear = transparent_black();
        let inks = self.style.as_ref().map_or(Inks { text: clear, quiet: clear, drop_cap: clear, veil: clear }, |s| Inks {
            text: s.ink,
            quiet: s.quiet,
            drop_cap: s.drop_ink,
            veil: s.veil,
        });
        paint::element(page, inks, tints, light)
    }

    /// How large a picture of the book is when it fits into this space, in design units. Not larger than twice its own size: nobody wants
    /// to count its dots.
    pub fn picture_size(&self, file: &str, most: Size<f32>) -> Option<Size<f32>> {
        let (w, h) = self.book.as_ref()?.texts.size(file);
        let factor = (most.width / w as f32).min(most.height / h as f32).min(2.);
        (w > 0 && h > 0).then(|| size(w as f32 * factor, h as f32 * factor))
    }

    /// A picture of the book in this size, see `picture_size`; `near` for one that is larger than the window, beside the one that is not.
    /// `None` while it is on its way, the reader is drawn again then.
    pub fn picture(&self, file: &str, shown: Size<f32>, near: bool, window: &Window, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let dots = |v: f32| (v * crate::ui::scale() * window.scale_factor()).round().max(1.) as u32;
        let view = self.seen.as_ref()?.pages.first()?.view;
        self.pictures.get_large(file, near, (dots(shown.width), dots(shown.height)), view, cx)
    }

    pub fn gallery(&self) -> Option<Rc<[Illustration]>> {
        self.gallery.clone()
    }

    /// Only index illustrations when requested. The grid decodes visible thumbnails separately.
    pub fn index_pictures(&mut self, cx: &mut Context<Self>) {
        if self.gallery.is_some() || self.indexing.is_some() {
            return;
        }
        let Some(texts) = self.book.as_ref().map(|book| book.texts.clone()) else { return };
        self.indexing = Some(cx.spawn(async move |this, cx| {
            let mut items = Vec::new();
            for from in (0..texts.len()).step_by(32) {
                let texts = texts.clone();
                let part = cx
                    .background_spawn(async move {
                        let mut part = Vec::new();
                        for chapter in from..(from + 32).min(texts.len()) {
                            for image in &texts.chapter(chapter).pictures {
                                part.push((Place { chapter, offset: image.offset }, image.file.clone()));
                            }
                        }
                        part.sort_by_key(|(place, _)| *place);
                        part
                    })
                    .await;
                items.extend(part);
            }
            _ = this.update(cx, |reader, cx| {
                reader.gallery = Some(items.into_iter().map(|(place, file)| Illustration { place, file: file.into() }).collect());
                cx.notify();
            });
        }));
    }

    pub fn thumbnail(&self, file: &str, window: &Window, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let shown = self.picture_size(file, size(136., 114.))?;
        let dots = |x: f32| (x * crate::ui::scale() * window.scale_factor()).round().max(1.) as u32;
        self.pictures.thumbnail(file, (dots(shown.width), dots(shown.height)), cx.entity_id(), cx)
    }

    pub fn thumbnail_broken(&self, file: &str) -> bool {
        self.pictures.thumbnail_broken(file) || self.picture_broken(file) || self.picture_size(file, size(136., 114.)).is_none()
    }

    pub fn picture_broken(&self, file: &str) -> bool {
        self.pictures.large_broken(file)
    }

    pub fn left(&self) -> Left {
        let Some(book) = &self.book else { return Left::default() };
        let place = self.place;
        let (chapter, all) = self.words_left();
        let minutes = |words: f32| minutes(words, self.pace());
        Left {
            place,
            share: book.measure.share(place),
            chapter_share: book.measure.within(place),
            page: self.seen.as_ref().map_or_else(|| self.at(place).page, |s| self.numbers.number(s.set.chapter, s.left)),
            pages: self.numbers.all(),
            exact: self.numbers.exact,
            chapter_minutes: minutes(chapter),
            book_minutes: minutes(all),
            section: self.section_of(place),
        }
    }

    /// Words from the place to the end of its chapter, as the contents have it, and to the end of the book.
    fn words_left(&self) -> (f32, f32) {
        self.book.as_ref().map_or((0., 0.), |book| contents::words_left(&book.lines, &book.measure, self.place))
    }

    /// The chapter in the contents may span files or start partway through a page.
    /// Keep absolute numbers for navigation, bookmarks and search.
    pub fn footer(&self, fixed: bool) -> Option<Footer> {
        let (book, seen) = (self.book.as_ref()?, self.seen.as_ref()?);
        let at = self.lit().unwrap_or(self.place);
        let section = contents::line_at(&book.lines, at);
        let start = section.map_or(Place::default(), |i| book.lines[i].place);
        let end = section.and_then(|i| contents::end_of(&book.lines, i)).unwrap_or(book.measure.end());
        let share = |p| book.measure.share(p);
        if fixed {
            let page = seen.set.chapter + 1;
            let total = book.chapters.len();
            let from = (page - 1) as f32 / total as f32;
            return Some(Footer {
                first: page,
                last: page,
                total,
                from,
                to: page as f32 / total as f32,
                share: share(at),
                chapter_minutes: 0,
                book_minutes: 0,
            });
        }
        let page_of = |p: Place| {
            if p.chapter == seen.set.chapter {
                self.numbers.number(p.chapter, page_at(&seen.set, p.offset))
            } else if p.offset == 0 {
                self.numbers.number(p.chapter, 0)
            } else {
                self.at(p).page
            }
        };
        let first = page_of(start);
        let last =
            if end.offset == 0 { page_of(end).saturating_sub(1) } else { page_of(Place { offset: end.offset - 1, ..end }) }.max(first);
        let visible = self.numbers.number(seen.set.chapter, seen.left);
        let local = |page: usize| page.clamp(first, last) - first + 1;
        let (chapter, book_words) = contents::words_left(&book.lines, &book.measure, at);
        Some(Footer {
            first: local(visible),
            last: local(visible + seen.pages.len().saturating_sub(1)),
            total: last - first + 1,
            from: share(start),
            to: share(end),
            share: share(at),
            chapter_minutes: minutes(chapter, self.pace()),
            book_minutes: minutes(book_words, self.pace()),
        })
    }

    /// The title that is read at a place: of its line in the contents.
    pub(super) fn heading_at(&self, place: Place) -> Heading {
        let Some(book) = &self.book else { return Heading::default() };
        let line = contents::line_at(&book.lines, place).map(|n| &book.lines[n].heading);
        line.or(book.chapters.get(place.chapter).map(|chapter| &chapter.heading)).cloned().unwrap_or_default()
    }

    /// Which of the `sections` holds a place.
    pub fn section_of(&self, place: Place) -> usize {
        let line = self.book.as_ref().and_then(|book| Some(book.before[contents::line_at(&book.lines, place)?]));
        line.unwrap_or(0)
    }

    /// Words a minute for all forecasts: those of the light while it runs, otherwise the measured ones.
    fn pace(&self) -> u32 {
        self.walk.as_ref().map_or(self.speed, |w| w.speed()).max(1)
    }

    /// Title, page and share of a place: for the list of bookmarks and of found words.
    pub fn at(&self, place: Place) -> Peek {
        let Some(book) = self.book.as_ref().filter(|b| place.chapter < b.chapters.len()) else {
            return Peek { place, ..Default::default() };
        };
        let page = match self.sets.iter().find(|s| s.chapter == place.chapter) {
            Some(set) => self.numbers.number(place.chapter, page_at(set, place.offset)),
            None => self.numbers.about(place.chapter, book.measure.within(place)),
        };
        Peek { place, heading: self.heading_at(place), page, share: book.measure.share(place) }
    }

    /// What is at a part of the book, 0 to 1.
    pub fn peek(&self, share: f32) -> Peek {
        self.at(self.book.as_ref().map_or(Place::default(), |b| b.measure.place(share)))
    }

    fn key(&self, book: &Open) -> Key {
        (book.key, self.place, self.speed, self.numbers.all(), self.numbers.exact, Rc::as_ptr(&book.marks).cast::<()>() as usize)
    }

    /// The chapters as the book has them in its files. Asked for with every frame, made only when something in it has changed.
    pub fn chapters(&self) -> Rc<[Row]> {
        let Some(book) = &self.book else { return Rc::new([]) };
        self.kept(&self.rows, book, |book| self.list_chapters(book))
    }

    /// The contents, line by line: the chapters, also where one file holds many, and the names of the parts over them.
    pub fn contents(&self) -> Rc<[Row]> {
        let Some(book) = &self.book else { return Rc::new([]) };
        self.kept(&self.list, book, |book| self.list_lines(book, |_| true))
    }

    /// The same without the names over others: what lies on the horizon, one piece beside the other.
    pub fn sections(&self) -> Rc<[Row]> {
        let Some(book) = &self.book else { return Rc::new([]) };
        self.kept(&self.pieces, book, |book| {
            let mut rows = self.list_lines(book, |line| !line.over);
            // What stands before the first name is drawn together with it.
            if let Some(first) = Rc::get_mut(&mut rows).and_then(|rows| rows.first_mut()) {
                first.share = 0.;
            }
            rows
        })
    }

    fn kept(&self, slot: &std::cell::RefCell<Option<Contents>>, book: &Open, make: impl FnOnce(&Open) -> Rc<[Row]>) -> Rc<[Row]> {
        let key = self.key(book);
        if let Some(known) = slot.borrow().as_ref().filter(|known| known.key == key) {
            return known.rows.clone();
        }
        let rows = make(book);
        *slot.borrow_mut() = Some(Contents { key, rows: rows.clone() });
        rows
    }

    fn list_lines(&self, book: &Open, wanted: impl Fn(&Entry) -> bool) -> Rc<[Row]> {
        let (measure, here) = (&book.measure, book.measure.share(self.place));
        let shares: Vec<f32> = book.lines.iter().map(|line| measure.share(line.place)).chain([1.]).collect();
        let before = |place: Place| book.marks.partition_point(|mark| mark.place < place);
        let highest = book.lines.iter().filter(|line| line.over).map(|line| line.level).min();
        let mut part = 0;
        let row = |(n, line): (usize, &Entry)| {
            part += usize::from(line.over && Some(line.level) == highest);
            let end = contents::end_of(&book.lines, n).unwrap_or(measure.end());
            let read = match () {
                _ if self.place >= end => 1.,
                _ if self.place < line.place => 0.,
                _ => ((here - shares[n]) / (shares[n + 1] - shares[n]).max(f32::EPSILON)).clamp(0., 1.),
            };
            let last = n + 1 == book.lines.len();
            wanted(line).then(|| Row {
                place: line.place,
                heading: line.heading.clone(),
                words: line.words,
                minutes: minutes(line.words as f32, self.speed),
                page: if line.place.offset == 0 { self.numbers.number(line.place.chapter, 0) } else { self.at(line.place).page },
                share: shares[n],
                read,
                marks: if last { book.marks.len() } else { before(end) } - before(line.place),
                level: line.level,
                over: line.over,
                part,
            })
        };
        book.lines.iter().enumerate().filter_map(row).collect()
    }

    fn list_chapters(&self, book: &Open) -> Rc<[Row]> {
        let mut marks = vec![0; book.chapters.len()];
        for mark in book.marks.iter() {
            if let Some(count) = marks.get_mut(mark.place.chapter) {
                *count += 1;
            }
        }
        let read = |n: usize| match n.cmp(&self.place.chapter) {
            std::cmp::Ordering::Less => 1.,
            std::cmp::Ordering::Equal => book.measure.within(self.place),
            std::cmp::Ordering::Greater => 0.,
        };
        book.chapters
            .iter()
            .enumerate()
            .map(|(n, c)| Row {
                place: (n, 0).into(),
                heading: c.heading.clone(),
                words: c.words,
                minutes: minutes(c.words as f32, self.speed),
                page: self.numbers.number(n, 0),
                share: c.at,
                read: read(n),
                marks: marks[n],
                level: 0,
                over: false,
                part: 0,
            })
            .collect()
    }

    pub fn marks(&self) -> Rc<[Mark]> {
        self.book.as_ref().map_or_else(|| Rc::new([]) as Rc<[Mark]>, |b| b.marks.clone())
    }

    /// The bookmarks of a page.
    pub fn marks_on<'a>(&'a self, page: &'a Page) -> impl Iterator<Item = &'a Mark> {
        self.book.iter().flat_map(|b| b.marks.iter()).filter(|m| m.place.chapter == page.chapter() && page.holds(m.place.offset))
    }

    /// Takes the bookmarks away that are seen, or sets one at the beginning of the left page.
    pub fn toggle_mark(&mut self, cx: &mut Context<Self>) {
        let Some(seen) = &self.seen else { return };
        let here: Vec<Place> = seen.pages.iter().flat_map(|p| self.marks_on(p).map(|m| m.place)).collect();
        if here.is_empty() {
            self.set_mark(seen.start(), true, cx);
        } else {
            for place in here {
                self.set_mark(place, false, cx);
            }
        }
    }

    pub fn set_mark(&mut self, place: Place, on: bool, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let key = book.key;
        let source = book.texts.chapter(place.chapter);
        let words = if on { letters::beginning(&source.text, &source.title, place.offset) } else { String::new() };
        self.link.clone().mark(key, place, on, words.into(), cx);
        self.marks_changed(cx);
    }

    /// Asks the library for the bookmarks again. Costs nothing when they are the same.
    pub fn marks_changed(&mut self, cx: &mut Context<Self>) {
        let Some(book) = &mut self.book else { return };
        let marks = self.link.marks(book.key, cx);
        if !Rc::ptr_eq(&marks, &book.marks) {
            book.marks = marks;
            cx.notify();
        }
    }

    /// Looks for words in the whole book, in the background; what is found comes chapter after chapter. Nothing for "".
    pub fn search(&mut self, words: &str, cx: &mut Context<Self>) {
        if words.trim() == self.query.as_ref() {
            return;
        }
        self.query = words.trim().to_owned().into();
        self.searching = None;
        let query = Query::new(words).map(Arc::new);
        let (Some(query), Some(book)) = (query, &self.book) else {
            self.hits.clear();
            cx.notify();
            return;
        };
        let (texts, measure) = (book.texts.clone(), Arc::new(book.measure.clone()));
        self.searching = Some(cx.spawn(async move |this, cx| {
            let mut fresh = true;
            let mut from = 0;
            while from < texts.len() {
                let to = (from + 24).min(texts.len());
                let part = {
                    let (texts, measure, query) = (texts.clone(), measure.clone(), query.clone());
                    cx.background_spawn(async move {
                        (from..to).flat_map(|n| query.hits(&texts.chapter(n), n, &measure, search::MOST)).collect::<Vec<_>>()
                    })
                    .await
                };
                from = to;
                let last = from == texts.len();
                let done = this.update(cx, |this, cx| {
                    // What was found for the word before stays until there is something better: the list does not blink.
                    if fresh && (!part.is_empty() || last) {
                        this.hits.clear();
                        fresh = false;
                    }
                    if !part.is_empty() || last {
                        this.hits.extend(part);
                        this.hits.truncate(search::MOST);
                        cx.notify();
                    }
                    let enough = last || this.hits.len() >= search::MOST;
                    if enough {
                        this.searching = None;
                    }
                    enough
                });
                if done.unwrap_or(true) {
                    return;
                }
            }
        }));
        cx.notify();
    }

    pub fn query(&self) -> &SharedString {
        &self.query
    }

    /// In the order of the book.
    pub fn found(&self) -> &[Hit] {
        &self.hits
    }

    pub fn is_searching(&self) -> bool {
        self.searching.is_some()
    }

    /// Index of the first hit after the beginning of the pages that are seen, or of the last one before them.
    pub fn hit_from_here(&self, forward: bool) -> Option<usize> {
        let place = self.seen.as_ref()?.start();
        let n = self.hits.partition_point(|h| h.place() < place);
        if forward { (n < self.hits.len()).then_some(n) } else { n.checked_sub(1) }
    }

    /// Ranges of the found words on a page, for its tints.
    pub fn hits_on(&self, page: &Page) -> Vec<Range<usize>> {
        let from =
            self.hits.partition_point(|h| h.place() < Place { chapter: page.chapter(), offset: page.chars().start }).saturating_sub(1);
        self.hits[from..]
            .iter()
            .take_while(|h| h.chapter <= page.chapter())
            .filter(|h| h.chapter == page.chapter() && h.chars.end > page.chars().start && h.chars.start < page.chars().end)
            .map(|h| h.chars.clone())
            .collect()
    }
}
