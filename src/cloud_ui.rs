use crate::{
    dropbox::{self, MoonPosition},
    moon, storage, App, Message, StorageDialog,
};
use eframe::egui;
use std::{collections::BTreeMap, time::Instant};

pub(crate) const MOON_IN_SYNC: &str = "Позиция совпадает с Moon+ Reader";

impl App {
    pub(crate) fn upload_books(&mut self, books: Vec<storage::Upload>) {
        if self.busy || books.is_empty() {
            return;
        }
        let config = self.store.settings.dropbox.clone();
        let tx = self.tx.clone();
        self.busy = true;
        self.status = "Сохраняем книги в Dropbox…".into();
        std::thread::spawn(move || {
            let _ = tx.send(Message::StorageUploaded(storage::upload(&config, books)));
        });
    }

    pub(crate) fn book_context_menu(&mut self, response: &egui::Response, i: usize) {
        response.context_menu(|ui| {
            let configured = self.store.settings.dropbox.enabled && !self.busy;
            let request = self.upload_request(&self.store.books[i]);
            if ui
                .add_enabled(
                    configured && request.is_some(),
                    egui::Button::new("Сохранить книгу в Dropbox"),
                )
                .clicked()
            {
                if let Some(request) = request {
                    self.upload_books(vec![request]);
                }
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    configured,
                    egui::Button::new("Синхронизировать с Moon+ Reader"),
                )
                .clicked()
            {
                let id = self.store.books[i].id.clone();
                self.moon_unreadable.remove(&id);
                self.moon_refused = None;
                self.moon_target = Some(id);
                self.begin_sync(true);
                ui.close_menu();
            }
        });
    }

    /// Revisions of `.po` files that need no second look.
    pub(crate) fn moon_seen(&self) -> BTreeMap<String, String> {
        let mut seen: BTreeMap<String, String> = self
            .store
            .moon_links
            .iter()
            .map(|(id, link)| (id.clone(), link.revision.clone()))
            .collect();
        for (id, (revision, _)) in &self.moon_unreadable {
            seen.insert(id.clone(), revision.clone());
        }
        seen
    }

    pub(crate) fn moon_write_request(&mut self) -> Option<moon::WriteRequest> {
        let target = self.moon_target.take();
        let i = match &target {
            Some(id) => self.store.books.iter().position(|book| &book.id == id)?,
            None => self.selected?,
        };
        let book = &self.store.books[i];
        let progress = self.store.progress.get(&book.id)?;
        if book.format != "EPUB" || book.moon_chapters.is_empty() || progress.text_revision.as_ref() != self.text_revisions.get(&book.id)
        {
            return None;
        }
        let here = (progress.chapter, progress.offset);
        let link = self.store.moon_links.get(&book.id);
        let mut expected = link.map(|link| link.revision.clone());
        if let Some((revision, modified)) = self.moon_unreadable.get(&book.id) {
            // A tablet file we could not read is replaced only by newer reading here.
            if *modified >= progress.updated_at {
                return None;
            }
            expected = Some(revision.clone());
        } else if link.map_or(here == (0, 0), |link| (link.chapter, link.offset) == here) {
            return None;
        }
        if target.is_none()
            && self
                .moon_refused
                .as_ref()
                .is_some_and(|(id, chapter, offset)| id == &book.id && (*chapter, *offset) == here)
        {
            return None;
        }
        let name = self
            .store
            .dropbox_names
            .get(&book.id)
            .map(String::as_str)
            .or_else(|| Self::book_filename(book))?;
        let version = self.moon_names().remove(&name.to_lowercase())?;
        Some(moon::WriteRequest {
            name: name.into(),
            book: version,
            progress: progress.clone(),
            device: self.store.device.clone(),
            expected_revision: expected,
        })
    }

