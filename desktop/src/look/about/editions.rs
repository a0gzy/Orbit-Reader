//! One approval for the selected Dropbox revisions; manual replacements still have a preview.
use super::*;
use crate::{
    cloud::{EditionOffer, within},
    model::{Library, aside, lock},
};
use orbit_core::{
    books,
    dropbox::Dropbox,
    edition::Replacement,
    trouble::{Code, Trouble},
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
};

mod view;

type Preview = (Replacement, Option<Arc<Dropbox>>);

#[derive(Clone)]
struct Row {
    id: String,
    title: SharedString,
    offer: Option<EditionOffer>,
    selected: bool,
    error: Option<SharedString>,
    done: bool,
}

enum Stage {
    Choose,
    Running { index: usize, number: usize, total: usize, percent: u64, installing: bool },
    Preview(Box<Preview>),
    Finished,
}

pub(super) struct Dialog {
    library: Library,
    rows: Vec<Row>,
    stage: Stage,
    // A manually opened dialog returns to the book information page.
    manual: bool,
    path: Option<PathBuf>,
    stop: Arc<AtomicBool>,
    acknowledged: bool,
}

impl Drop for Dialog {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

impl Dialog {
    fn new(library: Library, rows: Vec<Row>, manual: bool, path: Option<PathBuf>) -> Self {
        Self { library, rows, manual, path, stage: Stage::Choose, stop: Arc::default(), acknowledged: false }
    }

    fn selected(&self) -> impl Iterator<Item = (usize, &Row)> {
        self.rows.iter().enumerate().filter(|(_, row)| row.selected && !row.done)
    }

    fn acknowledge(&mut self, cx: &mut Context<About>) {
        if self.acknowledged || self.manual {
            return;
        }
        self.acknowledged = true;
        let versions: Vec<_> =
            self.rows.iter().filter_map(|row| row.offer.as_ref()).map(|offer| (offer.id.clone(), offer.file.version.clone())).collect();
        let library = self.library.clone();
        let task = aside("remembering book updates", move || lock(library.shelf()).defer_editions(&versions));
        cx.spawn(async move |_, _| {
            if let Some(Err(error)) = task.await {
                eprintln!("could not defer updates: {error}");
            }
        })
        .detach();
    }
}

impl About {
    pub(crate) fn offer_editions(&mut self, include_deferred: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open() {
            return;
        }
        let model = self.kit.model.read(cx);
        let shelf = model.shelf();
        let mut rows = Vec::new();
        let mut first = None;
        for offer in self.kit.cloud.read(cx).edition_offers() {
            if offer.deferred && !include_deferred {
                continue;
            }
            let Some((index, book)) = shelf.books.iter().enumerate().find(|(_, b)| b.here() && b.id == offer.id) else { continue };
            if model.digest(index) != Some(offer.local.as_str()) {
                continue;
            }
            first.get_or_insert(index);
            rows.push(Row {
                id: book.id.clone(),
                title: book.title.clone(),
                offer: Some(offer.clone()),
                selected: true,
                error: None,
                done: false,
            });
        }
        let Some(index) = first else { return };
        rows.sort_by(|a, b| orbit_core::catalog::natural(&a.title, &b.title));
        self.editions = Some(Dialog::new(model.library(), rows, false, None));
        self.layer.open(index, Spot::Middle, window, cx);
        cx.notify();
    }

