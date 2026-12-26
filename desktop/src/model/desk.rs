//! The model without the window: the shelf in the memory, what is counted, and what goes to the disk. No call here waits for a
//! file; what takes time is handed out as work for the background (`work`, `import`), and what others have written into the shelf comes
//! back with `refresh`.
use super::{
    about::{Away, Elsewhere, Facts, FileFacts, Known, Words},
    arrange::{self, Counts, Item, Section, View},
    clock::{self, Moment},
    ends::{self, Ends, Read},
    fresh::{self, Fresh, Stranger},
    index::{self, Counted, Index},
    keeper::{self, Change, Keeper},
    ledger::{self, BookDays, Device, Ledger, Piece, Report, Today},
    places::{Came, Left, Places},
    shelf::{Book, Shelf, State},
    store::{CloudBook, Loaded, Plan, Settings},
    texts::Texts,
};
use crate::{
    book::{Chapter, Mark, Place, Unit, heading, letters::fold, titles},
    ui::t,
};
use gpui::SharedString;
use orbit_core::{
    books::{self, NO_AUTHOR, TocEntry},
    catalog::{Card, Edits, natural},
    history::{History, Span, Streak},
    progress::Progress,
    sample,
    shelf::{self as core, Entry},
    trouble::Trouble,
};
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Devices of an example. Their hours are kept apart from those of this computer, which really counts.
const EXAMPLE: [&str; 3] = ["phone-example", "tablet-example", "computer-example"];
/// Ids of books that are not here yet begin with this and go on with the name of the file.
const CLOUD: &str = "cloud-";

/// The book that is read: the one that was read last of those that are here, otherwise one that can be fetched.
fn latest(books: &[Book]) -> Option<usize> {
    let of = |wanted: fn(&Book) -> bool| (0..books.len()).filter(move |&i| wanted(&books[i]));
    let here = of(Book::here).max_by_key(|&i| (books[i].state == State::Reading, books[i].read_at, std::cmp::Reverse(i)));
    here.or_else(|| of(|book| book.state == State::Cloud).next())
}

/// Series and number as the file or the reader gives them, before the titles are asked.
#[derive(Clone, Default, PartialEq)]
struct Given {
    series: Option<String>,
    number: Option<f32>,
}

pub struct Desk {
    folder: PathBuf,
    shelf: Rc<Shelf>,
    given: Vec<Given>,
    ledger: Ledger,
    index: Index,
    /// Contents of the books that are here, by id.
    tocs: HashMap<String, Arc<[TocEntry]>>,
    /// What the files and the reader say about the books, by index; books that are gone have none.
    facts: HashMap<usize, Facts>,
    /// The books that lie somewhere else, by index.
    away: BTreeMap<usize, CloudBook>,
    /// When a book was opened or a page turned here last.
    acted: u64,
    /// The places of all devices, and whether the reader has the current book before his eyes.
    places: Places,
    shown: bool,
    /// When books were read to their end.
    ends: Ends,
    /// What the exchange calls a book, folded, by index: another copy of it may have another title in its file.
    called: HashMap<usize, String>,
    settings: Settings,
    keeper: Keeper,
    /// The books as `arrange` wants them, made when it is asked for the first time after a change.
    items: OnceCell<Vec<Item>>,
    /// Books whose words are only guessed yet.
    uncounted: Vec<Entry>,
}

/// Work for the background: a book whose chapters are to be counted, or marks without their first words.
pub struct Work {
    pub id: String,
    pub texts: Texts,
    pub entry: Option<Entry>,
    pub marks: Vec<Place>,
}

impl Work {
    /// Reads the text. Only off the main thread.
    pub fn run(self) -> Done {
        let counted = self.entry.as_ref().map(|entry| Counted::of(&self.texts, entry));
        let marks = self.marks.iter().map(|&place| (place, index::beginning(&self.texts, place)));
        Done { id: self.id, counted, marks: marks.collect() }
    }
}

/// Does as much of the work as there is time for, at least one piece, and gives back the rest.
pub fn some_of(mut work: std::vec::IntoIter<Work>, time: Duration) -> (Vec<Done>, std::vec::IntoIter<Work>) {
    let begun = Instant::now();
    let mut done = Vec::new();
    for next in work.by_ref() {
        done.push(next.run());
        if begun.elapsed() >= time {
            break;
        }
    }
    (done, work)
}

pub struct Done {
    id: String,
    counted: Option<Counted>,
    marks: Vec<(Place, String)>,
}

/// A book that was brought onto the shelf on the disk, or read anew there.
pub struct Import {
    entry: Entry,
    card: Card,
    place: Option<Progress>,
    counted: Counted,
}

/// Adds a book file to the shelf on the disk and counts it. Takes seconds for a big file: only for the background.
pub fn import(shelf: &Mutex<core::Shelf>, folder: &Path, file: &Path) -> Result<Import, Trouble> {
    let bytes = books::source_bytes(file)?;
    let name = file.file_name().and_then(|name| name.to_str()).unwrap_or("book");
    // Not while the shelf is held: the pages that are turned meanwhile get to the disk, and a file on which the parser breaks holds nothing
    // and nobody.
    let entry = core::Shelf::add_beside(shelf, name, &bytes)?;
    let id = entry.id.clone();
    keeper::with(shelf, |shelf| {
        // One that is known already keeps the file it has.
        if (entry.editions.is_empty() || entry.file_id() == books::digest(&bytes))
            && shelf.book(&id)?.original.as_ref().is_none_or(|known| !Path::new(known).is_file()) {
            shelf.set_original(&id, Some(file))?;
        }
        Ok::<_, Trouble>(())
    })?;
    arrived(shelf, folder, &id)
}

/// A book that is on the shelf on the disk already, however it came there. For the background: its words are counted.
pub fn arrived(shelf: &Mutex<core::Shelf>, folder: &Path, id: &str) -> Result<Import, Trouble> {
    let (entry, card, place) = keeper::with(shelf, |shelf| {
        let entry = shelf.book(id)?.clone();
        let card = shelf.cards().into_iter().find(|card| card.id == id).ok_or("book without a card")?;
        Ok::<_, Trouble>((entry, card, shelf.progress(id).cloned()))
    })?;
    let counted = Counted::of(&Texts::new(folder, id), &entry);
    Ok(Import { entry, card, place, counted })
}

/// What a round of the exchange has brought, by the index of the book.
#[derive(Default, Debug)]
pub struct News {
    /// Something is to be drawn anew.
    pub changed: bool,
    /// Newer places. The book is there already, or somebody is asked about it.
    pub places: Vec<(usize, Elsewhere)>,
    /// Those of them that a reader has to go to who has the book open.
    pub goes: Vec<(usize, Place)>,
    /// Another book than the present one was read there, later than anything was done here.
    pub newer: Option<usize>,
}

fn chapters(entry: &Entry, counted: Option<&Counted>) -> Rc<[Chapter]> {
    let words = |i: usize, chars: usize| counted.map_or_else(|| index::guess(chars), |counted| counted.words[i]);
    let list = entry.chapters.iter().enumerate();
    Chapter::list(list.map(|(i, chapter)| (heading(&chapter.title), chapter.length, words(i, chapter.length))))
}

fn texts(list: &[String]) -> Vec<SharedString> {
    list.iter().map(|text| text.clone().into()).collect()
}

fn book_here(folder: &Path, entry: &Entry, card: &Card, place: Option<&Progress>, counted: Option<&Counted>) -> Book {
    let counted = counted.filter(|counted| counted.fits(entry));
    let mut book = Book {
        id: entry.id.clone(),
        title: card.title.trim().to_owned().into(),
        author: author(&card.author),
        cover: entry.cover.as_ref().map(|file| Texts::new(folder, &entry.id).picture_file(file)),
        stars: card.rating,
        favorite: card.favorite,
        tags: texts(&card.tags),
        description: flowing(entry.edits.description.as_ref().unwrap_or(&entry.description)).into(),
        added: card.added,
        read_at: card.read_at,
        missing: entry.missing,
        format: entry.format.clone().into(),
        ..Book::default()
    };
    book.set_chapters(chapters(entry, counted), &entry.toc);
    book.marks = marks(&book, place.map(|p| p.bookmarks.as_slice()).unwrap_or_default(), counted);
    book.go(place.map_or(Place::default(), fresh::place_of));
    book
}

fn marks(book: &Book, places: &[(usize, usize)], counted: Option<&Counted>) -> Rc<[Mark]> {
    let words = |place: Place| counted.and_then(|counted| counted.beginning(place)).unwrap_or_default().to_owned().into();
    let mark = |place: Place| Mark { place, share: book.measure.share(place), words: words(place) };
    places.iter().map(|&place| mark(place.into())).collect()
}

/// The id of a book that is not here: its own when that is known, otherwise one made of the name of its file.
fn away_id(away: &CloudBook) -> String {
    away.id.clone().unwrap_or_else(|| format!("{CLOUD}{}", away.file))
}

fn book_away(folder: &Path, away: &CloudBook, facts: &Facts) -> Book {
    let mut book = Book {
        id: away_id(away),
        cover: away.cover.as_ref().map(|file| folder.join("cloud").join(file)),
        state: State::Cloud,
        away: Some(away.lies()),
        description: flowing(facts.edits.description.as_ref().unwrap_or(&facts.description)).into(),
        ..Book::default()
    };
    put_names(&mut book, &facts.card());
    book
}

/// Writes over what is set in the others.
fn write_over(known: &mut Edits, edits: &Edits) {
    let new = edits.clone();
    known.title = new.title.or(known.title.take());
    known.author = new.author.or(known.author.take());
    known.series = new.series.or(known.series.take());
    known.series_index = new.series_index.or(known.series_index);
    known.tags = new.tags.or(known.tags.take());
    if !new.category.is_empty() {
        known.category = new.category;
    }
    known.favorite |= new.favorite;
    known.rating = if new.rating > 0 { new.rating } else { known.rating };
}

/// The core has a sentence for a file that names nobody. Such a book has no author here.
fn author(name: &str) -> SharedString {
    Some(name.trim()).filter(|name| *name != NO_AUTHOR).unwrap_or_default().to_owned().into()
}

/// Gives a book the names of its card. Series and number come with `name_books`.
fn put_names(book: &mut Book, card: &Card) {
    (book.title, book.author) = (card.title.trim().to_owned().into(), author(&card.author));
    (book.stars, book.favorite, book.tags) = (card.rating, card.favorite, texts(&card.tags));
}

/// A book that left hours of reading behind and nothing else.
fn book_gone(stranger: &Stranger) -> Book {
    let title: SharedString = stranger.title.clone().map_or_else(|| t("model.gone"), Into::into);
    Book {
        id: stranger.id.clone(),
        short: title.clone(),
        title,
        author: author(stranger.author.as_deref().unwrap_or_default()),
        cover: stranger.cover.clone(),
        state: State::Gone,
        percent: stranger.percent,
        ..Book::default()
    }
}

/// The book of which this one, which is not on the shelf any more, was a copy: the same title, as the shelf or the exchange knows it, and no
/// other author. One that is here rather than one that is gone as well.
fn same_book(stranger: &Stranger, books: &[Book], called: &HashMap<usize, String>) -> Option<usize> {
    let title = fold(stranger.title.as_ref()?.trim());
    let by = fold(&author(stranger.author.as_deref().unwrap_or_default()));
    let same = |(index, book): &(usize, &Book)| {
        let named = fold(book.title.trim()) == title || called.get(index) == Some(&title);
        named && (by.is_empty() || book.author.is_empty() || fold(&book.author) == by)
    };
    let found = books.iter().enumerate().filter(same);
    found
        .min_by_key(|(_, book)| [State::Cloud, State::Gone].iter().position(|state| *state == book.state).map_or(0, |n| n + 1))
        .map(|(i, _)| i)
}

