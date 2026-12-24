//! A book that was taken off the shelf from here can be put back for some seconds: a line over the foot of the screen says so, also on the
//! statistics. Its files never went away, so it comes back as it was, with its place, bookmarks, stars and names, and as the light of the
//! night when it was that. The line waits while the mouse is on it.
use super::*;
use gpui::Task;

/// Time to think better of it.
const STAYS: Duration = Duration::from_secs(9);

pub struct Gone {
    book: usize,
    id: String,
    title: SharedString,
    /// Its file lies in the books folder: it still stands on the shelf, as one that is not here.
    in_folder: bool,
    /// It was the open one, and the one that is read.
    light: bool,
    current: bool,
    seen: Ease,
    leaving: Option<Task<()>>,
}

/// Told when such a book is back and was the light of the night.
pub struct Returned(pub usize);

impl EventEmitter<Returned> for About {}

impl Moves for Gone {
    fn step(&mut self) -> bool {
        self.seen.step()
    }
}

impl About {
    pub(super) fn take_off(&mut self, book: usize, cx: &mut Context<Self>) {
        let model = self.kit.model.clone();
        let shelf = model.read(cx).shelf();
        let Some(known) = shelf.books.get(book).filter(|book| book.here()) else { return };
        let mut seen = Ease::new(0.).time(Duration::from_millis(200));
        seen.to(1.);
        self.gone = Some(Gone {
            book,
            id: known.id.clone(),
            title: known.short.clone(),
            in_folder: self.kit.cloud.read(cx).is_in_folder(book, None, cx),
            light: self.kit.chosen.get() == book,
            current: shelf.current == book,
            seen,
            leaving: None,
        });
        model.update(cx, |model, cx| model.take_off(book, cx));
        self.let_line_go(cx);
    }

    /// Whether a line offers this book back: then nobody else has to say that it is gone.
    pub fn offers_back(&self, book: usize) -> bool {
        self.gone.as_ref().is_some_and(|gone| gone.book == book)
    }

    /// The line goes after its time.
    fn let_line_go(&mut self, cx: &mut Context<Self>) {
        let Some(gone) = &mut self.gone else { return };
        gone.leaving = Some(cx.spawn(async move |this, cx| {
            rest(STAYS, cx).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(gone) = &mut this.gone {
                    gone.seen.to(0.);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn bring_back(&mut self, cx: &mut Context<Self>) {
        let Some(Gone { book, id, light, current, .. }) = self.gone.take() else { return };
        let back = self.kit.model.update(cx, |model, cx| model.put_back(book, id, current, cx));
        cx.spawn(async move |this, cx| {
            if !back.await {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                if current {
                    // The reader took the next book meanwhile.
                    this.kit.reader.update(cx, |reader, cx| reader.open(book, None, cx));
                }
                if light {
                    cx.emit(Returned(book));
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// The line, over everything on the screen.
    pub(super) fn line_back(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.gone.take_if(|gone| gone.seen.at <= 0. && !gone.seen.moving());
        let gone = self.gone.as_ref()?;
        let c = night(self.lamp_book(cx));
        let words = if gone.in_folder { "about.gone.folder" } else { "about.gone" };
        let words = say(600., 16., 22., fill(words, &[("title", &gone.title)])).min_w_0();
        let back = pill("back", t("about.gone.back"), &c).text_color(c.title).on_click(cx.listener(|this, _, _, cx| this.bring_back(cx)));
        let line = sheet(&c).id("gone").pl(px(20.)).pr(px(8.)).py(px(7.)).max_w(px(900.)).flex().items_center().gap(px(16.));
        let line = line.occlude().child(words).child(back).on_hover(cx.listener(|this, on: &bool, _, cx| {
            if !*on {
                return this.let_line_go(cx);
            }
            if let Some(gone) = &mut this.gone {
                gone.leaving = None;
                gone.seen.to(1.);
            }
            cx.notify();
        }));
        let place = div().absolute().left(px(room().w / 2. - 450.)).bottom(px(46.)).w(px(900.)).flex().justify_center();
        Some(crate::ui::above(place.opacity(gone.seen.at).child(line)))
    }
}
