//! The words of a book in the hands of a person. Each of them stands there as it always does; under the mouse a quiet ground says that it
//! can be changed, and pressed it becomes a field of the same letters at the same place. Enter or a press beside it keeps what was
//! written, Escape lets it be. Names that the shelf has already are offered below. A word that differs from what the file says has a
//! small arrow back to that.
use super::*;
use crate::{
    book::letters::fold,
    model::{Known, Shelf, Words},
};

/// What can be changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    Series,
    Number,
    Title,
    Author,
    /// One more tag. Those that there are go with a press.
    Tag,
    /// The group of a favourite.
    Category,
}

/// The word that is a field at the moment.
pub struct Edit {
    word: Word,
    field: Entity<Field>,
    /// What is wrong with it.
    wrong: Option<SharedString>,
    /// Names to choose from, and the one that the arrow keys have reached.
    offers: Vec<SharedString>,
    at: Option<usize>,
    _heard: Subscription,
}

/// So many names are offered at once.
const OFFERS: usize = 6;

/// The title of the page in the largest type that has room: size, line, how many lines; and that room.
const TITLE: [(f32, f32, usize); 6] = [(50., 54., 1), (44., 48., 2), (38., 42., 2), (32., 36., 3), (26., 30., 4), (21., 26., 6)];
const TITLE_WIDE: f32 = WORDS.1 - 34.;

/// The title as the page shows it, without what the series says already.
fn shelf_title(kit: &Kit, book: usize, cx: &App) -> SharedString {
    kit.model.read(cx).shelf().books.get(book).map(|book| book.short.clone()).unwrap_or_default()
}

impl Word {
    fn of(self, words: &Words) -> String {
        match self {
            Word::Series => words.series.clone(),
            Word::Number => words.number.clone(),
            Word::Title => words.title.clone(),
            Word::Author => words.author.clone(),
            Word::Tag => String::new(),
            Word::Category => words.category.clone(),
        }
    }

    /// The same words with this one changed.
    fn put(self, words: &mut Words, text: &str) {
        let text = text.trim().to_owned();
        match self {
            // Without a series there is no number in it.
            Word::Series if text.is_empty() => (words.series, words.number) = (text, String::new()),
            Word::Series => words.series = text,
            Word::Number => words.number = text,
            Word::Title => words.title = text,
            Word::Author => words.author = text,
            Word::Tag if text.is_empty() => {}
            Word::Tag if words.tags.trim().is_empty() => words.tags = text,
            Word::Tag => words.tags = format!("{}, {text}", words.tags),
            Word::Category => words.category = text,
        }
    }

    /// The words of the file in the place of these. Series and number belong together, and all tags are one thing.
    fn as_in(self, words: &mut Words, file: &Words) {
        match self {
            Word::Series | Word::Number => (words.series, words.number) = (file.series.clone(), file.number.clone()),
            Word::Title => words.title = file.title.clone(),
            Word::Author => words.author = file.author.clone(),
            Word::Tag => words.tags = file.tags.clone(),
            Word::Category => words.category = file.category.clone(),
        }
    }

    /// What the file says, in one line.
    fn told(self, file: &Words) -> String {
        match self {
            Word::Series | Word::Number if !file.number.is_empty() => listed(&file.series, &file.number).to_string(),
            Word::Tag => file.tags.clone(),
            word => word.of(file),
        }
    }

    /// The words of a book in the order in which they stand on the page; no number without a series, no group for a book that is no favourite.
    fn all(book: &Book) -> impl DoubleEndedIterator<Item = Word> + Clone {
        let (series, favorite) = (book.series.is_some(), book.favorite);
        let all = [Word::Series, Word::Number, Word::Title, Word::Author, Word::Tag, Word::Category];
        all.into_iter().filter(move |word| match word {
            Word::Number => series,
            Word::Category => favorite,
            _ => true,
        })
    }