/// The core breaks the lines of a description for a screen of text; a window breaks them itself. Paragraphs stay. A space that was
/// lost between two sentences is put back.
fn flowing(text: &str) -> String {
    let paragraphs = text.split("\n\n").map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty());
    let mut out = String::new();
    for paragraph in paragraphs {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let chars: Vec<char> = paragraph.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            out.push(c);
            let around =
                i > 1 && chars[i - 1].is_lowercase() && chars[i - 2].is_lowercase() && chars.get(i + 1).is_some_and(|c| c.is_uppercase());
            if around && matches!(c, '.' | '!' | '?' | '\u{2026}') {
                out.push(' ');
            }
        }
    }
    out
}

/// Gives the books their series, numbers and short titles. Where the files say nothing about a series the titles do: "Coast.
/// Volume 4. The box". Books whose titles begin alike belong together, also when the reader named the series of one of them.
fn name_books(books: &mut [Book], given: &[Given]) {
    let parts: Vec<_> = books.iter().map(|book| titles::parts(&book.title)).collect();
    let mut named: HashMap<String, String> = HashMap::new();
    for (given, parts) in given.iter().zip(&parts) {
        if let (Some(series), Some(parts)) = (&given.series, parts)
            && !parts.series.is_empty()
            && given.number.is_none_or(|n| n == parts.number)
        {
            named.entry(fold(&parts.series)).or_insert_with(|| series.clone());
        }
    }
    for ((book, given), parts) in books.iter_mut().zip(given).zip(&parts) {
        let told = parts.as_ref().filter(|parts| !parts.series.is_empty());
        let series = given.series.clone().or_else(|| told.map(|parts| named.get(&fold(&parts.series)).unwrap_or(&parts.series).clone()));
        book.number = series.as_ref().and(given.number.or(parts.as_ref().map(|parts| parts.number)));
        book.short = titles::short(&book.title, series.as_deref(), book.number).into();
        book.series = series.map(Into::into);
    }
    // One "volume" makes volumes of all parts of a series.
    let volumes: Vec<SharedString> = books
        .iter()
        .zip(&parts)
        .filter(|(_, parts)| parts.as_ref().is_some_and(|parts| parts.unit == Unit::Volume))
        .filter_map(|(book, _)| book.series.clone())
        .collect();
    for book in books {
        book.unit = if book.series.as_ref().is_some_and(|series| volumes.contains(series)) { Unit::Volume } else { Unit::Book };
    }
}

fn invented(plans: &[Plan], now: Moment) -> History {
    let plans: Vec<sample::Plan> =
        plans.iter().map(|plan| sample::Plan { id: &plan.id, words: plan.words, percent: plan.percent }).collect();
    if plans.is_empty() { History::new() } else { sample::reading(&plans, EXAMPLE, now.date, now.seconds / 3600) }
}

impl Desk {
    pub fn new(loaded: Loaded, now: Moment) -> Self {
        let Loaded { folder, shelf, index, cloud, settings, live, invented: plans, left, ends } = loaded;
        let mut ledger = Ledger::new(
            shelf.history().clone(),
            shelf.all_statistics(),
            invented(&plans, now),
            shelf.device(),
            settings.devices.clone(),
            live,
        );

        let mut list: Vec<(Book, Given, Facts, Option<CloudBook>)> = Vec::new();
        let mut uncounted = Vec::new();
        let (mut names, mut tocs) = (BTreeSet::new(), HashMap::new());
        for card in shelf.cards() {
            let Ok(entry) = shelf.book(&card.id) else { continue };
            let counted = index.get(&card.id);
            if !counted.is_some_and(|counted| counted.fits(entry)) {
                uncounted.push(entry.clone());
            }
            names.extend(shelf.dropbox_name(&card.id).map(|name| fold(&name)));
            names.insert(card.id.clone());
            names.extend(entry.dropbox_hash.clone().into_iter().chain(entry.editions.iter().cloned()));
            tocs.insert(card.id.clone(), entry.toc.clone().into());
            let book = book_here(&folder, entry, &card, shelf.progress(&card.id), counted);
            list.push((book, Given { series: card.series, number: card.series_index }, Facts::of(&folder, entry), None));
        }
        for away in cloud.into_iter().map(CloudBook::settled) {
            // The contents tell a book from another one with the same name; what an older version noted has only the name.
            let known = [away.hash.clone(), away.id.clone()].into_iter().flatten().collect::<Vec<_>>();
            let known = if known.is_empty() { vec![fold(&away.file)] } else { known };
            if known.iter().any(|name| names.contains(name)) {
                continue;
            }
            let facts = Facts::of_away(&away);
            let card = facts.card();
            list.push((book_away(&folder, &away, &facts), Given { series: card.series, number: card.series_index }, facts, Some(away)));
        }
        let (mut books, mut given, mut told) = (Vec::new(), Vec::new(), Vec::new());
        for (book, series, facts, away) in list {
            books.push(book);
            given.push(series);
            told.push((facts, away));
        }
        name_books(&mut books, &given);
        // The order on the disk is that of the ids and says nothing: series by name and number, then the other books.
        let mut order: Vec<usize> = (0..books.len()).collect();
        let name = |book: &Book| book.series.clone().unwrap_or_else(|| book.title.clone());
        order.sort_by(|&a, &b| {
            let (a, b) = (&books[a], &books[b]);
            natural(&name(a), &name(b))
                .then(a.number.unwrap_or(0.).total_cmp(&b.number.unwrap_or(0.)))
                .then_with(|| natural(&a.title, &b.title))
        });
        books = order.iter().map(|&i| std::mem::take(&mut books[i])).collect();
        given = order.iter().map(|&i| std::mem::take(&mut given[i])).collect();
        let (mut facts, mut away, mut places) = (HashMap::new(), BTreeMap::new(), Places::default());
        let waits = shelf.unsure_pages();
        // When a book was opened or a page turned here last.
        let mut acted = shelf.last_opened_at();
        // The core notes a place of Moon+ Reader as one of its own, though somebody has read there.
        let is_own = |record: &Progress| {
            let link = shelf.moon_links().get(&record.book_id);
            let from_moon = link.is_some_and(|link| !link.by_orbit && link.agreed == Some(record.updated_at));
            record.device == shelf.device() && !from_moon
        };
        for (index, &i) in order.iter().enumerate() {
            let (told, lies) = std::mem::take(&mut told[i]);
            // A page that was read here later than the place on the disk still waits for an answer: the window begins there, and asks again.
            let from_elsewhere =
                |left: &&Left| shelf.last_record(&books[index].id).is_some_and(|there| !is_own(there) && left.read_at > there.updated_at);
            let waits_here =
                left.get(&books[index].id).filter(|left| left.revision == told.revision && books[index].here()).filter(from_elsewhere);
            if let Some(left) = waits_here {
                let page = books[index].measure.clamp((left.chapter, left.offset).into());
                books[index].go(page);
            }
            let book = &books[index];
            ledger.learn(&book.id);
            if let (Some(left), Some(record)) = (waits_here, shelf.last_record(&book.id)) {
                let place = book.measure.clamp(fresh::place_of(record));
                let from = fresh::kind_of(&record.device, shelf.device(), &settings);
                acted = acted.max(left.read_at);
                places.asks(index, Elsewhere { place, share: book.measure.share(place), from, at: record.updated_at }, left.read_at);
            } else if book.here() {
                places.know(index, book.place);
                if let Some(own) = shelf.last_record(&book.id).filter(|record| is_own(record)) {
                    let read_at = waits.get(&book.id).copied().unwrap_or(own.updated_at);
                    acted = acted.max(read_at);
                    places.read(index, read_at);
                }
                let left = left.get(&book.id).filter(|left| left.revision == told.revision);
                let left = left.map(|left| (book.measure.clamp((left.chapter, left.offset).into()), left.jumped, left.pages));
                left.filter(|left| left.0 != book.place)
                    .into_iter()
                    .for_each(|(left, jumped, pages)| places.was(index, left, jumped, pages));
            }
            facts.insert(index, told);
            away.extend(lies.map(|lies| (index, lies)));
        }
        let name = |id: &str| shelf.last_record(id).map(|record| fold(record.title.trim())).filter(|title| !title.is_empty());
        let mut called: HashMap<usize, String> =
            books.iter().enumerate().filter_map(|(index, book): (usize, &Book)| Some((index, name(&book.id)?))).collect();
        let mut copies = Vec::new();
        for id in ledger.strangers() {
            let stranger = Stranger::of(&folder, &shelf, &id);
            if let Some(book) = same_book(&stranger, &books, &called) {
                copies.push((id, book));
                continue;
            }
            called.extend(name(&id).map(|title| (ledger.learn(&id), title)));
            ledger.learn(&id);
            books.push(book_gone(&stranger));
            given.push(Given::default());
        }
        ledger.join(copies);
        for book in &mut books {
            // Hours may tell of later reading than the place, on a device that was not asked yet. The hours of an example hold
            // for its books until these are really read: the days in the statistics and on the shelf have to agree.
            let hour = ledger.last_hour(&book.id).map_or(0, clock::end_of);
            let invented = plans.iter().any(|plan| plan.id == book.id) && book.read_at <= settings.synced_at;
            book.read_at = if invented { hour } else { book.read_at.max(hour) };
        }
        // He comes with the book that he read last on another device, unless something was done here since.
        let newer = |index: usize| {
            let record = shelf.last_record(&books[index].id).filter(|_| books[index].here() && books[index].state == State::Reading)?;
            (!is_own(record) && record.updated_at > acted).then_some((record.updated_at, index))
        };
        let newer = (0..books.len()).filter_map(newer).max().map(|(_, index)| index);
        let last = || shelf.last_book().and_then(|id| ledger.index(id));
        let current = newer.or_else(last).or_else(|| latest(&books)).unwrap_or(0);

        let shelf_seen = Shelf { books, current, words_per_minute: 0 };
        let mut desk = Self {
            keeper: Keeper::start(shelf),
            folder,
            shelf: Rc::new(shelf_seen),
            given,
            ledger,
            index,
            tocs,
            facts,
            away,
            places,
            acted,
            shown: false,
            ends,
            called,
            settings,
            items: OnceCell::new(),
            uncounted,
        };
        desk.time();
        desk
    }

