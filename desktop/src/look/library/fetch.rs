//! Books that are not here: they lie in a cloud or in the books folder and stand dashed on the shelf. One press brings a book, another one
//! stops it. Whoever wanted to read it finds it open as soon as it is here, unless he has begun something else meanwhile.
use super::*;
use crate::model::Away as Lies;

/// A book that somebody waits for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wish {
    book: usize,
    /// It shall be opened when it is here.
    read: bool,
    /// The cloud asks who it is before it gives anything away.
    signs_in: bool,
}

impl Wish {
    pub fn opens(self, book: usize) -> bool {
        self.book == book && self.read
    }
}

/// The sign of the place where a book lies that is not on this shelf.
pub fn place_sign(book: &Book) -> &'static str {
    if in_folder(book) { FOLDER } else { CLOUD }
}

impl Library {
    /// Brings a book here. `read`: it opens by itself then.
    pub(super) fn fetch(&mut self, book: usize, read: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(known) = self.books.books.get(book).filter(|book| book.state == State::Cloud) else { return };
        let asks = self.kit.cloud.read(cx).asks_who(book, cx);
        let read = read || self.wish.is_some_and(|wish| wish.book == book && wish.read);
        self.wish = Some(Wish { book, read, signs_in: asks.is_some() });
        if let Some(cloud) = asks {
            let why = names::fill_of(cloud, "library.sign.in", &[("title", &known.short)]);
            return self.sync.update(cx, |sync, cx| sync.open_for(cloud, why, window, cx));
        }
        self.kit.clone().fetch(book, cx);
        cx.notify();
    }

    /// The book does not have to come any more.
    pub(super) fn stop(&mut self, book: usize, cx: &mut Context<Self>) {
        self.wish = None;
        self.kit.cloud.update(cx, |cloud, cx| cloud.stop(book, cx));
    }

    /// Somebody turns to this book, or away from all: another one shall not open before his eyes then.
    pub(super) fn forget_wish(&mut self, book: Option<usize>) {
        self.wish = self.wish.filter(|wish| Some(wish.book) == book);
    }

    /// The cloud or the shelf tell of a change: how much of every book has come.
    pub(super) fn heed_cloud(&mut self, cx: &mut Context<Self>) {
        let (shelf, cloud) = (self.kit.model.read(cx).shelf(), self.kit.cloud.read(cx));
        let came = self.coming.follow(&shelf, |book| cloud.fetching(book));
        if came.contains(&self.shelf.chosen()) {
            // The arc of the download has reached its end, and the arc of reading begins at nothing.
            let percent = self.reached(cx);
            self.home.set(percent);
            self.dot.set(percent);
        }
        self.settle_dot(cx);
        cx.notify();
    }