    /// Where Tab leads from this word, and Shift+Tab: around the page.
    fn next(from: Option<Word>, back: bool, book: &Book) -> Option<Word> {
        let all: Vec<Word> = if back { Self::all(book).rev().collect() } else { Self::all(book).collect() };
        let at = from.and_then(|from| all.iter().position(|word| *word == from)).map_or(0, |at| (at + 1) % all.len());
        all.get(at).copied()
    }

    /// It stands so low on the page that names are offered above it.
    fn is_low(self) -> bool {
        matches!(self, Word::Tag | Word::Category)
    }

    fn known(self, known: &Known) -> &[SharedString] {
        match self {
            Word::Series => &known.series,
            Word::Author => &known.authors,
            Word::Tag => &known.tags,
            Word::Category => &known.categories,
            Word::Number | Word::Title => &[],
        }
    }

    fn hint(self) -> SharedString {
        t(match self {
            Word::Series => "about.hint.series",
            Word::Number => "about.hint.number",
            Word::Title => "about.hint.title",
            Word::Author => "about.hint.author",
            Word::Tag => "about.hint.tag",
            Word::Category => "about.hint.category",
        })
    }

    /// The letters of the word where it stands: face, weight, size, line, colour.
    fn letters(self, c: &Colours) -> (Face, f32, f32, f32, Hsla) {
        match self {
            Word::Series | Word::Number => (Face::Sans, 700., 16., 22., c.soft),
            Word::Title => (Face::Serif, 400., 34., 42., c.title),
            Word::Author => (Face::Sans, 700., 17., 24., c.text),
            Word::Tag => (Face::Sans, 600., 14., 18., c.text),
            Word::Category => (Face::Sans, 600., 15., 20., c.text),
        }
    }

    fn look(self, c: &Colours) -> FieldLook {
        let (face, weight, size, line, ink) = self.letters(c);
        FieldLook { face, weight, size, line, ink, ..field_look(c) }
    }
}

/// Names that begin with these letters, then those that have them somewhere; not what is written already, nor what the book has.
fn offers(known: &[SharedString], asked: &str, had: &[SharedString]) -> Vec<SharedString> {
    let asked = fold(asked.trim());
    let fits = |name: &&SharedString| {
        let name = fold(name);
        name.contains(&asked) && name != asked
    };
    let mut found: Vec<&SharedString> = known.iter().filter(|name| !had.contains(name)).filter(fits).collect();
    found.sort_by_key(|name| !fold(name).starts_with(&asked));
    found.into_iter().take(OFFERS).cloned().collect()
}

/// Between two tags, and the rows that they get beside the description.
const APART: f32 = 6.;
const ROWS: usize = 2;

/// How many of the tags are shown when all of these have room in so many rows: the tags themselves, and after them the one that shows the
/// others and the one that adds another.
fn shown(tags: &[f32], more: f32, add: f32, room: f32) -> usize {
    let fits = |n: usize| {
        let after = [(n < tags.len()).then_some(more), Some(add)];
        let (mut rows, mut x) = (1, 0.);
        for wide in tags[..n].iter().copied().chain(after.into_iter().flatten()) {
            if x > 0. && x + wide > room {
                (rows, x) = (rows + 1, 0.);
            }
            x += wide + APART;
        }
        rows <= ROWS
    };
    (0..=tags.len()).rev().find(|&n| fits(n)).unwrap_or(0)
}