    pub fn shelf(&self) -> Rc<Shelf> {
        self.shelf.clone()
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn keeper(&self) -> &Keeper {
        &self.keeper
    }

    /// The shelf to be changed: whoever holds the old one keeps it as it was.
    fn change(&mut self) -> &mut Shelf {
        self.items.take();
        Rc::make_mut(&mut self.shelf)
    }

    /// Speeds and minutes of all books, after something was read.
    fn time(&mut self) {
        let (speeds, all) = self.ledger.speeds();
        let read: Vec<_> = (0..self.shelf.books.len()).map(|book| self.ledger.sum(book)).collect();
        let shelf = self.change();
        shelf.words_per_minute = all;
        for ((book, speed), read) in shelf.books.iter_mut().zip(speeds).zip(read) {
            (book.words_per_minute, book.spent, book.counted) = (speed, ledger::full_minutes(read), read.words);
            book.time();
        }
    }

    fn items(&self) -> &[Item] {
        self.items.get_or_init(|| self.shelf.books.iter().enumerate().filter_map(|(i, book)| Item::new(i, book)).collect())
    }

    pub fn arrange(&self, view: &View) -> Vec<Section> {
        arrange::arrange(self.items(), view)
    }

    pub fn counts(&self, view: &View) -> Counts {
        arrange::counts(self.items(), view.place)
    }

    pub fn today(&self, now: Moment) -> Today {
        self.ledger.today(now, self.settings.goal)
    }

    pub fn report(&self, span: Span, date: u32, book: Option<usize>, now: Moment) -> Rc<Report> {
        self.ledger.report(span, date, book, now.date)
    }

    pub fn streak(&self, now: Moment) -> Rc<Streak> {
        self.ledger.streak(now.date)
    }

    pub fn read_on(&self, device: Device) -> Vec<(usize, f32)> {
        self.ledger.read_on(device)
    }

    pub fn pieces(&self, now: Moment) -> Rc<[Piece]> {
        self.ledger.pieces(now.date)
    }

    pub fn book_days(&self, book: usize, now: Moment) -> Rc<BookDays> {
        self.ledger.book_days(book, now.date)
    }

    pub fn pace(&self, now: Moment) -> u32 {
        self.ledger.pace(now.date)
    }

    /// The day on which a finished book was read to its end, as far as somebody knows it.
    pub fn ended(&self, book: usize, now: Moment) -> Option<u32> {
        let found = self.shelf.books.get(book).filter(|book| book.state == State::Finished)?;
        self.ends.day(&found.id, &self.book_days(book, now).days, self.read_of(book))
    }

    fn read_of(&self, book: usize) -> Read {
        Read { words: self.ledger.sum(book).words, of: self.shelf.books[book].words }
    }

    /// The place of a book has changed, on this day as far as it is known: it may have come to its end, or gone back from there.
    fn note_end(&mut self, book: usize, was: State, day: Option<u32>, now: Moment) {
        let (found, read) = (&self.shelf.books[book], self.read_of(book));
        let (id, share, ends) = (found.id.clone(), found.percent / 100., found.state == State::Finished);
        let changed = match (was == State::Finished, ends) {
            (true, true) => false,
            (false, true) => self.ends.reached(&id, day, read),
            (true, false) => {
                let told = ends::told(&self.book_days(book, now).days, read.of);
                self.ends.keep(&id, told, read) | self.ends.went_back(&id, share)
            }
            (false, false) => self.ends.went_back(&id, share),
        };
        if changed {
            self.save_ends();
        }
    }

    /// The hours of an example go with the calendar, and so do the ends of its books: they are not kept.
    fn save_ends(&self) {
        self.save("ends.json", &self.ends.kept(|id| !self.ledger.is_invented(id)));
    }

    /// The id of a book whose text is here, for the shelf on the disk.
    fn here(&self, book: usize) -> Option<String> {
        self.shelf.books.get(book).filter(|book| book.here()).map(|book| book.id.clone())
    }

    pub fn texts(&self, book: usize) -> Option<Texts> {
        let id = self.here(book)?;
        let mut texts = Texts::new(&self.folder, &id);
        texts.toc = self.tocs.get(&id).cloned().unwrap_or_default();
        Some(texts)
    }

    fn save(&self, name: &str, value: &impl serde::Serialize) {
        self.save_file(self.folder.join(name), value);
    }

    pub fn save_file(&self, path: PathBuf, value: &impl serde::Serialize) {
        match serde_json::to_vec(value) {
            Ok(bytes) => self.keeper.send(Change::File { path, bytes }),
            Err(error) => eprintln!("{}: {error}", path.display()),
        }
    }

    /// Everything on the disk, for the end of the program.
    pub fn flush(&self) {
        self.keeper.flush();
    }

    // ------------------------------------------------------------- changes

    pub fn count(&mut self, book: usize, seconds: f64, words: usize, now: Moment) -> bool {
        let Some(id) = self.here(book) else { return false };
        if self.shelf.books[book].state == State::Finished {
            // Only a look into it: when it was finished is known better before that than afterwards.
            let read = self.read_of(book);
            if self.ends.keep(&id, ends::told(&self.book_days(book, now).days, read.of), read) {
                self.save_ends();
            }
        }
        let counted = self.ledger.count(book, now, seconds, words);
        if counted.is_empty() {
            return false;
        }
        for part in counted {
            self.keeper.send(Change::Read { id: id.clone(), hour: part.hour, seconds: part.seconds, words: part.words });
        }
        self.save("today.json", self.ledger.live());
        self.time();
        self.change().books[book].read_at = clock::unix();
        true
    }

    pub fn opened(&mut self, book: usize) -> bool {
        let Some(id) = self.here(book) else { return false };
        self.keeper.send(Change::Opened(id));
        self.change().current = book;
        self.acted = core::now();
        true
    }

    /// The book that was read last on another device, see `News::newer`, is the present one here too. Nobody has opened it here.
    pub fn goes_on_with(&mut self, book: usize) -> bool {
        let goes = self.here(book).is_some() && self.shelf.current != book;
        if goes {
            self.change().current = book;
        }
        goes
    }

    pub fn go(&mut self, book: usize, place: Place) -> bool {
        let Some(id) = self.here(book) else { return false };
        let place = self.shelf.books[book].measure.clamp(place);
        if place == self.shelf.books[book].place && self.shelf.current == book {
            return false;
        }
        let (was, now) = (self.shelf.books[book].state, clock::now());
        let shelf = self.change();
        shelf.current = book;
        shelf.books[book].go(place);
        shelf.books[book].read_at = clock::unix();
        self.note_end(book, was, Some(now.date), now);
        self.acted = core::now();
        self.places.read(book, self.acted);
        let way = |places: &Places| (places.left(book), places.since(book));
        let (asked, left) = (self.places.asked(book).is_some(), way(&self.places));
        if let Some((from, sure)) = self.places.go(book, place) {
            self.keeper.send(Change::Place { id, from, to: place, sure });
        }
        if asked || left != way(&self.places) {
            self.save_left();
        }
        true
    }

    /// Sets a bookmark, with the words it is known by, or takes it away. False when nothing changed.
    pub fn mark(&mut self, book: usize, place: Place, on: bool, words: SharedString) -> bool {
        let Some(id) = self.here(book) else { return false };
        let measure = self.shelf.books[book].measure.clone();
        let place = measure.clamp(place);
        let mut marks = self.shelf.books[book].marks.to_vec();
        match (marks.binary_search_by_key(&place, |mark| mark.place), on) {
            (Ok(at), false) => drop(marks.remove(at)),
            (Err(at), true) => {
                if let Some(counted) = self.index.get_mut(&id).filter(|known| !words.is_empty() && known.beginning(place).is_none()) {
                    counted.marks.push((place.chapter, place.offset, words.to_string()));
                    self.save("index.json", &self.index);
                }
                marks.insert(at, Mark { place, share: measure.share(place), words });
            }
            _ => return false,
        }
        self.change().books[book].marks = marks.into();
        self.keeper.send(Change::Mark { id, place, on });
        true
    }

    pub fn favorite(&mut self, book: usize, on: bool) -> bool {
        self.edit(book, |edits| edits.favorite = on, |id| Change::Favorite { id, on })
    }

    pub fn stars(&mut self, book: usize, stars: u8) -> bool {
        let stars = stars.min(5);
        self.edit(book, |edits| edits.rating = stars, |id| Change::Stars { id, stars })
    }

    /// Writes something about a book: on its shelf, or beside it as long as it is not here.
    fn edit(&mut self, book: usize, write: impl FnOnce(&mut Edits), kept: impl FnOnce(String) -> Change) -> bool {
        let Some(facts) = self.facts.get_mut(&book) else { return false };
        facts.write(write);
        let (card, edits) = (facts.card(), facts.edits.clone());
        match self.away.get_mut(&book) {
            Some(away) => {
                (away.favorite, away.stars) = (edits.favorite, edits.rating);
                away.edits = Some(edits);
                self.save_away();
            }
            None => self.keeper.send(kept(self.shelf.books[book].id.clone())),
        }
        // Another title, series or number: a series may get another name by it, and the short titles follow.
        let given = Given { series: card.series.clone(), number: card.series_index };
        let old = (self.shelf.books[book].title.clone(), std::mem::replace(&mut self.given[book], given));
        put_names(&mut self.change().books[book], &card);
        if old != (self.shelf.books[book].title.clone(), self.given[book].clone()) {
            self.name_all();
        }
        true
    }

    fn save_away(&self) {
        self.save("cloud.json", &self.away.values().collect::<Vec<_>>());
    }

    /// The pages this computer was on are found again after a restart, also when a question was open.
    fn save_left(&self) {
        let here = |book: usize| self.shelf.books[book].place;
        let left = self.places.lefts(here).into_iter().filter_map(|(book, place, jumped)| {
            let revision = self.facts.get(&book)?.revision.clone();
            let (pages, read_at) = (self.places.since(book), self.places.waits(book));
            Some((
                self.shelf.books[book].id.clone(),
                Left { chapter: place.chapter, offset: place.offset, revision, jumped, pages, read_at },
            ))
        });
        self.save("left.json", &left.collect::<BTreeMap<_, _>>());
    }

    pub fn goal(&mut self, minutes: u32) {
        self.settings.goal = minutes.clamp(1, 24 * 60);
        self.save("settings.json", &self.settings);
    }

    /// Whether this very book stands on the shelf here.
    pub fn has(&self, import: &Import) -> bool {
        self.ledger.index(&import.entry.id).is_some_and(|index| self.shelf.books[index].here())
    }

    /// Puts an imported book on the shelf. A book that lay somewhere else, or was only known by its hours, keeps its index. `at` is the
    /// one that was fetched, whatever it is called in its file.
    pub fn add(&mut self, import: Import, at: Option<usize>) -> usize {
        let Import { entry, card, place, counted } = import;
        if let Some(index) = self.ledger.index(&entry.id).filter(|&index| self.shelf.books[index].here()) {
            return index;
        }
        self.ledger.part(&entry.id);
        let name = entry.filename.as_deref().map(fold);
        let same = |away: &CloudBook| {
            let contents = away.hash.is_some() && away.hash == entry.dropbox_hash || away.id.as_deref() == Some(entry.file_id());
            contents || away.hash.is_none() && away.id.is_none() && name.as_ref().is_some_and(|name| fold(&away.file) == *name)
        };
        let fetched = at.filter(|at| self.away.contains_key(at));
        let was_away = fetched.or_else(|| self.away.iter().find(|(_, away)| same(away)).map(|(&index, _)| index));
        if let Some(found) = was_away {
            self.ledger.rename(found, &entry.id);
        }
        let known = was_away.or_else(|| self.ledger.index(&entry.id));
        let mut facts = Facts::of(&self.folder, &entry);
        self.save_counted(&entry, counted.clone());
        let index = known.unwrap_or_else(|| self.ledger.learn(&entry.id));
        let mut given = Given { series: card.series.clone(), number: card.series_index };
        let mut book = book_here(&self.folder, &entry, &card, place.as_ref(), Some(&counted));
        self.places.forget(index);
        self.places.know(index, book.place);
        if let Some(old) = self.away.remove(&index) {
            // What somebody has written about it before it came goes with it.
            if let Some(edits) = self.facts.remove(&index).map(|facts| facts.edits) {
                self.write_on_shelf(&entry.id, &edits);
                facts.write(|known| write_over(known, &edits));
            }
            let card = facts.card();
            put_names(&mut book, &card);
            // What was told about it there stays when the file says less.
            given = Given { series: card.series.or(old.series), number: card.series_index.or(old.number) };
            self.save_away();
        }
        self.facts.insert(index, facts);
        if index < self.shelf.books.len() {
            self.change().books[index] = book;
            self.given[index] = given;
        } else {
            self.change().books.push(book);
            self.given.push(given);
        }
        self.name_all();
        self.time();
        self.find_current();
        index
    }

    fn save_counted(&mut self, entry: &Entry, counted: Counted) {
        self.index.insert(entry.id.clone(), counted);
        self.tocs.insert(entry.id.clone(), entry.toc.clone().into());
        self.save("index.json", &self.index);
    }

    /// Brings everything that is set in these to the shelf on the disk.
    fn write_on_shelf(&self, id: &str, edits: &Edits) {
        let names = keeper::Names {
            title: edits.title.clone(),
            author: edits.author.clone(),
            series: edits.series.clone(),
            number: edits.series_index.map(Some),
            tags: edits.tags.clone(),
            category: Some(edits.category.clone()).filter(|category| !category.is_empty()),
        };
        if names != keeper::Names::default() {
            self.keeper.send(Change::Names { id: id.to_owned(), names: Box::new(names) });
        }
        if edits.favorite {
            self.keeper.send(Change::Favorite { id: id.to_owned(), on: true });
        }
        if edits.rating > 0 {
            self.keeper.send(Change::Stars { id: id.to_owned(), stars: edits.rating });
        }
    }

    /// A book that was read anew: another text perhaps, with its place and its bookmarks at the same words. The file says its names anew. With
    /// the same text the window knows more than the disk: a page may have been turned while the file was read, or a star set.
    pub fn renew(&mut self, import: Import) -> Option<usize> {
        let previous = import.entry.id.clone();
        self.renew_from(&previous, import)
    }

    pub fn renew_from(&mut self, previous: &str, import: Import) -> Option<usize> {
        let Import { entry, card, place, counted } = import;
        let index = self.ledger.index(previous).filter(|&index| self.shelf.books[index].here())?;
        let adopted = previous != entry.id;
        if adopted {
            // A history-only row or cloud preview can already use the shared
            // id. Keep the open book's index and retire that placeholder.
            if let Some(other) = self.ledger.index(&entry.id) {
                self.gone(other);
                self.change().books[other].id = previous.to_owned();
                self.called.remove(&other);
            }
            self.ledger.part(&entry.id);
            self.ledger.rename(index, &entry.id);
            self.save("today.json", self.ledger.live());
            self.ends.rename(previous, &entry.id);
            self.save_ends();
            self.index.remove(previous);
            self.tocs.remove(previous);
        }
        let old = &self.shelf.books[index];
        let mut book = book_here(&self.folder, &entry, &card, place.as_ref(), Some(&counted));
        book.read_at = old.read_at.max(book.read_at);
        book.words_per_minute = old.words_per_minute;
        // The page this computer was on is no place of the disk, so nobody has looked for it in the new text. Its share of the book tells
        // where it is, to a page or so.
        let way = self.places.lefts(|book| self.shelf.books[book].place).into_iter().find(|(at, ..)| *at == index);
        let same = self.revision(index) == entry.text_revision;
        let pages = self.places.since(index);
        let way = way.map(|(_, way, jumped)| (if same { way } else { book.measure.place(old.measure.share(way)) }, jumped));
        let mut facts = Facts::of(&self.folder, &entry);
        let known = self.facts.get(&index).filter(|known| !adopted && known.revision == facts.revision);
        let card = match known {
            Some(known) => {
                facts.edits = known.edits.clone();
                book.marks = old.marks.clone();
                put_names(&mut book, &facts.card());
                book.go(old.place);
                facts.card()
            }
            None => {
                self.places.forget(index);
                self.places.know(index, book.place);
                way.filter(|(way, _)| *way != book.place).into_iter().for_each(|(way, jumped)| self.places.was(index, way, jumped, pages));
                card
            }
        };
        self.save_counted(&entry, counted);
        self.tocs.insert(entry.id.clone(), entry.toc.clone().into());
        self.facts.insert(index, facts);
        self.given[index] = Given { series: card.series, number: card.series_index };
        self.change().books[index] = book;
        self.name_all();
        self.time();
        self.save_left();
        Some(index)
    }

    /// A book that came while nobody looked at this shelf: a new one, or one with another text.
    pub fn add_or_renew(&mut self, import: Import) -> usize {
        let here = self.ledger.index(&import.entry.id).filter(|&index| self.shelf.books[index].here());
        match here {
            Some(index) => self.renew(import).unwrap_or(index),
            None => self.add(import, None),
        }
    }

    /// The text of a book that is here.
    pub fn revision(&self, book: usize) -> String {
        self.facts.get(&book).map(|facts| facts.revision.clone()).unwrap_or_default()
    }

    /// Series, numbers and short titles of all books anew: one name may change those of its whole series.
    fn name_all(&mut self) {
        let given = std::mem::take(&mut self.given);
        name_books(&mut self.change().books, &given);
        self.given = given;
    }

    // ------------------------------------------------------ names and files

    pub fn words(&self, book: usize) -> Words {
        let category = self.facts.get(&book).map_or("", |facts| facts.edits.category.as_str());
        self.shelf.books.get(book).map_or_else(Words::default, |book| Words::of(book, category))
    }

    /// The same as the file says them, with the series that its title tells.
    pub fn words_in_file(&self, book: usize) -> Words {
        let Some(facts) = self.facts.get(&book) else { return self.words(book) };
        let card = facts.in_file();
        let mut found = [Book::default()];
        put_names(&mut found[0], &card);
        name_books(&mut found, &[Given { series: card.series, number: card.series_index }]);
        Words::of(&found[0], "")
    }

    /// Other names. The sentence says what is wrong with them. Only what is changed is written: the rest may be news on another device.
    pub fn set_words(&mut self, book: usize, words: &Words) -> Result<bool, SharedString> {
        let number = words.number()?;
        if words.title.trim().is_empty() {
            return Err(t("model.words.title"));
        }
        let names = words.changed(&self.words(book), number);
        if names == keeper::Names::default() {
            return Ok(false);
        }
        Ok(self.edit(book, |edits| names.put(edits), |id| Change::Names { id, names: Box::new(names.clone()) }))
    }

    pub fn known_words(&self) -> Known {
        let categories = self.facts.values().map(|facts| &facts.edits.category);
        Known::of(self.shelf.books.iter().filter(|book| book.state != State::Gone), categories)
    }

    pub fn file(&self, book: usize) -> Option<FileFacts> {
        self.facts.get(&book)?.file.clone()
    }

    pub fn hash(&self, book: usize) -> Option<String> {
        self.facts.get(&book)?.hash.clone()
    }

    pub fn digest(&self, book: usize) -> Option<&str> {
        self.facts.get(&book)?.digest.as_deref()
    }

    /// Where the files of the books may be, for somebody who looks in the background.
    pub fn file_places(&self) -> Vec<(usize, Vec<PathBuf>)> {
        let places = |facts: &Facts, id: &str| {
            let path = facts.file.as_ref()?.path.clone();
            Some(vec![path, self.folder.join("books").join(id).join("source")])
        };
        self.facts.iter().filter_map(|(&book, facts)| Some((book, places(facts, &self.shelf.books[book].id)?))).collect()
    }

    /// Where they are.
    pub fn files(&mut self, found: Vec<(usize, Option<PathBuf>)>) {
        for (book, path) in found {
            let Some(file) = self.facts.get_mut(&book).and_then(|facts| facts.file.as_mut()) else { continue };
            file.missing = path.is_none();
            file.path = path.unwrap_or_else(|| file.path.clone());
        }
    }

    /// The book goes: nobody will answer the question about it any more, and the page that was read last is its place.
    pub fn keep_page(&mut self, book: usize) {
        if self.places.waits(book) > 0 {
            self.answer(book, false);
        }
    }

    /// Whether a question is open about a place that was read earlier than the page here.
    pub fn is_ahead(&self, book: usize) -> bool {
        self.places.waits(book) > 0
    }

    /// Off the shelf; its files, its place and its hours stay on the disk. Where its file lies elsewhere it can be brought back.
    pub fn take_off(&mut self, book: usize) -> bool {
        self.keep_page(book);
        if let Some(id) = self.here(book) {
            self.keeper.send(Change::Hide(id));
        }
        self.gone(book)
    }

    /// The book is not on the shelf any more, whoever took it away.
    pub fn gone(&mut self, book: usize) -> bool {
        if self.shelf.books.get(book).is_none_or(|book| book.state == State::Gone) {
            return false;
        }
        let gone = &mut self.change().books[book];
        (gone.state, gone.away) = (State::Gone, None);
        self.facts.remove(&book);
        self.places.forget(book);
        if self.away.remove(&book).is_some() {
            self.save_away();
        }
        self.save_left();
        self.find_current();
        true
    }

    /// Its files are deleted, and the picture of its cover with them: nobody shall look for that.
    pub fn forget_cover(&mut self, book: usize) {
        if let Some(book) = self.change().books.get_mut(book) {
            book.cover = None;
        }
    }

    /// A book that is only known by its hours is not the current one, as long as there is another.
    fn find_current(&mut self) {
        let books = &self.shelf.books;
        if books.get(self.shelf.current).is_none_or(|book| book.state == State::Gone)
            && let Some(better) = latest(books).filter(|better| *better != self.shelf.current)
        {
            self.change().current = better;
        }
    }

    // ------------------------------------------------------ books elsewhere

    pub fn away(&self, book: usize) -> Option<&CloudBook> {
        self.away.get(&book)
    }

    /// Everything that is known to lie in the books folder and in the clouds; the same book in several places is one book that lies in all of them.
    /// `asked` tells which places were really looked at: a book that lies in none of its places any more goes from the shelf, but not because
    /// there is no network. Books keep their index, new ones stand at the end. False when all of it was known.
    pub fn lie(&mut self, found: Vec<CloudBook>, asked: Away) -> bool {
        let here: BTreeSet<&str> = self
            .facts
            .iter()
            .filter(|(book, _)| !self.away.contains_key(book))
            .flat_map(|(&book, facts)| facts.hash.as_deref().into_iter()
                .chain([self.shelf.books[book].id.as_str()]).chain(facts.editions.iter().map(String::as_str)))
            .collect();
        let is_here = |away: &CloudBook| [&away.hash, &away.id].into_iter().flatten().any(|name| here.contains(name.as_str()));
        let mut wanted: Vec<CloudBook> = Vec::new();
        for away in found {
            if is_here(&away) {
                continue;
            }
            match wanted.iter_mut().find(|other| other.is(&away)) {
                Some(other) => other.join(away),
                None => wanted.push(away),
            }
        }
        let mut changed = false;
        // Who is known already: by its contents, or by its name for one that was noted without them.
        let mut left: BTreeSet<usize> = self.away.keys().copied().collect();
        for mut away in wanted {
            let named = |old: &CloudBook| old.hash.is_none() && old.id.is_none() && fold(&old.file) == fold(&away.file);
            let known = left.iter().copied().find(|book| self.away[book].is(&away) || named(&self.away[book]));
            // Hours may be known of a book that was never here; it may have been away before; another file may lie there under its name.
            let place = known.or_else(|| self.ledger.index(&away_id(&away)).filter(|&book| !self.shelf.books[book].here()));
            if let Some(old) = known.map(|book| &self.away[&book]) {
                (away.edits, away.favorite, away.stars) = (old.edits.clone(), old.favorite, old.stars);
                // Where nobody has looked it still lies.
                let mut rest = old.clone().outside_of(asked);
                if rest.rank() < away.rank() {
                    std::mem::swap(&mut rest, &mut away);
                }
                away.join(rest);
                if *old == away {
                    left.remove(&known.unwrap_or_default());
                    continue;
                }
            }
            changed = true;
            let facts = Facts::of_away(&away);
            let (card, book) = (facts.card(), book_away(&self.folder, &away, &facts));
            let given = Given { series: card.series, number: card.series_index };
            let index = place.unwrap_or(self.shelf.books.len());
            if index == self.shelf.books.len() {
                self.ledger.learn(&book.id);
                self.change().books.push(book);
                self.given.push(given);
            } else {
                if self.shelf.books[index].id != book.id {
                    self.ledger.rename(index, &book.id);
                }
                let read_at = self.shelf.books[index].read_at;
                self.change().books[index] = Book { read_at, ..book };
                self.given[index] = given;
            }
            left.remove(&index);
            self.facts.insert(index, facts);
            self.away.insert(index, away);
        }
        for book in left {
            let rest = self.away[&book].clone().outside_of(asked);
            if rest.lies() == Away::default() {
                changed |= self.gone(book);
            } else if rest != self.away[&book] {
                changed = true;
                self.change().books[book].away = Some(rest.lies());
                self.away.insert(book, rest);
            }
        }
        if changed {
            self.name_all();
            self.time();
            self.save_away();
            self.find_current();
        }
        changed
    }

    // ------------------------------------------------------ places of all devices

    /// The book that somebody has before his eyes.
    fn open(&self) -> Option<usize> {
        Some(self.shelf.current).filter(|book| self.shown && *book < self.shelf.books.len())
    }

    /// Whether the reader is seen. A book that nobody sees goes to a newer place without a question.
    pub fn present(&mut self, shown: bool) {
        self.shown = shown;
    }

    /// Whether there are other devices that can be asked. Then a page that is turned gives way to what was read elsewhere, until they were
    /// asked after it; without them it counts at once.
    pub fn others(&mut self, there: bool) {
        if self.places.others(there) {
            self.keeper.send(Change::Count);
        }
    }

    /// Somebody has gone away from this page to look something up, or needs no way back to it any more.
    pub fn jumped(&mut self, book: usize, from: Option<Place>) {
        if self.here(book).is_some() && self.places.jumped(book, from) {
            self.save_left();
        }
    }

    pub fn elsewhere(&self, book: usize) -> Option<Elsewhere> {
        self.places.asked(book)
    }

    /// The page this computer was on before a place from another device was taken.
    pub fn left(&self, book: usize) -> Option<Place> {
        self.places.left(book)
    }

    /// Whether somebody has left that page himself, to look something up.
    pub fn has_jumped(&self, book: usize) -> bool {
        self.places.has_jumped(book)
    }

    /// Yes or no to a place from another device. Yes: it is on the disk already. No: the page here is written over it.
    pub fn answer(&mut self, book: usize, go: bool) -> bool {
        let Some((here, was)) = self.shelf.books.get(book).map(|book| (book.place, book.state)) else { return false };
        match (self.places.answer(book, go, here), self.here(book)) {
            (Some(Ok(there)), _) => {
                self.change().books[book].go(there);
                self.note_end_elsewhere(book, was);
            }
            (Some(Err(from)), Some(id)) => {
                self.acted = core::now();
                self.places.read(book, self.acted);
                self.keeper.send(Change::Place { id, from, to: here, sure: self.places.sure() });
            }
            _ => return false,
        }
        self.save_left();
        true
    }

    /// Takes over what others have written into the shelf: places, bookmarks, names, hours. None when this window has changed something
    /// since it was read: then it has to be read once more. Every book keeps its index.
    pub fn refresh(&mut self, fresh: Fresh) -> Option<News> {
        if fresh.written != self.keeper.sent() {
            return None;
        }
        let mut news = News::default();
        let mut renamed = false;
        let mut states = Vec::new();
        for known in &fresh.books {
            let Some(index) = self.ledger.index(&known.card.id).filter(|&index| self.shelf.books[index].here()) else { continue };
            states.push((index, self.shelf.books[index].state));
            self.called
                .extend(known.place.as_ref().map(|record| (index, fold(record.title.trim()))).filter(|(_, title)| !title.is_empty()));
            let Some(facts) = self.facts.get_mut(&index) else { continue };
            let same = Edits { updated_at: facts.edits.updated_at, ..known.edits.clone() } == facts.edits;
            facts.edits.clone_from(&known.edits);
            if !same {
                (news.changed, renamed) = (true, true);
                self.given[index] = Given { series: known.card.series.clone(), number: known.card.series_index };
                put_names(&mut self.change().books[index], &known.card);
            }
            let Some(record) = &known.place else { continue };
            self.refresh_place(index, record, &fresh.device, &mut news);
        }
        if self.ledger.renew(fresh.history, fresh.totals) {
            news.changed = true;
            for stranger in &fresh.strangers {
                let read = self.ledger.strangers().contains(&stranger.id);
                if !read || self.ledger.index(&stranger.id).is_some() {
                    continue;
                }
                if let Some(book) = same_book(stranger, &self.shelf.books, &self.called) {
                    self.ledger.join(vec![(stranger.id.clone(), book)]);
                    continue;
                }
                self.ledger.learn(&stranger.id);
                self.change().books.push(book_gone(stranger));
                self.given.push(Given::default());
                renamed = true;
            }
            let hours: Vec<u64> = self.shelf.books.iter().map(|book| self.ledger.last_hour(&book.id).map_or(0, clock::end_of)).collect();
            for (book, hour) in self.change().books.iter_mut().zip(hours) {
                book.read_at = book.read_at.max(hour);
            }
            self.time();
        }
        // With the hours of the other devices, which came together with the places.
        for (book, was) in states {
            if self.shelf.books[book].state != was {
                self.note_end_elsewhere(book, was);
            }
        }
        if renamed {
            self.name_all();
        }
        if !news.places.is_empty() {
            self.save_left();
        }
        let newer = |(book, there): &&(usize, Elsewhere)| {
            *book != self.shelf.current
                && there.at > self.acted
                && self.shelf.books[*book].state == State::Reading
                && news.goes.iter().any(|(goes, _)| goes == book)
        };
        news.newer = news.places.iter().filter(newer).max_by_key(|(_, there)| there.at).map(|(book, _)| *book);
        Some(news)
    }

    /// Another device has brought a book to its end, or back from there: its hours tell on which day.
    fn note_end_elsewhere(&mut self, book: usize, was: State) {
        let now = clock::now();
        let day = ends::told(&self.book_days(book, now).days, self.read_of(book).of);
        self.note_end(book, was, day, now);
    }

    /// The place and the bookmarks of one book.
    fn refresh_place(&mut self, index: usize, record: &Progress, device: &str, news: &mut News) {
        let book = &self.shelf.books[index];
        if !book.marks.iter().map(|mark| (mark.place.chapter, mark.place.offset)).eq(record.bookmarks.iter().copied()) {
            let marks = marks(book, &record.bookmarks, self.index.get(&book.id));
            self.change().books[index].marks = marks;
            news.changed = true;
        }
        let book = &self.shelf.books[index];
        let (here, place) = (book.place, book.measure.clamp(fresh::place_of(record)));
        let from = fresh::kind_of(&record.device, device, &self.settings);
        let there = Elsewhere { place, share: book.measure.share(place), from, at: record.updated_at };
        let began = here != Place::default() || book.read_at > 0;
        match self.places.compare(index, there, here, began, self.open() == Some(index)) {
            Came::Nothing => {}
            Came::Asks => news.places.push((index, there)),
            Came::Goes => {
                let book = &mut self.change().books[index];
                book.go(place);
                book.read_at = book.read_at.max(record.updated_at);
                news.places.push((index, there));
                news.goes.push((index, place));
            }
        }
        news.changed |= !news.places.is_empty();
    }

    /// For plays: as if the tablet had read this book up to a share of it. The disk has that place too then, as after a round of the exchange.
    pub fn pretend_elsewhere(&mut self, book: usize, share: f32) {
        let Some(id) = self.here(book) else { return };
        let found = &self.shelf.books[book];
        let (to, here, from) = (found.measure.place(share.clamp(0., 1.)), found.place, self.places.kept(book));
        let there = Elsewhere { place: to, share: found.measure.share(to), from: super::Device::Tablet, at: clock::unix() };
        if self.places.compare(book, there, here, true, true) == Came::Asks {
            self.keeper.send(Change::Place { id, from, to, sure: true });
        }
    }

    // ---------------------------------------------------------- background

    /// What has to be read from the texts: books that are not counted yet and bookmarks without their first words.
    pub fn work(&mut self) -> Vec<Work> {
        let uncounted = std::mem::take(&mut self.uncounted);
        let work = self.shelf.books.iter().filter(|book| book.here()).map(|book| Work {
            id: book.id.clone(),
            texts: Texts::new(&self.folder, &book.id),
            entry: uncounted.iter().find(|entry| entry.id == book.id).cloned(),
            marks: book.marks.iter().filter(|mark| mark.words.is_empty()).map(|mark| mark.place).collect(),
        });
        work.filter(|work| work.entry.is_some() || !work.marks.is_empty()).collect()
    }

    /// Takes over what the background found, for several books together: the file with the words of all of them is written each time.
    pub fn done(&mut self, done: impl IntoIterator<Item = Done>) {
        done.into_iter().for_each(|done| self.counted(done));
        self.save("index.json", &self.index);
    }

    fn counted(&mut self, done: Done) {
        let Some(book) = self.ledger.index(&done.id) else { return };
        let kept = self.index.entry(done.id).or_default();
        if let Some(counted) = done.counted {
            *kept = Counted { marks: std::mem::take(&mut kept.marks), ..counted };
        }
        for (place, text) in done.marks {
            if kept.beginning(place).is_none() {
                kept.marks.push((place.chapter, place.offset, text));
            }
        }
        let kept = kept.clone();
        let toc = self.tocs.get(&self.shelf.books[book].id).cloned().unwrap_or_default();
        let seen = &mut self.change().books[book];
        if kept.words.len() == seen.chapters.len() {
            let words = seen.chapters.iter().zip(&kept.words);
            let chapters = words.map(|(chapter, &words)| Chapter { words, ..chapter.clone() }).collect();
            seen.set_chapters(chapters, &toc);
        }
        let words = |place: Place| kept.beginning(place).unwrap_or_default().to_owned().into();
        seen.marks = seen.marks.iter().map(|mark| Mark { words: words(mark.place), ..mark.clone() }).collect();
        seen.time();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        disk,
        model::{Loaded, Sort, Where},
    };
    use crate::model::There;
    use orbit_core::{
        books::golden,
        history::Slot,
        partner::{Contents, Kind},
    };
    use std::fs;

    const EVENING: Moment = Moment { date: 20261222, seconds: 20 * 3600 + 14 * 60 };

    /// A folder that is gone when the test is over.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("orbit-desk-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn open(&self) -> Desk {
            Desk::new(Loaded::open(&self.0).unwrap(), EVENING)
        }