    pub(super) fn update_file(&mut self, index: usize, remote: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.keep(window, cx);
        if self.edit.is_some() {
            return;
        }
        let model = self.kit.model.read(cx);
        let shelf = model.shelf();
        let Some(book) = shelf.books.get(index).filter(|b| b.here()) else { return };
        let row = Row { id: book.id.clone(), title: book.title.clone(), offer: None, selected: true, error: None, done: false };
        let library = model.library();
        let paths = (!remote && !crate::play::playing())
            .then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None }));
        cx.spawn(async move |this, cx| {
            let path = match paths {
                Some(paths) => {
                    let Ok(Ok(Some(mut paths))) = paths.await else { return };
                    let Some(path) = paths.pop() else { return };
                    Some(path)
                }
                None if remote => None,
                None => {
                    let Some(path) = crate::play::answer() else { return };
                    Some(path)
                }
            };
            let _ = this.update(cx, |this, cx| {
                if this.layer.get() != Some(&index) || !library.is(&this.kit.model.read(cx).library()) {
                    return;
                }
                this.editions = Some(Dialog::new(library, vec![row], true, path));
                this.run_editions(cx);
            });
        })
        .detach();
    }

    fn dismiss_editions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &mut self.editions else { return };
        if matches!(dialog.stage, Stage::Running { .. }) {
            dialog.stop.store(true, Relaxed);
        } else {
            dialog.acknowledge(cx);
            if dialog.manual {
                self.editions = None;
            } else {
                self.layer.close(window, cx);
            }
        }
        cx.notify();
    }

    fn run_editions(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = &mut self.editions else { return };
        if matches!(dialog.stage, Stage::Running { .. }) {
            return;
        }
        let jobs: Vec<_> = dialog.selected().map(|(i, row)| (i, row.clone())).collect();
        let total = jobs.len();
        if total == 0 {
            return;
        }
        dialog.acknowledge(cx);
        let library = dialog.library.clone();
        let path = dialog.path.clone();
        let single = dialog.rows.len() == 1;
        let stop = Arc::new(AtomicBool::new(false));
        dialog.stop = stop.clone();
        let busy = move |index, number, installing| Stage::Running { index, number, total, percent: 0, installing };
        let stage = std::mem::replace(&mut dialog.stage, busy(jobs[0].0, 1, false));
        let mut preview = if let Stage::Preview(prepared) = stage { Some(*prepared) } else { None };
        let model = self.kit.model.clone();
        let cloud = self.kit.cloud.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let current = |owner: &Self| owner.layer.is_open() && owner.editions.as_ref().is_some_and(|d| Arc::ptr_eq(&d.stop, &stop));
            for (position, (index, row)) in jobs.into_iter().enumerate() {
                if stop.load(Relaxed) {
                    break;
                }
                let client = this.update(cx, |owner, cx| {
                    if !current(owner) || !library.is(&model.read(cx).library()) {
                        return None;
                    }
                    let dialog = owner.editions.as_mut()?;
                    dialog.stage = busy(index, position + 1, preview.is_some());
                    cx.notify();
                    Some(cloud.read(cx).edition_client(cx))
                });
                let Ok(Some(client)) = client else { break };
                let prepared = if let Some(prepared) = preview.take() {
                    Ok(prepared)
                } else {
                    let (from, path, cancel) = (library.clone(), path.clone(), stop.clone());
                    let progress = Arc::new(AtomicU64::new(0));
                    let bytes = progress.clone();
                    let mut work = Box::pin(aside("checking a book update", move || {
                        let device = lock(from.shelf()).device().to_owned();
                        let client = client(&device)?;
                        let update = if let Some(offer) = row.offer {
                            let remote = client.as_deref().ok_or(Code::NoFile)?;
                            Replacement::prepare_offer(from.shelf(), &row.id, remote, &offer.local, &offer.file, &mut |done, size| {
                                bytes.store(done.saturating_mul(100) / size.max(1), Relaxed);
                                !cancel.load(Relaxed)
                            })?
                        } else {
                            let data = path.as_deref().map(books::source_bytes).transpose()?;
                            let name = path.as_ref().and_then(|p| p.file_name()?.to_str()).unwrap_or("book");
                            Replacement::prepare(from.shelf(), &row.id, client.as_deref(), data.map(|b| (name, b)))?
                        };
                        Ok::<_, Trouble>((update, client))
                    }));
                    let result = loop {
                        if let Some(result) = within(Duration::from_millis(120), &mut work, cx).await {
                            break result.unwrap_or_else(|| Err(Code::Inner.into()));
                        }
                        if stop.load(Relaxed) {
                            break Err(Code::Stopped.into());
                        }
                        let _ = this.update(cx, |owner, cx| {
                            if current(owner)
                                && let Some(Dialog { stage: Stage::Running { percent, .. }, .. }) = &mut owner.editions
                            {
                                *percent = progress.load(Relaxed);
                                cx.notify();
                            }
                        });
                    };
                    if stop.load(Relaxed) {
                        break;
                    }
                    if single && let Ok(prepared) = result {
                        let _ = this.update(cx, |owner, cx| {
                            if current(owner)
                                && let Some(dialog) = &mut owner.editions
                            {
                                dialog.stage = Stage::Preview(Box::new(prepared));
                                cx.notify();
                            }
                        });
                        return;
                    }
                    result
                };
                let result = match prepared {
                    Err(error) => Err(error),
                    Ok(prepared) => {
                        let task = this.update(cx, |owner, cx| {
                            if !current(owner) || !library.is(&model.read(cx).library()) || stop.load(Relaxed) {
                                return None;
                            }
                            owner.editions.as_mut()?.stage = busy(index, position + 1, true);
                            cx.notify();
                            Some(model.update(cx, |model, cx| model.install_edition(prepared.0.id().into(), Some(prepared), cx)))
                        });
                        let Ok(Some(task)) = task else { break };
                        task.await
                    }
                };
                let _ = this.update(cx, |owner, cx| {
                    if current(owner)
                        && let Some(dialog) = &mut owner.editions
                    {
                        let row = &mut dialog.rows[index];
                        row.done = result.is_ok();
                        row.error = result.err().map(|error| crate::told::told(&error));
                        cx.notify();
                    }
                });
            }
            let _ = this.update(cx, |owner, cx| {
                if current(owner)
                    && let Some(dialog) = &mut owner.editions
                {
                    dialog.stage = Stage::Finished;
                    cx.notify();
                }
                if library.is(&model.read(cx).library()) {
                    cloud.update(cx, |cloud, cx| cloud.look(cx));
                }
            });
        })
        .detach();
    }
}
