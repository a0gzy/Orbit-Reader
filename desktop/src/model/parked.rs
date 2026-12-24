//! The shelf that is not seen just now: the own one while somebody looks at the example, or the other way round. It stays open. A download, a
//! round of the exchange, a file that is being added may still write into it, and a second one from the same folder would write over all that
//! (`orbit_core::shelf::Shelf` keeps everything in its memory and writes it whole).
use super::{
    Event, Import, Library, Model, State,
    desk::{self, Desk},
    keeper,
    places::{Left, Lefts},
    shelf_folder,
    store::Loaded,
};
use crate::{disk, model::clock};
use gpui::{AppContext as _, Context, Task};
use orbit_core::progress::Progress;

/// What has happened to a shelf behind the window.
#[derive(Default)]
struct Meanwhile {
    /// Books that have come, or were read anew.
    came: Vec<Import>,
    /// Their ids.
    went: Vec<String>,
}

impl Library {
    /// The last round, after the window was closed. A page of this computer may give way in it to a newer one, and nobody is there who could be
    /// asked: it is kept for the next start, as the way back, or as a question when it was read later than what takes its place. That is noted
    /// before the round, because the program may end in the middle of it. A way back to where the book is anyhow is none, see `Desk::new`.
    pub fn last_round(&self, round: impl FnOnce() -> Vec<Progress>) {
        let (times, waits) = keeper::with(self.shelf(), |shelf| {
            let times = shelf.unsure_pages();
            let waits = times.keys().filter_map(|id| shelf.last_record(id).cloned()).collect::<Vec<_>>();
            (times, waits)
        });
        // As long as it waits for an answer such a page says an earlier time than the one it was read at.
        let read = |page: Progress| Progress { updated_at: page.updated_at.max(times.get(&page.book_id).copied().unwrap_or(0)), ..page };
        self.leave_behind(&waits.into_iter().map(read).collect::<Vec<_>>(), false);
        self.leave_behind(&round().into_iter().map(read).collect::<Vec<_>>(), true);
    }

    /// `over`: also instead of an older way back.
    fn leave_behind(&self, pages: &[Progress], over: bool) {
        let own = keeper::with(self.shelf(), |shelf| shelf.device().to_owned());
        let file = self.folder().join("left.json");
        let mut lefts: Lefts = disk::read(&file).unwrap_or_default();
        let before = lefts.clone();
        for page in pages.iter().filter(|page| page.device == own && (over || !lefts.contains_key(&page.book_id))).collect::<Vec<_>>() {
            let (revision, read_at) = (page.text().to_owned(), page.updated_at);
            let left = Left { chapter: page.chapter, offset: page.offset, revision, jumped: false, pages: 0, read_at };
            lefts.insert(page.book_id.clone(), left);
        }
        if lefts != before
            && let Err(error) = disk::write_json(&file, &lefts)
        {
            eprintln!("the way back is not kept: {error}");
        }
    }
}

impl Desk {
    /// Every book that is here, with the text it has.
    fn here_by_id(&self) -> Vec<(String, usize, String)> {
        let books = self.shelf();
        let here = books.books.iter().enumerate().filter(|(_, book)| book.here());
        here.map(|(index, book)| (book.id.clone(), index, self.revision(index))).collect()
    }
}

impl Model {
    /// From the own shelf to the example and back, in the same model. What was changed is on the disk when this returns. False when
    /// there is no other shelf.
    pub fn other_shelf(&mut self, cx: &mut Context<Self>) -> bool {
        let folder = shelf_folder(&self.data, !self.example);
        if folder == self.desk.folder() || !folder.is_dir() || self.moving.is_some() {
            return false;
        }
        // While a file is being added the disk is busy for seconds; then the old shelf finishes its writing by itself.
        if self.adding == 0 {
            self.desk.flush();
        }
        let parked = self.parked.take_if(|desk| desk.folder() == folder);
        let comes_back = parked.is_some();
        match parked.map_or_else(|| Loaded::open(&folder).map(|loaded| Desk::new(loaded, clock::now())), Ok) {
            Ok(desk) => {
                self.example = !self.example;
                self.parked = Some(std::mem::replace(&mut self.desk, desk));
                self.seen_anew(cx);
                if comes_back {
                    self.catch_up(cx).detach();
                }
                true
            }
            Err(error) => {
                self.trouble = Some(super::not_opened(&error));
                cx.notify();
                false
            }
        }
    }

    /// Another shelf is in the model.
    pub(super) fn seen_anew(&mut self, cx: &mut Context<Self>) {
        self.unsaved = None;
        self.listen(cx);
        self.start_work(cx);
        self.look_after(cx);
        cx.emit(Event::Swapped);
        cx.notify();
    }

    /// Both shelves are written down, at the end of the program.
    pub(super) fn flush_all(&self) {
        self.desk.flush();
        self.parked.iter().for_each(Desk::flush);
    }

    /// The shelf is seen again. What was going on for it has ended without a window: books that were fetched, added, read anew or deleted, and
    /// what a round has brought.
    fn catch_up(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let (library, known) = (self.library(), self.desk.here_by_id());
        cx.spawn(async move |this, cx| {
            let from = library.clone();
            let look = move || {
                from.flush();
                let there: Vec<(String, String)> = keeper::with(from.shelf(), |shelf| {
                    shelf.books().iter().map(|entry| (entry.id.clone(), entry.text_revision.clone())).collect()
                });
                let is_known = |id: &str, text: &str| known.iter().any(|(known, _, revision)| known == id && revision == text);
                let new = there.iter().filter(|(id, text)| !is_known(id, text));
                Meanwhile {
                    came: new.filter_map(|(id, _)| desk::arrived(from.shelf(), from.folder(), id).ok()).collect(),
                    went: known.iter().filter(|(id, ..)| !there.iter().any(|(there, _)| there == id)).map(|(id, ..)| id.clone()).collect(),
                }
            };
            let meanwhile = cx.background_spawn(async move { look() }).await;
            let fresh = this.update(cx, |this, cx| {
                if library.is(&this.library()) {
                    this.take_over(meanwhile, cx);
                }
                this.freshen(cx)
            });
            if let Ok(fresh) = fresh {
                fresh.await;
            }
        })
    }

    fn take_over(&mut self, meanwhile: Meanwhile, cx: &mut Context<Self>) {
        let changed = !meanwhile.came.is_empty() || !meanwhile.went.is_empty();
        for import in meanwhile.came {
            self.desk.add_or_renew(import);
        }
        for id in meanwhile.went {
            let index = self.desk.shelf().books.iter().position(|book| book.id == id && book.state != State::Gone);
            index.into_iter().for_each(|index| _ = self.desk.gone(index));
        }
        if changed {
            self.start_work(cx);
            cx.notify();
        }
    }
}