    pub(crate) fn moon_status(&self) -> Option<&'static str> {
        self.moon_status_of(self.selected?)
    }

    pub(crate) fn moon_status_of(&self, i: usize) -> Option<&'static str> {
        if !self.store.settings.dropbox.enabled {
            return None;
        }
        let book = self.store.books.get(i)?;
        let progress = self.store.progress.get(&book.id)?;
        if book.format != "EPUB" {
            return None;
        }
        if book.moon_chapters.is_empty() {
            return Some("Moon+ Reader · оглавление этого EPUB не поддерживается");
        }
        let here = (progress.chapter, progress.offset);
        if self.moon_unreadable.contains_key(&book.id) {
            return Some("Moon+ Reader · позиция планшета не разобрана");
        }
        if self
            .store
            .moon_links
            .get(&book.id)
            .is_some_and(|link| (link.chapter, link.offset) == here)
        {
            return Some(MOON_IN_SYNC);
        }
        Some(
            if self
                .moon_refused
                .as_ref()
                .is_some_and(|(id, chapter, offset)| id == &book.id && (*chapter, *offset) == here)
            {
                "Moon+ Reader · позиция не отправлена"
            } else {
                "Moon+ Reader · позиция ожидает отправки"
            },
        )
    }

    pub(crate) fn dropbox_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Dropbox");
        ui.add_enabled_ui(!self.busy && !self.pending_push, |ui| {
            ui.label("App Key");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.store.settings.dropbox.app_key)
                        .desired_width(490.),
                )
                .changed()
            {
                self.store.settings.dropbox.enabled = false;

                self.store.moon_links.clear();
                self.dropbox_verifier = None;
                self.dropbox_code.clear();
            }
            ui.label("Папка книг");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.store.settings.dropbox.root)
                        .desired_width(490.),
                )
                .changed()
            {

                self.store.moon_links.clear();
            }
            ui.horizontal(|ui| {
                if ui.button("Войти через браузер").clicked() {
                    let key = self.store.settings.dropbox.app_key.trim().to_owned();
                    match dropbox::begin_login(&key) {
                        Ok(verifier) => {
                            self.dropbox_verifier = Some((key, verifier));
                            self.dropbox_code.clear();
                        }
                        Err(e) => self.log(e),
                    }
                }
                if self.store.settings.dropbox.enabled && ui.button("Отключить Dropbox").clicked()
                {
                    match dropbox::disconnect(&self.store.settings.dropbox.app_key) {
                        Ok(()) => {
                            self.store.settings.dropbox.enabled = false;
                            self.log("Dropbox отключён".into());
                        }
                        Err(e) => self.log(e),
                    }
                }
                if self.store.settings.dropbox.enabled {
                    ui.label("Подключён");
                }
            });
            if self.dropbox_verifier.is_some() {
                ui.label("Вставьте код, который покажет Dropbox после входа.");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.dropbox_code)
                            .password(true)
                            .desired_width(330.),
                    );
                    if ui
                        .add_enabled(
                            !self.dropbox_code.trim().is_empty(),
                            egui::Button::new("Подключить Dropbox"),
                        )
                        .clicked()
                    {
                        if let Some((key, verifier)) = self.dropbox_verifier.take() {
                            let code = std::mem::take(&mut self.dropbox_code);
                            let tx = self.tx.clone();
                            self.busy = true;
                            self.status = "Подключаем Dropbox…".into();
                            std::thread::spawn(move || {
                                let _ = tx.send(Message::DropboxLogin(dropbox::finish_login(
                                    &key, &verifier, &code,
                                )));
                            });
                        }
                    }
                });
            }
        });
        ui.hyperlink_to(
            "Создать и настроить приложение Dropbox",
            "https://www.dropbox.com/developers/apps",
        );
        ui.label("Доступ Full Dropbox, разрешения files.metadata.read, files.content.read и files.content.write.");
    }

    pub(crate) fn import_dialog(&mut self, ctx: &egui::Context) {
        if !self.add_dialog {
            return;
        }
        let mut open = true;
        let mut choose = false;
        egui::Window::new("Добавить книгу")
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_enabled(
                    self.store.settings.dropbox.enabled,
                    egui::Checkbox::new(&mut self.add_upload, "Сохранить копию книги в Dropbox"),
                )
                .on_disabled_hover_text("Подключите Dropbox в настройках");
                choose = ui
                    .add_enabled(!self.busy, egui::Button::new("Выбрать файлы…"))
                    .clicked();
            });
        self.add_dialog = open;
        if open && choose {
            self.import(self.add_upload && self.store.settings.dropbox.enabled);
        }
    }

    fn list_storage(&mut self, source: storage::Source) {
        let settings = self.store.settings.clone();
        let tx = self.tx.clone();
        self.busy = true;
        self.storage = Some(StorageDialog {
            source: Some(source),
            status: "Получаем список книг…".into(),
            ..StorageDialog::default()
        });
        std::thread::spawn(move || {
            let _ = tx.send(Message::StorageListed(
                source,
                storage::list(source, &settings),
            ));
        });
    }

    fn download_storage(&mut self, source: storage::Source, selected: Vec<dropbox::File>) {
        let settings = self.store.settings.clone();
        let seen = self.moon_seen();
        let root = self.books_dir();
        let tx = self.tx.clone();
        self.busy = true;
        self.status = "Скачиваем книги…".into();
        if let Some(dialog) = &mut self.storage {
            dialog.status = "Скачиваем книги…".into();
        }
        std::thread::spawn(move || {
            let result = storage::download(source, &settings, selected, &root, &seen);
            let _ = tx.send(Message::StorageDownloaded(source, result));
        });
    }

    pub(crate) fn storage_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.storage else {
            return;
        };
        let mut open = true;
        let mut list = None;
        let mut back = false;
        let mut download = None;
        egui::Window::new("Скачать из хранилища")
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(540.)
            .collapsible(false)
            .show(ctx, |ui| {
                if let Some(source) = dialog.source {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!self.busy, egui::Button::new("← Источники"))
                            .clicked()
                        {
                            back = true;
                        }
                        ui.strong(source.label());
                        if ui
                            .add_enabled(!self.busy, egui::Button::new("Обновить список"))
                            .clicked()
                        {
                            list = Some(source);
                        }
                    });
                    if !dialog.status.is_empty() {
                        ui.label(&dialog.status);
                    }
                    if dialog.files.is_empty() {
                        return;
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.query)
                            .hint_text("Найти по имени файла"),
                    );
                    let query = dialog.query.to_lowercase();
                    egui::ScrollArea::vertical()
                        .max_height(320.)
                        .show(ui, |ui| {
                            for file in dialog
                                .files
                                .iter()
                                .filter(|f| f.name.to_lowercase().contains(&query))
                            {
                                let mut checked = dialog.selected.contains(&file.name);
                                let size = if file.size < 1_048_576 {
                                    format!("{} КБ", file.size.div_ceil(1024))
                                } else {
                                    format!("{:.1} МБ", file.size as f64 / 1_048_576.)
                                };
                                if ui
                                    .add_enabled(
                                        !self.busy && file.size <= dropbox::BOOK_LIMIT,
                                        egui::Checkbox::new(
                                            &mut checked,
                                            format!("{} · {size}", file.name),
                                        ),
                                    )
                                    .on_disabled_hover_text("Размер книги ограничен 80 МБ")
                                    .changed()
                                {
                                    if checked {
                                        dialog.selected.insert(file.name.clone());
                                    } else {
                                        dialog.selected.remove(&file.name);
                                    }
                                }
                            }
                        });
                    if ui
                        .add_enabled(
                            !self.busy && !dialog.selected.is_empty(),
                            egui::Button::new(format!(
                                "Скачать выбранные ({})",
                                dialog.selected.len()
                            )),
                        )
                        .clicked()
                    {
                        let selected = dialog
                            .files
                            .iter()
                            .filter(|f| dialog.selected.contains(&f.name))
                            .cloned()
                            .collect();
                        download = Some((source, selected));
                    }
                } else {
                    ui.label("Выберите источник книг");
                    for (source, enabled) in [
                        (
                            storage::Source::Dropbox,
                            self.store.settings.dropbox.enabled,
                        ),
                        (storage::Source::Folder, self.store.settings.folder_enabled),
                    ] {
                        if ui
                            .add_enabled(!self.busy && enabled, egui::Button::new(source.label()))
                            .on_disabled_hover_text("Подключите источник в настройках")
                            .clicked()
                        {
                            list = Some(source);
                        }
                    }
                    if !self.store.settings.dropbox.enabled && !self.store.settings.folder_enabled {
                        if ui.button("Открыть настройки").clicked() {
                            self.tab = 3;
                            back = true;
                        }
                    }
                }
            });
        if !open || (back && self.tab == 3) {
            self.storage = None;
        } else if back {
            self.storage = Some(StorageDialog::default());
        } else if let Some(source) = list {
            self.list_storage(source);
        } else if let Some((source, selected)) = download {
            self.download_storage(source, selected);
        }
    }

    /// Brings in new tablet positions. No questions: an unmoved computer follows
    /// the tablet, otherwise the side that was read most recently wins.
    pub(crate) fn apply_moon(&mut self, positions: Vec<MoonPosition>) {
        let mut log = Vec::new();
        for incoming in positions {
            let Some(i) = self
                .store
                .books
                .iter()
                .position(|book| book.id == incoming.book_id)
            else {
                continue;
            };
            let id = incoming.book_id.clone();
            let title = self.store.books[i].title.clone();
            let found = match &incoming.target {
                Ok(found) => found.clone(),
                Err(error) => {
                    let known = (incoming.revision.clone(), incoming.modified);
                    if self.moon_unreadable.insert(id, known.clone()) != Some(known) {
                        log.push(format!("Moon+ Reader · «{title}»: {error}"));
                    }
                    continue;
                }
            };
            self.moon_unreadable.remove(&id);
            let link = self.store.moon_links.get(&id);
            let spacing = match link {
                Some(link) if !found.decisive => link.spacing,
                _ => found.spacing,
            };
            let own = incoming
                .position
                .as_ref()
                .is_some_and(|position| position.device == self.store.device);
            let local = self
                .store
                .progress
                .get(&id)
                .filter(|p| p.text_revision.as_ref() == self.text_revisions.get(&id));
            let decision = if own {
                moon::Incoming::Keep
            } else {
                moon::incoming(&found, incoming.modified, local, link)
            };
            // The link holds what the .po file means here; a tablet echo of our
            // own position is pinned to the local page so it is not sent back.
            let (chapter, offset) = match (&decision, local) {
                (moon::Incoming::Record, Some(local)) => (local.chapter, local.offset),
                _ => (found.chapter, found.offset),
            };
            self.store.moon_links.insert(
                id.clone(),
                moon::Link {
                    revision: incoming.revision.clone(),
                    chapter,
                    offset,
                    spacing,
                },
            );
            if decision != moon::Incoming::Adopt {
                continue;
            }
            self.moon_refused = None;
            let before = self.store.progress.get(&id).map(|p| (p.chapter, p.offset));
            if let Some(old) = self.store.progress.get(&id).cloned() {
                self.archive(old);
            }
            let progress = self.progress(i);
            progress.chapter = found.chapter;
            progress.offset = found.offset;
            self.touch(i);
            if self.selected == Some(i) {
                // "Back" returns to the page this computer was on.
                self.history = before.into_iter().filter(|old| *old != (0, 0)).collect();
                self.transition = None;
                self.eta_cache = None;
                self.idle = Instant::now();
            }
            log.push(format!(
                "Moon+ Reader · «{title}»: открыта позиция планшета, {:.1}%. Стрелка влево вернёт прежнюю страницу.",
                self.store.progress[&id].percent * 100.
            ));
        }
        if log.is_empty() {
            self.save_reading();
        } else {
            self.cloud_log(log);
        }
    }
}