        fn write(&self, name: &str, json: &str) {
            fs::write(self.0.join(name), json).unwrap();
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                crate::samples::clear(&self.0);
            }
        }
    }

    fn add(desk: &mut Desk, name: &str, bytes: &[u8]) -> usize {
        let file = desk.folder().join(name);
        fs::write(&file, bytes).unwrap();
        let import = import(&desk.keeper().shelf(), desk.folder(), &file).unwrap();
        fs::remove_file(file).unwrap();
        desk.add(import, None)
    }

    fn book(title: &str) -> Book {
        Book { title: title.to_owned().into(), ..Book::default() }
    }

    #[test]
    fn a_shelf_without_books_answers_everything() {
        let folder = Folder::new("empty");
        let mut desk = folder.open();
        let shelf = desk.shelf();
        assert!(shelf.books.is_empty() && shelf.open_book().is_none() && shelf.current == 0);
        assert_eq!(shelf.words_per_minute, 220);
        assert!(desk.arrange(&View::default()).is_empty());
        assert_eq!(desk.counts(&View::default()), Counts::default());
        assert_eq!((desk.today(EVENING).minutes, desk.today(EVENING).goal, desk.streak(EVENING).current), (0, 60, 0));
        for span in [Span::Day, Span::Week, Span::Month, Span::Year, Span::All] {
            assert_eq!(desk.report(span, EVENING.date, None, EVENING).minutes, 0);
        }
        assert_eq!((desk.book_days(0, EVENING).minutes, desk.texts(0)), (0, None));
        assert!(
            !desk.count(0, 60., 200, EVENING)
                && !desk.opened(0)
                && !desk.go(0, (1, 1).into())
                && !desk.favorite(0, true)
                && !desk.stars(3, 5)
        );
        assert!(!desk.mark(0, (0, 0).into(), true, "".into()) && desk.work().is_empty());
        // The first book becomes the current one by itself.
        assert_eq!(add(&mut desk, "golden.epub", &golden::epub()), 0);
        assert_eq!(desk.shelf().open_book().unwrap().title, "Golden EPUB");
    }

    #[test]
    fn a_download_with_a_shared_id_keeps_the_index_and_uses_the_installed_places() {
        let folder = Folder::new("adopt");
        let mut desk = folder.open();
        let index = add(&mut desk, "local.txt", b"The text of this book, here and elsewhere.");
        let previous = desk.shelf().books[index].id.clone();
        desk.go(index, (0, 7).into());
        desk.count(index, 120., 400, EVENING);
        desk.flush();
        let shelf = desk.keeper().shelf();
        let installed = keeper::with(&shelf, |s| {
            let wide: Vec<u8> = "\u{feff}The text of this book, here and elsewhere.".encode_utf16().flat_map(u16::to_le_bytes).collect();
            let id = s.add("shared.txt", &wide).unwrap().id;
            assert_eq!(s.book(&id).unwrap().text_revision, s.book(&previous).unwrap().text_revision);
            s.set_position(&id, 0, 12).unwrap();
            s.toggle_bookmark(&id, 0, 6).unwrap();
            id
        });
        let import = arrived(&shelf, desk.folder(), &installed).unwrap();
        let placeholder = desk.ledger.learn(&installed);
        desk.change().books.push(Book { state: State::Gone, id: installed.clone(), ..Book::default() });
        desk.given.push(Given::default());
        assert_eq!(desk.renew_from(&previous, import), Some(index));
        assert_eq!(desk.ledger.index(&previous), None);
        assert_eq!(desk.ledger.index(&installed), Some(index));
        let current = desk.shelf();
        assert_eq!(current.books.iter().filter(|b| b.here()).count(), 1);
        assert_eq!(current.books.iter().filter(|b| b.id == installed).count(), 1);
        assert_eq!(current.books[placeholder].spent, 0);
        let book = &current.books[index];
        assert_eq!(book.id, installed);
        assert_eq!((book.place, book.marks.len(), book.spent), ((0, 12).into(), 1, 2));
        assert!(desk.go(index, (0, 18).into()));
        desk.flush();
        assert_eq!(keeper::with(&shelf, |s| s.progress(&installed).unwrap().offset), 18);
    }

    #[test]
    fn a_history_of_a_book_that_is_gone_keeps_its_title() {
        let folder = Folder::new("gone");
        let id = {
            let mut desk = folder.open();
            let gone = add(&mut desk, "golden.fb2", &golden::fb2());
            let stays = add(&mut desk, "golden.epub", &golden::epub());
            desk.go(gone, (2, 10).into());
            desk.count(gone, 600., 2000, EVENING);
            desk.count(stays, 60., 200, EVENING);
            desk.flush();
            desk.shelf().books[gone].id.clone()
        };
        orbit_core::shelf::Shelf::open(&folder.0, "desktop").unwrap().remove(&id).unwrap();
        let mut desk = folder.open();
        let shelf = desk.shelf();
        assert_eq!(shelf.books.len(), 2);
        let gone = shelf.books.iter().position(|book| book.id == id).unwrap();
        assert_eq!((gone, shelf.books[gone].state, shelf.books[gone].title.as_ref()), (1, State::Gone, "Golden FB2"));
        assert!(shelf.books[gone].percent > 0. && !shelf.books[gone].here());
        // It is in the reports and not on the shelf.
        let month = desk.report(Span::Month, EVENING.date, None, EVENING);
        assert_eq!(month.books.iter().map(|share| (share.book, share.minutes)).collect::<Vec<_>>(), [(gone, 10), (0, 1)]);
        assert_eq!(desk.arrange(&View::default())[0].books, [0]);
        assert_eq!(desk.counts(&View::default()).everywhere, 1);
        assert_eq!(desk.book_days(gone, EVENING).minutes, 10);
        assert_eq!(desk.today(EVENING).sessions.len(), 2);
        // Nothing can be done with it, until its file comes back: then it is the same book at the same place.
        assert!(desk.texts(gone).is_none() && !desk.favorite(gone, true) && !desk.count(gone, 60., 1, EVENING));
        assert_eq!(add(&mut desk, "again.fb2", &golden::fb2()), gone);
        let back = desk.shelf().books[gone].clone();
        assert_eq!((back.state, back.place, desk.shelf().books.len()), (State::Reading, (2, 10).into(), 2));
        assert_eq!(desk.report(Span::All, 0, Some(gone), EVENING).minutes, 10);
    }

    /// At the first start of a new version the books of the shelf are read anew behind the window, and somebody goes on reading.
    #[test]
    fn what_is_done_while_a_book_is_read_anew_stays() {
        let folder = Folder::new("meanwhile");
        let mut desk = folder.open();
        let book = add(&mut desk, "golden.epub", &golden::epub());
        desk.go(book, (1, 10).into());
        desk.flush();
        let id = desk.shelf().books[book].id.clone();
        let import = arrived(&desk.keeper().shelf(), desk.folder(), &id).unwrap();
        // The disk has not heard of any of this yet.
        assert!(desk.go(book, (2, 5).into()) && desk.stars(book, 4) && desk.mark(book, (2, 5).into(), true, "".into()));
        assert_eq!(desk.renew(import), Some(book));
        let now = desk.shelf().books[book].clone();
        assert_eq!((now.place, now.stars, now.marks.len()), ((2, 5).into(), 4, 1));
        // And reading goes on: nothing was written over as if it had come from elsewhere.
        assert!(desk.go(book, (2, 9).into()));
        desk.flush();
        let shelf = orbit_core::shelf::Shelf::open(&folder.0, "desktop").unwrap();
        assert_eq!((shelf.progress(&id).unwrap().offset, shelf.book(&id).unwrap().edits.rating), (9, 4));
    }

    /// The page somebody left to look something up is no place of the disk: nobody has looked for it in a new text.
    #[test]
    fn the_way_back_is_found_in_another_text() {
        let folder = Folder::new("way");
        let mut desk = folder.open();
        let book = add(&mut desk, "golden.epub", &golden::epub());
        desk.go(book, (1, 10).into());
        desk.jumped(book, Some((1, 10).into()));
        desk.go(book, (2, 5).into());
        desk.flush();
        let id = desk.shelf().books[book].id.clone();
        for changed in [false, true] {
            let import = arrived(&desk.keeper().shelf(), desk.folder(), &id).unwrap();
            if changed {
                desk.facts.get_mut(&book).unwrap().revision = "another".into();
            }
            assert_eq!(desk.renew(import), Some(book));
            let way = desk.left(book).unwrap();
            assert!(way.chapter == 1 && way.offset.abs_diff(10) <= usize::from(changed), "{changed}: {way:?}");
            assert!(desk.has_jumped(book) && desk.shelf().books[book].place == (2, 5).into(), "{changed}");
        }
    }

    /// So many days before today.
    fn back(days: i32) -> Moment {
        let today = orbit_core::history::day_number(clock::now().date).unwrap();
        Moment { date: orbit_core::history::date_of(today - days), seconds: 20 * 3600 }
    }

    #[test]
    fn a_look_into_a_finished_book_does_not_move_its_end() {
        let folder = Folder::new("ends");
        let now = clock::now();
        let last = |desk: &Desk| {
            let chapters = desk.shelf().books[0].chapters.clone();
            Place { chapter: chapters.len() - 1, offset: chapters[chapters.len() - 1].chars }
        };
        let half = {
            let mut desk = folder.open();
            let book = add(&mut desk, "golden.epub", &golden::epub());
            let half = desk.shelf().books[book].words / 2 + 1;
            desk.go(book, (1, 1).into());
            assert_eq!((desk.shelf().books[book].state, desk.ended(book, now)), (State::Reading, None));
            // Read on two evenings; its last page was turned on the other device.
            assert!(desk.count(book, 600., half, back(20)) && desk.count(book, 900., half, back(19)));
            desk.flush();
            let (id, end) = (desk.shelf().books[book].id.clone(), last(&desk));
            keeper::with(&desk.keeper().shelf(), |shelf| shelf.set_position(&id, end.chapter, end.offset)).unwrap();
            half
        };
        {
            let mut desk = folder.open();
            assert_eq!((desk.shelf().books[0].state, desk.ended(0, now)), (State::Finished, Some(back(19).date)));
            // Ten minutes in it today, to its beginning and back by the way back.
            assert!(desk.count(0, 600., half / 4, now) && desk.go(0, (0, 3).into()));
            assert_eq!((desk.shelf().books[0].state, desk.ended(0, now)), (State::Reading, None));
            let end = last(&desk);
            assert!(desk.go(0, end));
            assert_eq!(desk.ended(0, now), Some(back(19).date));
            desk.flush();
        }
        let mut desk = folder.open();
        assert_eq!(desk.ended(0, now), Some(back(19).date));
        assert_eq!((desk.shelf().books[0].spent, desk.book_days(0, now).minutes), (35, 35));
        // From the beginning to the end once more: that is a new one.
        desk.go(0, (0, 3).into());
        desk.count(0, 1500., 2 * half, now);
        desk.go(0, last(&desk));
        assert_eq!(desk.ended(0, now), Some(now.date));
    }

    #[test]
    fn copies_that_are_gone_are_told_with_their_book() {
        let folder = Folder::new("copies");
        let copy = |more: &str| [golden::txt(), more.as_bytes().to_vec()].concat();
        let read = |desk: &mut Desk, more: &str, minutes: f64| {
            let book = add(desk, "The lamp.txt", &copy(more));
            desk.go(book, (0, 2).into());
            desk.count(book, minutes * 60., 100, EVENING);
            desk.shelf().books[book].id.clone()
        };
        let ids = {
            let mut desk = folder.open();
            let ids = [read(&mut desk, "\n\nOne.", 5.), read(&mut desk, "\n\nTwo.", 7.)];
            desk.flush();
            ids
        };
        let mut shelf = orbit_core::shelf::Shelf::open(&folder.0, "desktop").unwrap();
        ids.iter().for_each(|id| shelf.remove(id).unwrap());
        drop(shelf);
        // Two files of one book are one block in the pile.
        let books = |desk: &Desk| desk.report(Span::All, 0, None, EVENING).books.iter().map(|share| share.minutes).collect::<Vec<_>>();
        {
            let mut desk = folder.open();
            assert_eq!((desk.shelf().books.len(), desk.shelf().books[0].state, books(&desk)), (1, State::Gone, vec![12]));
            read(&mut desk, "\n\nThree.", 10.);
            desk.flush();
        }
        // The third one is on the shelf: their hours are its own.
        let desk = folder.open();
        let seen = desk.shelf();
        assert_eq!((seen.books.len(), seen.books[0].state, seen.books[0].spent, books(&desk)), (1, State::Reading, 22, vec![22]));
    }

    #[test]
    fn what_is_done_is_still_there_after_a_restart() {
        let folder = Folder::new("restart");
        {
            let mut desk = folder.open();
            let book = add(&mut desk, "golden.epub", &golden::epub());
            let before = desk.shelf();
            assert_eq!(
                (before.books[book].state, before.books[book].words),
                (State::Unread, desk.shelf().books[book].chapters.iter().map(|c| c.words).sum())
            );
            assert!(desk.go(book, (1, 40).into()) && !desk.go(book, (1, 40).into()));
            // The second one comes without its words, as from another device.
            let mut mark = |place: (usize, usize), on, words: &str| desk.mark(book, place.into(), on, words.to_owned().into());
            assert!(mark((1, 40), true, "He went") && !mark((1, 40), true, "He went") && mark((2, 0), true, ""));
            assert!(mark((0, 3), true, "No") && mark((0, 3), false, "") && !mark((0, 3), false, ""));
            desk.favorite(book, true);
            desk.stars(book, 9);
            desk.goal(45);
            assert!(desk.count(book, 61., 200, EVENING));
            for work in desk.work() {
                desk.done([work.run()]);
            }
            let marks = desk.shelf().books[book].marks.clone();
            assert_eq!(marks.iter().map(|mark| mark.place).collect::<Vec<_>>(), [(1, 40).into(), (2, 0).into()]);
            assert!(marks[0].words == "He went" && !marks[1].words.is_empty());
            // Who held the shelf before sees it as it was.
            assert!(before.books[book].marks.is_empty() && !before.books[book].favorite);
            desk.flush();
        }
        let mut desk = folder.open();
        let found = desk.shelf().books[0].clone();
        assert_eq!((found.state, found.place, found.favorite, found.stars), (State::Reading, (1, 40).into(), true, 5));
        assert_eq!(found.marks.iter().map(|mark| mark.place).collect::<Vec<_>>(), [(1, 40).into(), (2, 0).into()]);
        assert!(found.marks[0].words == "He went" && !found.marks[1].words.is_empty());
        assert!(desk.work().is_empty());
        let today = desk.today(EVENING);
        assert_eq!((today.goal, today.minutes, today.words), (45, 1, 200));
        // To the second, as it was counted.
        assert!(
            (today.sessions[0].to - EVENING.hours()).abs() < 0.001
                && (today.sessions[0].from - EVENING.hours() + 61. / 3600.).abs() < 0.001
        );
        let texts = desk.texts(0).unwrap();
        let picture = texts.chapter(1).unwrap().images[0].file.clone();
        assert_eq!(
            (texts.picture(&picture).unwrap().len(), texts.toc.len(), texts.chapter(99).is_err(), texts.picture("no").is_err()),
            (16, 5, true, true)
        );
    }

    #[test]
    fn titles_give_what_the_files_do_not_say() {
        let given = |series: Option<&str>, number| Given { series: series.map(str::to_owned), number };
        // The reader named the series of one volume; the others are known by the beginning of their titles.
        let mut books =
            ["Sea. Vol. 1. The box", "Sea. Vol. 2. The stairs", "Sea. Vol. 10. The lamp", "Hill, book 3: Snow", "The clock"].map(book);
        name_books(
            &mut books,
            &[given(Some("Chronicles"), Some(1.)), given(None, None), given(None, None), given(None, None), given(None, None)],
        );
        let found: Vec<_> = books.iter().map(|b| (b.short.as_ref(), b.series.as_deref(), b.number, b.unit)).collect();
        assert_eq!(
            found,
            [
                ("The box", Some("Chronicles"), Some(1.), Unit::Volume),
                ("The stairs", Some("Chronicles"), Some(2.), Unit::Volume),
                ("The lamp", Some("Chronicles"), Some(10.), Unit::Volume),
                ("Snow", Some("Hill"), Some(3.), Unit::Book),
                ("The clock", None, None, Unit::Book),
            ]
        );
    }

    #[test]
    fn a_book_in_the_cloud_becomes_a_book_here() {
        let folder = Folder::new("cloud");
        folder.write("cloud.json", r#"[{"file":"Golden.epub","title":"Sea. Vol. 2. Golden","author":"L. O.","favorite":true},{"file":"b.epub","title":"Sea. Vol. 1. Other"}]"#);
        let mut desk = folder.open();
        let shelf = desk.shelf();
        assert_eq!(
            shelf.books.iter().map(|b| (b.short.as_ref(), b.state, b.number)).collect::<Vec<_>>(),
            [("Other", State::Cloud, Some(1.)), ("Golden", State::Cloud, Some(2.))]
        );
        assert_eq!(desk.counts(&View { place: Where::Cloud, ..View::default() }).unread, 2);
        assert!(desk.stars(0, 4) && desk.texts(0).is_none() && !desk.opened(0));
        // Its file is added under the same name: the index stays, what was marked before too.
        assert_eq!(add(&mut desk, "golden.EPUB", &golden::epub()), 1);
        let here = desk.shelf().books[1].clone();
        assert_eq!((here.state, here.favorite, desk.shelf().books.len(), here.title.as_ref()), (State::Unread, true, 2, "Golden EPUB"));
        assert!(desk.count(1, 60., 1, EVENING) && desk.report(Span::Day, EVENING.date, None, EVENING).books[0].book == 1);
        desk.flush();
        // After a restart it is not listed twice.
        let again = folder.open().shelf();
        assert_eq!(again.books.iter().map(|b| (b.state, b.stars)).collect::<Vec<_>>(), [(State::Unread, 0), (State::Cloud, 4)]);
    }

    #[test]
    fn books_elsewhere_come_and_go_and_a_gone_one_is_never_the_current() {
        let folder = Folder::new("lie");
        let mut desk = folder.open();
        // A new computer: first the hours of a book that is only on the phone, then what lies in Dropbox and in the folder.
        desk.ledger.learn("phone");
        desk.change().books.push(book_gone(&Stranger { id: "phone".into(), title: None, author: None, cover: None, percent: 40. }));
        desk.given.push(Given::default());
        assert_eq!((desk.shelf().current, desk.shelf().books[0].title.as_ref()), (0, t("model.gone").as_ref()));
        let away = |file: &str, hash: &str, path: Option<&str>| CloudBook {
            file: file.into(),
            title: file.into(),
            hash: Some(hash.into()),
            path: path.map(PathBuf::from),
            ..CloudBook::default()
        };
        let away = |file: &str, hash: &str, path: Option<&str>| away(file, hash, path).settled();
        let dropbox = Away::of([Kind::Dropbox]);
        let both = Away { folder: true, ..dropbox };
        let all = || vec![away("a", "1", Some("D:/a")), away("other", "1", None), away("b", "2", None)];
        assert!(desk.lie(all(), both));
        let states = |desk: &Desk| desk.shelf().books.iter().map(|book| (book.state, book.away)).collect::<Vec<_>>();
        let (one_book, dropbox_book) = ((State::Cloud, Some(both)), (State::Cloud, Some(dropbox)));
        assert_eq!((states(&desk), desk.shelf().current), (vec![(State::Gone, None), one_book, dropbox_book], 1));
        // The same is no news. A name that somebody has given stays when the list is read again.
        assert!(desk.set_words(2, &Words { title: "The lamp".into(), ..desk.words(2) }).unwrap());
        assert!(!desk.lie(all(), both));
        assert_eq!((desk.shelf().books[2].title.as_ref(), desk.words_in_file(2).title.as_str()), ("The lamp", "b"));
        // Its file goes from the folder and is still in Dropbox; what was not looked at stays.
        assert!(desk.lie(Vec::new(), Away::FOLDER) && !desk.lie(Vec::new(), Away::FOLDER));
        assert_eq!(states(&desk)[1..], [dropbox_book, dropbox_book]);
        assert!(desk.lie(vec![away("b", "2", None)], both));
        assert_eq!((states(&desk)[1], desk.shelf().current), ((State::Gone, None), 2));
        // It is back at its old index, and so is another file under the name of one that was there.
        assert!(desk.lie(vec![away("b", "3", None), away("a", "1", None)], both));
        assert_eq!((states(&desk), desk.ledger.learn("next")), (vec![(State::Gone, None), dropbox_book, dropbox_book], 3));
    }

    /// A book as one cloud lists it.
    fn listed(cloud: Kind, file: &str, id: Option<&str>, hash: Option<&str>) -> CloudBook {
        let word = |word: Option<&str>| word.map(str::to_owned);
        let contents = Contents { sha256: word(id), dropbox: word(hash) };
        let there = There { cloud, key: format!("key of {file}"), name: file.into(), version: "1".into(), contents };
        CloudBook { file: file.into(), title: "The sea".into(), size: 7, id: word(id), hash: word(hash), clouds: vec![there], ..CloudBook::default() }
    }

    /// Every place is looked through for itself, and none of these looks takes a book from another place.
    #[test]
    fn a_book_in_several_places_is_one_and_stays_until_it_lies_in_none_of_them() {
        let folder = Folder::new("places");
        let mut desk = folder.open();
        let (dropbox, drive) = (Away::of([Kind::Dropbox]), Away::of([Kind::Drive]));
        let there = vec![listed(Kind::Dropbox, "a.epub", None, Some("h"))];
        let too = vec![listed(Kind::Drive, "A.epub", Some("s"), Some("h"))];
        let mine = vec![CloudBook { path: Some("D:/x.epub".into()), id: Some("s".into()), hash: Some("h".into()), ..CloudBook::default() }];
        let places = |desk: &Desk| desk.shelf().books.iter().map(|book| (book.id.to_string(), book.away)).collect::<Vec<_>>();
        assert!(desk.lie(there.clone(), dropbox) && desk.lie(too.clone(), drive));
        assert_eq!(places(&desk), [("s".to_owned(), Some(dropbox.and(Kind::Drive)))]);
        // What is known already is no news, whoever tells it, also after a restart.
        desk.flush();
        let mut desk = folder.open();
        for _ in 0..2 {
            assert!(!desk.lie(there.clone(), dropbox) && !desk.lie(too.clone(), drive));
        }
        let away = desk.away(0).unwrap().clone();
        assert_eq!((away.file.as_str(), away.there(Kind::Drive), away.there(Kind::Dropbox)), ("a.epub", too[0].clouds.first(), there[0].clouds.first()));
        // Into the folder and out of it again; then out of one cloud, and out of the other.
        assert!(desk.lie(mine, Away::FOLDER));
        assert_eq!(places(&desk)[0].1, Some(Away { folder: true, dropbox: true, drive: true }));
        assert!(desk.lie(Vec::new(), Away::FOLDER) && desk.lie(Vec::new(), dropbox));
        assert_eq!((places(&desk), desk.shelf().books[0].state), (vec![("s".to_owned(), Some(drive))], State::Cloud));
        assert!(desk.lie(Vec::new(), drive));
        assert_eq!((places(&desk), desk.shelf().books[0].state), (vec![("s".to_owned(), None)], State::Gone));
        // It comes back at its index.
        assert!(desk.lie(there, dropbox) && desk.lie(too, drive) && desk.shelf().books.len() <= 2);
    }

    /// A large file has no hash that both clouds know, unless this program has sent it.
    #[test]
    fn files_that_nobody_can_compare_are_one_book_by_their_name_and_size() {
        let folder = Folder::new("large");
        let mut desk = folder.open();
        let both = Away::of(Kind::ALL);
        let count = |desk: &Desk| desk.shelf().books.iter().filter(|book| book.state == State::Cloud).count();
        let dropbox = listed(Kind::Dropbox, "Sea.epub", None, Some("h"));
        desk.lie(vec![dropbox.clone(), listed(Kind::Drive, "sea.EPUB", Some("s"), None)], both);
        assert_eq!((count(&desk), desk.away(0).map(|away| away.lies())), (1, Some(both)));
        // Another size, another name, or contents that are certainly others.
        desk.lie(vec![dropbox.clone(), CloudBook { size: 8, ..listed(Kind::Drive, "sea.EPUB", Some("s"), None) }], both);
        assert_eq!(count(&desk), 2);
        desk.lie(vec![dropbox.clone(), listed(Kind::Drive, "hill.epub", Some("s"), None)], both);
        assert_eq!(count(&desk), 2);
        desk.lie(vec![dropbox, listed(Kind::Drive, "sea.epub", Some("s"), Some("i"))], both);
        assert_eq!(count(&desk), 2);
    }

    #[test]
    fn what_was_noted_when_there_was_only_one_cloud_lies_in_dropbox_or_in_the_folder() {
        let folder = Folder::new("noted");
        folder.write("cloud.json", r#"[{"file":"a.epub","title":"The sea","hash":"h","size":7,"rev":"1"},{"file":"b.epub","title":"The wood","path":"D:/b.epub","id":"s","hash":"i","size":9,"rev":""},{"file":"c.epub","title":"The hill"}]"#);
        let mut desk = folder.open();
        let away = |desk: &Desk, title: &str| {
            let index = desk.shelf().books.iter().position(|book| book.title == title).unwrap();
            (index, desk.away(index).unwrap().clone())
        };
        let dropbox = Away::of([Kind::Dropbox]);
        assert_eq!(["The sea", "The wood", "The hill"].map(|title| away(&desk, title).1.lies()), [dropbox, Away::FOLDER, dropbox]);
        let sea = away(&desk, "The sea").1;
        let there = sea.there(Kind::Dropbox).unwrap();
        assert_eq!((there.key.as_str(), there.version.as_str(), there.contents.dropbox.as_deref()), ("a.epub", "1", Some("h")));
        // A name alone says nothing about the version that lies there.
        assert!(away(&desk, "The hill").1.there(Kind::Dropbox).unwrap().version.is_empty());
        // The same file is no news, but for what is known of it better now.
        let mut now = listed(Kind::Dropbox, "a.epub", None, Some("h"));
        now.clouds[0].key = "a.epub".into();
        let hill = CloudBook { title: "The hill".into(), ..away(&desk, "The hill").1 };
        assert!(!desk.lie(vec![now, hill], dropbox));
        assert_eq!(desk.shelf().books.iter().filter(|book| book.state == State::Cloud).count(), 3);
    }

    /// One book was read here, then another one in Moon+ Reader, whose place the core notes as one of its own: the window begins with that.
    #[test]
    fn a_book_that_was_read_last_in_moon_reader_is_the_one_to_go_on_with() {
        let folder = Folder::new("moon");
        let ids = {
            let mut desk = folder.open();
            let books = [add(&mut desk, "golden.epub", &golden::epub()), add(&mut desk, "golden.txt", &golden::txt())];
            desk.go(books[1], (0, 9).into());
            desk.go(books[0], (1, 5).into());
            desk.flush();
            books.map(|book| desk.shelf().books[book].id.clone())
        };
        let begins_with = || {
            let desk = folder.open();
            let shelf = desk.shelf();
            shelf.books[shelf.current].id.clone()
        };
        assert_eq!(begins_with(), ids[0]);
        // What a round leaves behind that has found a newer place in the file of Moon+ Reader.
        let mut reading: serde_json::Value = serde_json::from_slice(&fs::read(folder.0.join("reading.json")).unwrap()).unwrap();
        let later = reading["progress"][&ids[0]]["updated_at"].as_u64().unwrap() + 600;
        reading["progress"][&ids[1]]["updated_at"] = later.into();
        reading["moon_links"][&ids[1]] =
            serde_json::json!({ "revision": "5f", "chapter": 0, "offset": 9, "agreed": later, "writer": "1761302579746" });
        folder.write("reading.json", &reading.to_string());
        assert_eq!(begins_with(), ids[1]);
        // One that an Orbit device has written there says nothing about Moon+ Reader.
        reading["moon_links"][&ids[1]]["by_orbit"] = true.into();
        reading["progress"][&ids[0]]["updated_at"] = (later + 60).into();
        reading["last_book"] = ids[0].clone().into();
        folder.write("reading.json", &reading.to_string());
        assert_eq!(begins_with(), ids[0]);
    }

    #[test]
    fn the_diary_of_an_example_goes_up_to_today_and_is_not_kept() {
        let folder = Folder::new("example");
        {
            let mut desk = folder.open();
            let book = add(&mut desk, "golden.epub", &golden::epub());
            desk.go(book, (2, 5).into());
            desk.flush();
            let id = desk.shelf().books[book].id.clone();
            folder.write("invented.json", &format!(r#"[{{"id":"{id}","words":250000,"percent":0.4}}]"#));
            folder.write("settings.json", &format!(r#"{{"synced_at":{}}}"#, clock::unix() + 5));
        }
        for (date, seconds) in [(20261222, EVENING.seconds), (20270102, 80_000)] {
            let now = Moment { date, seconds };
            let mut desk = Desk::new(Loaded::open(&folder.0).unwrap(), now);
            let all = desk.report(Span::All, 0, None, now);
            assert_eq!(all.total.words, 100_000);
            assert_eq!(all.undated, orbit_core::statistics::Counters::default());
            assert!(desk.today(now).minutes > 0 && desk.streak(now).current > 1);
            assert_eq!(desk.report(Span::Month, date, None, now).books.len(), 1);
            // What is really read comes on top of it, and only that is written down.
            assert!(desk.count(0, 600., 2000, now));
            assert_eq!(desk.report(Span::All, 0, None, now).total.words, 102_000);
            desk.flush();
            let kept = keeper::with(&desk.keeper().shelf(), |shelf| shelf.history().clone());
            let slots: Vec<Slot> = kept.values().flat_map(|devices| devices.values()).flat_map(|hours| hours.values().copied()).collect();
            assert!(slots.iter().all(|slot| *slot == Slot(600., 2000)), "{slots:?}");
            orbit_core::shelf::Shelf::open(&folder.0, "desktop").unwrap();
            let reading = fs::read_to_string(folder.0.join("reading.json")).unwrap();
            assert!(!reading.contains("example"));
            // The next day begins without what this one read.
            let id = desk.shelf().books[0].id.clone();
            drop(desk);
            let cut: serde_json::Value = serde_json::from_str(&reading).unwrap();
            let mut cut = cut.as_object().unwrap().clone();
            for key in ["history", "seconds", "words"] {
                cut.remove(key);
            }
            assert!(cut["progress"].get(&id).is_some());
            fs::write(folder.0.join("reading.json"), serde_json::to_vec(&cut).unwrap()).unwrap();
        }
    }

    #[test]
    fn a_book_that_is_not_counted_is_guessed_and_then_known() {
        let folder = Folder::new("guess");
        {
            let mut desk = folder.open();
            add(&mut desk, "golden.epub", &golden::epub());
            desk.flush();
        }
        fs::remove_file(folder.0.join("index.json")).unwrap();
        let mut desk = folder.open();
        let guessed = desk.shelf().books[0].words;
        let work = desk.work();
        assert_eq!((work.len(), desk.work().len()), (1, 0));
        for work in work {
            desk.done([work.run()]);
        }
        let shelf = desk.shelf();
        let counted = shelf.books[0].words;
        assert!(guessed > 0 && counted > 0 && guessed != counted);
        assert_eq!(counted, shelf.books[0].chapters.iter().map(|c| c.words).sum::<usize>());
        desk.flush();
        assert!(disk::read::<Index>(&folder.0.join("index.json")).unwrap().contains_key(&shelf.books[0].id));
    }

    #[test]
    fn broken_small_files_cost_only_themselves() {
        let folder = Folder::new("broken");
        for name in ["index.json", "cloud.json", "settings.json", "today.json", "invented.json"] {
            folder.write(name, "{ half");
        }
        let desk = folder.open();
        assert_eq!((desk.shelf().books.len(), desk.today(EVENING).goal), (0, 60));
        // The core refuses to lose places: the program gets a sentence and not an empty shelf over the old one.
        folder.write("reading.json", "{ half");
        assert!(Loaded::open(&folder.0).is_err());
    }

    #[test]
    fn a_plain_text_has_the_chapters_that_are_in_it() {
        let folder = Folder::new("lines");
        let mut desk = folder.open();
        let story = |n: usize| format!("Chapter {n}\n\n{}\n\n", "The boat came in the evening. ".repeat(40));
        let book = add(&mut desk, "The_quiet_sea.txt", format!("Part One\n\n{}{}", story(1), story(2)).as_bytes());
        let seen = desk.shelf().books[book].clone();
        // A name of a file in which nobody could write a space.
        assert_eq!((seen.title.as_ref(), seen.chapters.len(), seen.sections.len(), seen.missing), ("The quiet sea", 1, 2, 0));
        let lines: Vec<_> = seen.lines.iter().map(|line| (line.heading.title().to_string(), line.over, line.level)).collect();
        assert_eq!(
            lines,
            [("Part One", true, 0), ("Chapter 1", false, 1), ("Chapter 2", false, 1)].map(|(title, over, level)| (
                title.to_owned(),
                over,
                level
            ))
        );
        // What is left of the chapter ends where the next one begins, and so does its name.
        assert!(desk.go(book, (0, 400).into()));
        let seen = desk.shelf().books[book].clone();
        assert_eq!((seen.line(seen.place).unwrap().heading.title().as_ref(), seen.section_now()), ("Chapter 1", 0));
        assert!(seen.chapter_minutes_left < seen.minutes_left && seen.words_left(seen.place).0 < 200., "{:?}", seen.words_left(seen.place));
    }

    #[test]
    fn descriptions_flow_into_the_width_they_get() {
        assert_eq!(flowing("One two\nthree.Four\n\n\n  Five.\n"), "One two three. Four\n\nFive.");
        assert_eq!(flowing("e.g. www.site.Com, A.B. Smith 3.5"), "e.g. www.site. Com, A.B. Smith 3.5");
        assert_eq!(flowing(" \n "), "");
    }

    #[test]
    fn names_are_changed_and_come_back() {
        let folder = Folder::new("words");
        let mut desk = folder.open();
        let (one, two) = (add(&mut desk, "golden.epub", &golden::epub()), add(&mut desk, "golden.fb2", &golden::fb2()));
        let file = desk.words(one);
        assert_eq!((file.title.as_str(), desk.words_in_file(one) == file), ("Golden EPUB", true));
        let words = |number: &str| Words {
            title: " The lamp ".into(),
            series: "Coast".into(),
            number: number.into(),
            tags: "sea, hill, sea".into(),
            category: "Best".into(),
            ..file.clone()
        };
        assert!(desk.set_words(one, &words("four")).is_err() && desk.words(one) == file);
        assert!(desk.set_words(one, &Words { title: " ".into(), ..file.clone() }).is_err());
        assert_eq!((desk.set_words(one, &words("2,5")), desk.set_words(7, &words("1"))), (Ok(true), Ok(false)));
        let seen = desk.shelf().books[one].clone();
        assert_eq!((seen.title.as_ref(), seen.series.as_deref(), seen.number, seen.tags.len()), ("The lamp", Some("Coast"), Some(2.5), 2));
        let known = desk.known_words();
        assert!(known.series.contains(&"Coast".into()) && known.tags.contains(&"hill".into()) && known.categories.contains(&"Best".into()));
        // As in the file.
        assert_eq!(desk.words_in_file(one), file);
        assert_eq!((desk.set_words(one, &file), desk.words(one) == file), (Ok(true), true));
        // Only the title is another one: every place that shows the short one has it too.
        assert_eq!(desk.set_words(one, &Words { title: "The stairs".into(), ..file.clone() }), Ok(true));
        assert_eq!(desk.shelf().books[one].short, "The stairs");
        // The file it was added from is gone; the copy in the library is there.
        let places = desk.file_places().into_iter().map(|(book, places)| (book, places.into_iter().find(|place| place.is_file())));
        desk.files(places.collect());
        let facts = desk.file(two).unwrap();
        assert!(facts.path.is_file() && facts.bytes > 0 && facts.added > 0 && facts.name == "golden.fb2", "{facts:?}");
        // Taken off the shelf it keeps its index.
        assert!(desk.take_off(one) && !desk.take_off(one) && desk.file(one).is_none());
        assert_eq!(desk.arrange(&View::default())[0].books, [two]);
    }

    #[test]
    fn a_place_from_elsewhere_waits_for_an_answer() {
        let folder = Folder::new("elsewhere");
        let mut desk = folder.open();
        let book = add(&mut desk, "golden.epub", &golden::epub());
        desk.go(book, (1, 2).into());
        assert!(desk.elsewhere(book).is_none() && !desk.answer(book, true) && desk.left(book).is_none());
        desk.pretend_elsewhere(book, 0.8);
        let there = desk.elsewhere(book).unwrap();
        assert!((there.share - 0.8).abs() < 0.05 && there.from == Device::Tablet);
        assert!(desk.answer(book, false) && desk.shelf().books[book].place == (1, 2).into() && desk.left(book).is_none());
        desk.pretend_elsewhere(book, 0.8);
        assert!(desk.answer(book, true) && desk.elsewhere(book).is_none());
        assert_eq!((desk.shelf().books[book].place, desk.left(book)), (there.place, Some((1, 2).into())));
    }

    #[test]
    fn the_view_reaches_the_shelf() {
        let folder = Folder::new("view");
        let mut desk = folder.open();
        add(&mut desk, "golden.epub", &golden::epub());
        add(&mut desk, "golden.fb2", &golden::fb2());
        add(&mut desk, "golden.txt", &golden::txt());
        assert_eq!(desk.arrange(&View { sort: Sort::Title, ..View::default() })[0].books, [2, 0, 1]);
        desk.go(1, (1, 2).into());
        assert_eq!(desk.arrange(&View::default())[0].books[0], 1);
        assert_eq!(desk.arrange(&View { query: "fb2".into(), ..View::default() })[0].books, [1]);
        assert_eq!(desk.shelf().current, 1);
    }
}