impl About {
    /// A word becomes a field.
    fn begin(&mut self, word: Word, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&book) = self.layer.get() else { return };
        self.keep(window, cx);
        // What cannot be kept has to be put right first.
        if let Some(edit) = &self.edit {
            return edit.field.update(cx, |field, cx| field.focus(window, cx));
        }
        let text = word.of(&self.kit.model.read(cx).words(book));
        let mut look = word.look(&night(book));
        if word == Word::Title {
            // As large as it stands there, as long as its whole name has room in one line: that may be longer than the one on the page.
            let one: Vec<_> = TITLE.iter().map(|&(size, line, _)| (size, line, 1)).collect();
            let shown = Face::Serif.fit(400., &shelf_title(&self.kit, book, cx), TITLE_WIDE, &TITLE, cx).size;
            let fitted = Face::Serif.fit(400., &text, TITLE_WIDE, &one, cx);
            (look.size, look.line) = if fitted.size <= shown { (fitted.size, fitted.line) } else { (shown, shown * 1.08) };
        }
        let field = cx.new(|cx| Field::new(word.hint(), look, cx));
        let heard = cx.subscribe_in(&field, window, Self::on_field);
        field.update(cx, |field, cx| {
            field.set_text(&text, cx);
            field.focus(window, cx);
        });
        self.asks = None;
        self.edit = Some(Edit { word, field, wrong: None, offers: Vec::new(), at: None, _heard: heard });
        // What stands there is chosen and will be written over: everything may take its place.
        self.offer("", cx);
        cx.notify();
    }

    /// Tab leads to the next word, Shift+Tab to the one before. What was written is kept; what cannot be kept holds on to its field.
    pub(super) fn on_tab(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.key != "tab" || keys.modifiers.control || keys.modifiers.alt {
            return;
        }
        let shelf = self.kit.model.read(cx).shelf();
        let Some(book) = self.layer.get().and_then(|&book| shelf.books.get(book)).filter(|book| book.here()) else { return };
        if let Some(word) = Word::next(self.edit.as_ref().map(|edit| edit.word), keys.modifiers.shift, book) {
            self.begin(word, window, cx);
        }
        cx.stop_propagation();
    }

    fn offer(&mut self, asked: &str, cx: &mut Context<Self>) {
        let Some(&book) = self.layer.get() else { return };
        let model = self.kit.model.read(cx);
        let words = model.words(book);
        let Some(edit) = &mut self.edit else { return };
        let had = match edit.word {
            Word::Tag => model.shelf().books.get(book).map(|book| book.tags.clone()).unwrap_or_default(),
            word => vec![word.of(&words).into()],
        };
        (edit.offers, edit.at) = (offers(edit.word.known(&model.known_words()), asked, &had), None);
    }

    fn on_field(&mut self, field: &Entity<Field>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.as_ref().is_none_or(|edit| edit.field != *field) {
            return;
        }
        match event {
            FieldEvent::Changed(text) => {
                self.offer(text, cx);
                if let Some(edit) = &mut self.edit {
                    edit.wrong = None;
                }
            }
            FieldEvent::Down | FieldEvent::Up => {
                if let Some(edit) = &mut self.edit {
                    let last = edit.offers.len().checked_sub(1);
                    edit.at = match (event, edit.at, last) {
                        (_, _, None) => None,
                        (FieldEvent::Down, None, _) => Some(0),
                        (FieldEvent::Down, Some(at), Some(last)) => Some((at + 1).min(last)),
                        (_, Some(at), _) => at.checked_sub(1),
                        (_, None, last) => last,
                    };
                }
            }
            FieldEvent::Enter => {
                let chosen = self.edit.as_ref().and_then(|edit| edit.offers.get(edit.at?).cloned());
                let text = chosen.unwrap_or_else(|| field.read(cx).text());
                self.write(&text, window, cx);
            }
            FieldEvent::Left => self.keep(window, cx),
        }
        cx.notify();
    }

    /// Keeps what stands in the field, and a new tag is asked for after the last one.
    fn write(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(word) = self.edit.as_ref().map(|edit| edit.word) else { return };
        if self.put(word, text, cx) {
            self.leave_word(window, cx);
            if word == Word::Tag && !text.trim().is_empty() {
                self.begin(Word::Tag, window, cx);
            }
        }
    }

    /// The same when somebody goes away from the field, or from the page. What cannot be kept is said beside it.
    pub(super) fn keep(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((word, text)) = self.edit.as_ref().map(|edit| (edit.word, edit.field.read(cx).text())) else { return };
        if self.put(word, &text, cx) || !self.layer.is_open() {
            self.leave_word(window, cx);
        }
    }

    /// True when the words are kept, or are what they were.
    fn put(&mut self, word: Word, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(book) = self.layer.get().copied().or(self.last) else { return true };
        let model = self.kit.model.clone();
        let old = model.read(cx).words(book);
        let mut new = old.clone();
        word.put(&mut new, text);
        if new == old {
            return true;
        }
        let kept = model.update(cx, |model, cx| model.set_words(book, new, cx));
        if let (Err(why), Some(edit)) = (&kept, &mut self.edit) {
            edit.wrong = Some(why.clone());
        }
        cx.notify();
        kept.is_ok()
    }

    /// The field is a word again.
    pub(super) fn leave_word(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.edit.take() {
            edit.field.update(cx, |field, cx| field.leave(window, cx));
            cx.notify();
        }
    }

    // ------------------------------------------------------------------------------------------------ how it looks

    fn edited(&self, word: Word) -> Option<&Edit> {
        self.edit.as_ref().filter(|edit| edit.word == word)
    }

    /// A word where it stands: as it is shown, or its field. `wide`: the width that the field takes; `can`: it can be changed.
    fn word(&self, word: Word, shown: Div, wide: f32, can: bool, c: &Colours, cx: &mut Context<Self>) -> Div {
        // A number stands close behind its word: its ground does not reach over that.
        let air = if word == Word::Number { 3. } else { 8. };
        let upwards = word.is_low();
        let place = div().relative().flex_none().max_w_full().mx(px(-air));
        let Some(edit) = self.edited(word) else {
            let ground = c.quiet.opacity(0.13);
            let shown = div().id(("word", word as usize)).max_w_full().px(px(air)).rounded(px(8.)).child(shown);
            return place.child(if can {
                shown
                    .cursor_text()
                    .hover(move |s| s.bg(ground))
                    .when(word != Word::Tag, |shown| shown.tooltip(hint(t("about.change"), c)))
                    .on_click(cx.listener(move |this, _, window, cx| this.begin(word, window, cx)))
                    .into_any_element()
            } else {
                shown.into_any_element()
            });
        };
        let wrong = edit.wrong.clone().map(|why| {
            let why = say(600., 14., 18., why).text_color(c.lamp);
            // It lies over what stands below: nothing moves because of it.
            let sheet = sheet(c).rounded(px(10.)).px(px(12.)).py(px(7.)).max_w(px(WORDS.1)).child(why);
            self.over(sheet.w(px(300.)), upwards)
        });
        let list = (!edit.offers.is_empty() && edit.wrong.is_none()).then(|| {
            let row = |(i, name): (usize, &SharedString)| {
                let (well, text) = (c.well, name.clone());
                let row = div().id(("offer", i)).h(px(30.)).px(px(10.)).rounded(px(7.)).flex().items_center().cursor_pointer();
                row.hover(move |s| s.bg(well))
                    .when(edit.at == Some(i), |row| row.bg(well))
                    .child(say(600., 15., 18., name.clone()).truncate())
                    // With the press itself: the click would find the field gone.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            this.write(&text, window, cx);
                        }),
                    )
            };
            let names: Vec<_> = edit.offers.iter().enumerate().map(row).collect();
            self.over(sheet(c).rounded(px(12.)).p(px(4.)).w(px(wide.clamp(200., 320.))).children(names), upwards)
        });
        place
            .child(
                div()
                    .relative()
                    .w(px(wide + 2. * air))
                    .max_w_full()
                    .px(px(air))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .bg(c.floor.opacity(0.85))
                    .child(edit.field.clone())
                    // The line under it takes no room: the word stands where it stood.
                    .child(div().absolute().left_0().bottom_0().w_full().h(px(2.)).bg(match edit.wrong {
                        Some(_) => c.lamp,
                        None => c.lamp.opacity(0.55),
                    })),
            )
            .children(list)
            .children(wrong)
    }

    /// Something under or above the field, over everything else of the page.
    fn over(&self, sheet: Div, upwards: bool) -> impl IntoElement + use<> {
        let place = div().absolute().left_0().occlude().child(sheet);
        let place = if upwards { place.bottom(relative(1.)).pb(px(5.)) } else { place.top(relative(1.)).pt(px(5.)) };
        deferred(place).with_priority(crate::ui::layer::order::LAYER + 1)
    }

    /// The arrow back to what the file says, for a word that is another one now.
    fn as_in_file(&self, word: Word, index: usize, c: &Colours, cx: &App) -> Option<Stateful<Div>> {
        let model = self.kit.model.read(cx);
        let (words, file) = (model.words(index), model.words_in_file(index));
        let mut same = words.clone();
        word.as_in(&mut same, &file);
        if same == words {
            return None;
        }
        let told = word.told(&file);
        let told = if told.trim().is_empty() { t("about.in.file.none") } else { fill("about.in.file", &[("words", &told)]) };
        let model = self.kit.model.clone();
        Some(round_button(("file-says", word as usize), RETURN, 26., c).tooltip(hint(told, c)).on_click(move |_, _, cx| {
            let words = same.clone();
            model.update(cx, |model, cx| {
                if let Err(why) = model.set_words(index, words, cx) {
                    eprintln!("words of the file: {why}");
                }
            });
        }))
    }

    /// Series and number, title, author.
    pub(super) fn names(&self, index: usize, book: &Book, shelf: &Shelf, c: &Colours, cx: &mut Context<Self>) -> Div {
        let can = book.here();
        let small = |text: SharedString, colour: Hsla| say(700., 16., 22., text).text_color(colour).truncate();
        let mut line = div().flex().items_center().h(px(24.)).pr(px(26.));
        // The room of the whole line belongs to the name of the series while it is written.
        let writes = self.edited(Word::Series).is_some();
        line = match &book.series {
            Some(series) if !writes => {
                let name = self.word(Word::Series, small(series.clone(), c.soft), WORDS.1 - 60., can, c, cx);
                // Some languages have a word behind the number too.
                let (unit, after) = match book.unit {
                    Unit::Volume => (t("about.unit.volume"), t("about.unit.volume.after")),
                    Unit::Book => (t("about.unit.book"), t("about.unit.book.after")),
                };
                let number = book.number.map_or_else(|| t("about.number.none"), numbers::decimal);
                let known = book.number.is_some();
                let number = self.word(Word::Number, small(number, if known { c.soft } else { c.quiet }), 34., can, c, cx);
                // How many of the series are known here. Somebody may have the seventh volume and only three of them.
                let of = shelf.series(index).len();
                let counts = of > 1 && book.number.is_none_or(|number| number <= of as f32);
                line.child(name.flex_shrink(1.).min_w_0())
                    .child(small(unit, c.soft).flex_none())
                    .child(number.ml(px(2.)).mr(px(2.)))
                    .children((known && !after.is_empty()).then(|| small(after, c.soft).flex_none()))
                    .children(counts.then(|| small(fill("about.of", &[("n", &of.to_string())]), c.soft).flex_none()))
            }
            None if !writes && !can => line.child(small(sentence(&state_words(book)), c.soft)),
            _ => line.child(self.word(Word::Series, small(t("about.no.series.one"), c.quiet), WORDS.1 - 40., can, c, cx)),
        };
        let line = line.children(self.as_in_file(Word::Series, index, c, cx));
        let fitted = Face::Serif.fit(400., &book.short, TITLE_WIDE, &TITLE, cx);
        // While the title is written the page below stays where it is.
        let high = fitted.line * fitted.lines.len() as f32;
        let title = self.word(Word::Title, fitted.show(Face::Serif, 400.).text_color(c.title).ml(px(-1.)), WORDS.1 - 34., can, c, cx);
        let back = self.as_in_file(Word::Title, index, c, cx);
        let title = div().min_h(px(high)).mt(px(3.)).flex().items_center().gap(px(10.)).child(title).children(back);
        let nobody = book.author.trim().is_empty();
        let author = if nobody { t("about.no.author") } else { book.author.clone() };
        let author = say(700., 17., 24., author).text_color(if nobody { c.quiet } else { c.text }).truncate();
        let author = self.word(Word::Author, author, WORDS.1 - 40., can, c, cx);
        let back = self.as_in_file(Word::Author, index, c, cx);
        let author = div().mt(px(4.)).flex().items_center().gap(px(10.)).child(author).children(back);
        div().flex_none().child(line).child(title).child(author)
    }

    /// Tags: a press on one finds all books that have it, its cross takes it away, the last place adds one. As many as have room, and a way
    /// to the others.
    pub(super) fn tags(&self, index: usize, book: &Book, c: &Colours, cx: &mut Context<Self>) -> Div {
        let can = book.here();
        let tag = |(i, tag): (usize, &SharedString)| {
            let (words, gone) = (tag.clone(), tag.clone());
            let (well, text) = (c.well, c.text);
            let cross = can.then(|| {
                div()
                    .id(("away", i))
                    .size(px(20.))
                    .mr(px(-6.))
                    .rounded(px(10.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(0.45)
                    .hover(|s| s.opacity(1.))
                    .child(glyph(CROSS, 12.))
                    .tooltip(hint(t("about.tag.off"), c))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.drop_tag(index, &gone, cx);
                    }))
            });
            div()
                .id(("tag", i))
                .h(px(28.))
                .px(px(11.))
                .gap(px(4.))
                .flex_none()
                .max_w(px(220.))
                .rounded(px(14.))
                .border_1()
                .border_color(c.soft.opacity(0.4))
                .text_color(c.soft)
                .cursor_pointer()
                .hover(move |s| s.bg(well).text_color(text))
                .flex()
                .items_center()
                .child(say(600., 14., 18., tag.clone()).truncate())
                .children(cross)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.close(window, cx);
                    cx.emit(Asked::Find(words.clone()));
                }))
        };
        let writes = self.edited(Word::Tag).is_some();
        let count = if self.all_tags {
            book.tags.len()
        } else {
            let wide = |text: &str| Face::Sans.width(600., text, cx) * 14.;
            let widths: Vec<f32> = book.tags.iter().map(|tag| (wide(tag) + if can { 43. } else { 25. }).min(220.)).collect();
            shown(&widths, wide(&t("about.tags.more")) + 40., if writes { 190. } else { 64. }, WORDS.1)
        };
        let others = book.tags.len() - count;
        let more = (others > 0 || self.all_tags).then(|| {
            let words = if self.all_tags { t("about.tags.less") } else { fill("about.tags.more", &[("n", &others.to_string())]) };
            pill("tags", words, c).h(px(28.)).px(px(12.)).rounded(px(14.)).on_click(cx.listener(|this, _, _, cx| {
                this.all_tags = !this.all_tags;
                this.text.set_offset(Point::default());
                cx.notify();
            }))
        });
        let tags: Vec<_> = book.tags.iter().take(count).enumerate().map(tag).collect();
        let add = can.then(|| {
            let words = div().h(px(28.)).flex().items_center().gap(px(5.)).text_color(c.quiet);
            let words = words.child(glyph(PLUS, 14.)).child(say(600., 14., 18., t("about.tag.add")).whitespace_nowrap());
            self.word(Word::Tag, words, 170., true, c, cx).ml(px(0.))
        });
        let back = self.as_in_file(Word::Tag, index, c, cx);
        let row = div().flex_none().flex().flex_wrap().items_center().gap(px(APART));
        // Among fifty nobody looks for the way back at their end.
        let row =
            if self.all_tags { row.children(more).children(add).children(tags) } else { row.children(tags).children(more).children(add) };
        row.children(back)
    }

    fn drop_tag(&mut self, index: usize, tag: &str, cx: &mut Context<Self>) {
        let left = self.kit.model.read(cx).shelf().books.get(index).map(|book| {
            let tags: Vec<&str> = book.tags.iter().map(|tag| tag.as_ref()).filter(|other| *other != tag).collect();
            tags.join(", ")
        });
        let Some(tags) = left else { return };
        self.kit.model.update(cx, |model, cx| {
            let words = Words { tags, ..model.words(index) };
            if let Err(why) = model.set_words(index, words, cx) {
                eprintln!("a tag less: {why}");
            }
        });
    }

    /// The group of a favourite, under its heart.
    pub(super) fn category(&self, index: usize, c: &Colours, cx: &mut Context<Self>) -> Div {
        let group = self.kit.model.read(cx).words(index).category;
        let none = group.trim().is_empty();
        let name: SharedString = if none { t("about.category.none") } else { group.into() };
        let name = say(600., 15., 20., name).text_color(if none { c.quiet } else { c.text }).truncate();
        let word = self.word(Word::Category, name, 180., true, c, cx);
        at(EDGE, EDGE + COVER.1 + 54.)
            .w(px(COVER.0))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(say(600., 15., 20., t("about.category")).text_color(c.quiet).whitespace_nowrap())
            .child(word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(all: &[&'static str]) -> Vec<SharedString> {
        all.iter().map(|name| SharedString::from(*name)).collect()
    }

    #[test]
    fn known_names_are_offered_the_nearest_first() {
        let known = names(&["Coast", "Far coast", "Hills", "Ocean"]);
        assert_eq!(offers(&known, "coa", &[]), names(&["Coast", "Far coast"]));
        // What stands there already, or what the book has, says nothing new.
        assert_eq!(offers(&known, "coast", &[]), names(&["Far coast"]));
        assert_eq!(offers(&known, "", &names(&["Hills"])), names(&["Coast", "Far coast", "Ocean"]));
        assert!(offers(&known, "xyz", &[]).is_empty());
        let many: Vec<SharedString> = (0..20).map(|i| format!("name {i}").into()).collect();
        assert_eq!(offers(&many, "NAME", &[]).len(), OFFERS);
    }

    #[test]
    fn tab_leads_around_the_page() {
        let lone = Book::default();
        let whole = Book { series: Some("Coast".into()), favorite: true, ..Book::default() };
        let way = |book: &Book, back: bool| {
            let mut word = None;
            (0..7).map(|_| *word.insert(Word::next(word, back, book).unwrap())).collect::<Vec<_>>()
        };
        use Word::*;
        assert_eq!(way(&whole, false), [Series, Number, Title, Author, Tag, Category, Series]);
        assert_eq!(way(&whole, true), [Category, Tag, Author, Title, Number, Series, Category]);
        assert_eq!(way(&lone, false), [Series, Title, Author, Tag, Series, Title, Author]);
    }

    #[test]
    fn many_tags_get_two_rows() {
        // Three have room in a row, and in the second one the two that lead on.
        assert_eq!(shown(&[90.; 3], 60., 50., 400.), 3);
        assert_eq!(shown(&[90.; 50], 60., 50., 400.), 6);
        assert_eq!((shown(&[], 60., 50., 400.), shown(&[500.; 4], 60., 50., 400.)), (0, 1));
    }

    #[test]
    fn one_word_changes_and_the_others_stay() {
        let mut words = Words { series: "Coast".into(), number: "3".into(), tags: "sea".into(), ..Words::default() };
        Word::Tag.put(&mut words, " night, wind ");
        Word::Tag.put(&mut words, "  ");
        assert_eq!((words.tags.as_str(), Word::Tag.of(&words)), ("sea, night, wind", String::new()));
        Word::Title.put(&mut words, " The lamp ");
        assert_eq!((words.title.as_str(), words.number.as_str()), ("The lamp", "3"));
        // A book that leaves its series has no number either.
        Word::Series.put(&mut words, "");
        assert_eq!((words.series.as_str(), words.number.as_str()), ("", ""));
        // Back to the file: one thing at a time.
        let file = Words { title: "A lamp".into(), series: "Coast".into(), number: "2,5".into(), ..Words::default() };
        Word::Series.as_in(&mut words, &file);
        assert_eq!((words.series.as_str(), words.number.as_str(), words.title.as_str()), ("Coast", "2,5", "The lamp"));
        assert_eq!((Word::Series.told(&file), Word::Title.told(&file)), ("Coast, 2,5".to_owned(), "A lamp".to_owned()));
        let mut bare = Words::default();
        Word::Tag.put(&mut bare, "sea");
        assert_eq!(bare.tags, "sea");
    }
}