    pub(super) fn on_cloud(&mut self, _: &Entity<Cloud>, event: &CloudEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            CloudEvent::Edition(id, version, bytes) => {
                if !self.is_free(cx) || !self.kit.is_shown(cx) {
                    return;
                }
                let Some(book) = self.books.books.iter().find(|b| b.here() && &b.id == id) else { return };
                let (title, id, version) = (book.title.to_string(), id.clone(), version.clone());
                let size = format!("{:.2} MB", *bytes as f64 / 1048576.);
                let message = fill("ui.edition.offer", &[("size", &size)]);
                let later = t("ui.edition.later");
                let download = t("ui.edition.download");
                let library = self.kit.model.read(cx).library();
                let about = self.about.clone();
                let model = self.kit.model.clone();
                window.spawn(cx, async move |cx| {
                    let Ok(answer) = cx.prompt(gpui::PromptLevel::Info, &title, Some(&message), &[later.as_ref(), download.as_ref()]).await else { return };
                    let from = library.clone();
                    let book_id = id.clone();
                    let _ = crate::model::aside("deferring a book update", move || crate::model::lock(from.shelf()).defer_edition(&book_id, &version)).await;
                    if answer == 1 {
                        let _ = cx.update(|window, cx| {
                            let model = model.read(cx);
                            if library.is(&model.library()) && let Some(index) = model.shelf().books.iter().position(|b| b.here() && b.id == id) {
                                about.update(cx, |about, cx| about.update_file(index, true, window, cx));
                            }
                        });
                    }
                }).detach();
            }
            CloudEvent::Here(book) => {
                self.heed_cloud(cx);
                let wish = self.wish.filter(|wish| wish.book == *book && wish.read);
                if wish.is_some() && self.is_free(cx) {
                    self.open_soon(*book, window, cx);
                } else {
                    self.forget_wish(None);
                    let title = self.books.books.get(*book).map(|book| book.short.clone()).unwrap_or_default();
                    self.say(fill("library.came", &[("title", &title)]), cx);
                }
            }
            CloudEvent::Failed(why) => {
                // It may be another thing that failed: a book that still comes is still waited for.
                let cloud = self.kit.cloud.read(cx);
                self.wish = self.wish.filter(|wish| cloud.fetching(wish.book).is_some());
                self.say(why.clone(), cx);
            }
            CloudEvent::SignedIn(_) => {
                // Whoever signs in on the page of the settings does not think of that book any more.
                match self.wish.filter(|wish| wish.signs_in && self.kit.is_shown(cx)) {
                    Some(wish) => self.fetch(wish.book, wish.read, window, cx),
                    None => self.wish = self.wish.filter(|wish| !wish.signs_in),
                }
            }
            CloudEvent::Sent(..) => {}
        }
    }

    /// Nobody does anything else here at the moment.
    pub(super) fn is_free(&self, cx: &App) -> bool {
        self.kit.is_shown(cx) && !self.layer.is_open() && !self.about.read(cx).is_open() && self.hand.is_none()
    }

    /// Its orbit is closed for a moment, then the book opens.
    fn open_soon(&mut self, book: usize, window: &mut Window, cx: &mut Context<Self>) {
        const LOOK: Duration = Duration::from_millis(420);
        cx.spawn_in(window, async move |this, cx| {
            rest(LOOK, cx).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.wish.take().is_some_and(|wish| wish.book == book) && this.is_free(cx) && this.books.books[book].here() {
                    this.read(book, None, window, cx);
                }
            });
        })
        .detach();
    }

    // ------------------------------------------------------------------------------------------------ words

    /// How far a book is read, where it lies, or how much of it has come. A sentence for a place of its own.
    pub(super) fn state_of(&self, index: usize, book: &Book) -> SharedString {
        match self.coming.share(index).filter(|_| self.coming.comes(index)) {
            Some(share) => fill("library.comes.percent", &[("percent", &numbers::percent(share * 100.))]),
            None => sentence(&state_words(book)),
        }
    }

    /// The books that are not here are all in one place, or in several.
    pub(super) fn away_words(&self, cx: &App) -> SharedString {
        let away = self.books.books.iter().filter(|book| book.state == State::Cloud);
        let (inside, outside): (Vec<&Book>, Vec<&Book>) = away.partition(|book| in_folder(book));
        match (outside.is_empty(), inside.is_empty()) {
            (true, false) => t("library.away.folder"),
            (false, false) => t("library.away"),
            _ => {
                // After the last one has come: where the next ones will lie.
                let next = || Some(self.kit.cloud.read(cx).connected()).filter(|clouds| !clouds.is_empty());
                let lie: Vec<Kind> = outside.iter().filter_map(|book| book.away).flat_map(Lies::clouds).collect();
                let lie = if lie.is_empty() { next().unwrap_or_else(|| self.kit.cloud.read(cx).offered()) } else { lie };
                sentence(&names::within(Lies::of(lie)))
            }
        }
    }

    /// What brings a book here, in a menu or on a small button.
    pub(super) fn fetch_words(&self, index: usize, book: &Book) -> SharedString {
        t(match () {
            _ if self.coming.comes(index) => "library.stop",
            _ if in_folder(book) => "library.take",
            _ => "ui.download",
        })
    }
}
