//! The file of a book that is here: what it is, and what can be done with it. What cannot be taken back is asked in the same place, and
//! the question says what goes and what stays. A book of the old program may have come without its file.
use super::*;
use crate::{cloud::Account, model::Away};

/// Something waits for an answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Question {
    /// Off the shelf: the file, the place and the hours stay.
    TakeOff,
    /// Away with the book, and its file into the recycle bin; and once more, because the hand may slip.
    Delete,
    Really,
}

/// The file is read once more: the model tells of the change when it is done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anew {
    Reads,
    Done,
}

const ONE: f32 = 1_048_576.;

/// "1,4 MB", "820 KB".
fn size(bytes: u64) -> SharedString {
    let megabytes = bytes as f32 / ONE;
    if megabytes >= 0.95 {
        let n = if megabytes < 10. { numbers::decimal(megabytes) } else { numbers::grouped(megabytes.round() as u64) };
        fill("about.megabytes", &[("n", &n)])
    } else {
        fill("about.kilobytes", &[("n", &(bytes as f32 / 1024.).ceil().max(1.).to_string())])
    }
}

impl About {
    pub(super) fn file(&self, index: usize, book: &Book, c: &Colours, cx: &mut Context<Self>) -> Stateful<Div> {
        let today = clock::now().date;
        let facts = self.kit.model.read(cx).file(index);
        let line = |text: SharedString| say(500., 14., 20., text).text_color(c.quiet);
        let missing = facts.as_ref().is_none_or(|facts| facts.missing);
        // When it was read stands over the file; a question about the file needs that room.
        let days = self.days(index, book, c, cx).filter(|_| self.asks.is_none());
        let told = facts.as_ref().map(|facts| {
            let what = fill("about.file.what", &[("format", &facts.format), ("size", &size(facts.bytes))]);
            let what = if missing { t("about.file.missing") } else { what };
            let since = numbers::day_month_year(clock::local(facts.added).date, today);
            div()
                .mt(px(6.))
                .child(say(700., 15., 21., what).text_color(c.text))
                .children((facts.added > 0).then(|| line(fill("about.file.since", &[("day", &since)]))))
                .children((!facts.name.is_empty()).then(|| {
                    let whole = facts.name.clone();
                    div().id("name").child(line(facts.name.clone()).truncate()).tooltip(hint(whole, c))
                }))
                .children(missing.then(|| line(t("about.file.missing.how")).mt(px(8.))))
                .children((book.missing > 0).then(|| {
                    let all = (book.sections.len() + book.missing).to_string();
                    line(plural_with("about.file.broken", book.missing as u64, &[("all", &all)])).mt(px(8.))
                }))
        });
        let below = match self.asks {
            Some(question) => self.question(index, book, question, c, cx),
            None => self.acts(index, missing, c, cx),
        };
        div()
            .id("book-file")
            .overflow_y_scroll()
            .absolute()
            .left(px(FILE.0 - 24.))
            .top(px(0.))
            .w(px(FILE.1 + 34.))
            .pl(px(24.))
            .pr(px(10.))
            .h_full()
            .pt(px(32.))
            .pb(px(EDGE))
            .flex()
            .flex_col()
            .child(div().absolute().left(px(0.)).top(px(EDGE)).bottom(px(EDGE)).w(px(1.)).bg(c.quiet.opacity(0.18)))
            .children(days)
            .child(div().flex_1())
            .child(figure(21., 24., t("about.file")).text_color(c.name))
            .children(told)
            .child(div().flex_none().mt(px(12.)).child(below))
    }

    /// Quiet lines, the harmless ones first. Without the file there is nothing to send, to show or to read anew.
    fn acts(&self, index: usize, missing: bool, c: &Colours, cx: &mut Context<Self>) -> Div {
        let (text, ground) = (c.text, c.quiet.opacity(0.13));
        let act = |id: &'static str, sign: &'static str, words: SharedString, on: bool| {
            div()
                .id(id)
                .h(px(34.))
                .mx(px(-10.))
                .px(px(10.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .text_color(c.quiet)
                .when(on, |act| act.cursor_pointer().hover(move |s| s.bg(ground).text_color(text)))
                .child(glyph(sign, 18.))
                .child(say(600., 15., 20., words).whitespace_nowrap())
        };
        let clouds = self.kit.cloud.read(cx);
        let updated = self.kit.model.read(cx).shelf().books.get(index).is_some_and(|book| clouds.has_update(&book.id));
        // A line for each cloud that somebody is signed in to. Whoever is in none is led to where he can choose one.
        let send = |cloud: Kind| {
            let (id, words) = (if cloud == Kind::Drive { "send-drive" } else { "send" }, |key: &str| names::fill_of(cloud, key, &[]));
            match () {
                _ if clouds.sending(index, cloud) => act(id, CLOUD, words("about.sending"), false),
                _ if self.sent.contains(&cloud) => act(id, SYNC, words("about.sent"), false).text_color(c.soft),
                _ if clouds.is_there(index, cloud, cx) => act(id, SYNC, words("about.there"), false),
                _ => act(id, CLOUD, words("about.send"), true).on_click(cx.listener(move |this, _, window, cx| {
                    let kit = this.kit.clone();
                    if kit.cloud.read(cx).account(cloud) == Account::In {
                        kit.cloud.update(cx, |clouds, cx| clouds.send(index, cloud, cx));
                    } else {
                        this.close(window, cx);
                        kit.clouds(Some(cloud), window, cx);
                    }
                })),
            }
        };
        let send: Vec<_> = match (&clouds.connected()[..], &clouds.offered()[..]) {
            ([], [only]) => vec![send(*only)],
            ([], _) => vec![act("send", CLOUD, t("about.send.any"), true).on_click(cx.listener(|this, _, window, cx| {
                this.close(window, cx);
                this.kit.clone().clouds(None, window, cx);
            }))],
            (connected, _) => connected.iter().filter(|cloud| !updated || **cloud != Kind::Dropbox).map(|cloud| send(*cloud)).collect(),
        };
        let path = self.kit.model.read(cx).file(index).map(|facts| facts.path);
        let show = path.map(|path| act("show", FOLDER, t("about.show"), true).on_click(move |_, _, cx| start::reveal(&path, cx)));
        let anew = match self.anew {
            Some(Anew::Reads) => act("anew", ANEW, t("about.anew.reads"), false),
            Some(Anew::Done) => act("anew", CHECK, t("about.anew.done"), false).text_color(c.soft),
            None => act("anew", ANEW, t("about.anew"), true).tooltip(hint(t("about.anew.how"), c)).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.anew = Some(Anew::Reads);
                    this.kit.model.update(cx, |model, cx| model.read_anew(index, cx));
                    cx.notify();
                },
            )),
        };
        let ask = |question: Question| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>| {
                this.keep(window, cx);
                this.asks = Some(question);
                cx.notify();
            })
        };
        let off = act("off", MINUS, t("about.off"), true).on_click(ask(Question::TakeOff));
        let delete = act("delete", BIN, t("about.delete"), true).on_click(ask(Question::Delete));
        let pick = act("edition", ANEW, t("ui.edition.pick"), true)
            .on_click(cx.listener(move |this, _, window, cx| this.update_file(index, false, window, cx)));
        let fetch = clouds.connected().contains(&Kind::Dropbox).then(|| {
            act("edition-cloud", CLOUD, t(if updated { "ui.edition.available" } else { "ui.edition.fetch" }), true)
                .when(updated, |line| line.text_color(c.name))
                .on_click(cx.listener(move |this, _, window, cx| this.update_file(index, true, window, cx)))
        });
        let with_file = (!missing).then(|| div().children(send).children(show).child(pick).children(fetch).child(anew));
        div().mb(px(-6.)).children(with_file).child(off).child(delete)
    }

    pub(crate) fn update_file(&mut self, index: usize, remote: bool, window: &mut Window, cx: &mut Context<Self>) {
        use crate::model::{aside, lock};
        use gpui::{PathPromptOptions, PromptLevel};
        use orbit_core::{books, edition::Replacement, trouble::{Code, Trouble}};
        let model = self.kit.model.clone();
        let cloud = self.kit.cloud.clone();
        let library = model.read(cx).library();
        let shelf = model.read(cx).shelf();
        let Some(book) = shelf.books.get(index).filter(|b| b.here()) else { return };
        let id = book.id.clone();
        let title = book.title.to_string();
        let client = cloud.read(cx).edition_client(cx);
        let paths = (!remote).then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None }));
        window.spawn(cx, async move |cx| {
            let path = match paths {
                Some(paths) => {
                    let Ok(Ok(Some(mut paths))) = paths.await else { return };
                    let Some(path) = paths.pop() else { return };
                    Some(path)
                }
                None => None,
            };
            let from = library.clone();
            let task = aside("checking a book update", move || {
                let device = lock(from.shelf()).device().to_owned();
                let client = client(&device)?;
                let bytes = path.as_deref().map(books::source_bytes).transpose()?;
                let name = path.as_ref().and_then(|p| p.file_name()?.to_str()).unwrap_or("book");
                let update = Replacement::prepare(from.shelf(), &id, client.as_deref(), bytes.map(|b| (name, b)))?;
                Ok::<_, Trouble>((update, client))
            });
            let error = match task.await.unwrap_or_else(|| Err(Code::Inner.into())) {
                Err(error) => error,
                Ok((update, client)) => {
                    let note = t(if update.text_changed() { "ui.edition.move" } else { "ui.edition.same" });
                    let details = format!("{} ({})\n\n{note}", update.title(), size(update.size()));
                    let yes = t(if update.publishes() { "ui.edition.publish" } else { "ui.edition.replace" });
                    let no = t("ui.edition.cancel");
                    if cx.prompt(PromptLevel::Warning, &title, Some(&details), &[no.as_ref(), yes.as_ref()]).await != Ok(1) {
                        return;
                    }
                    let Ok(Some(task)) = cx.update(|_, cx| model.update(cx, |model, cx| {
                        library.is(&model.library()).then(|| model.install_edition(update.id().into(), Some((update, client)), cx))
                    })) else { return };
                    match task.await {
                        Ok(()) => {
                            let _ = cx.update(|_, cx| cloud.update(cx, |cloud, cx| cloud.look(cx)));
                            let _ = cx.prompt(PromptLevel::Info, &t("ui.edition.done"), None, &["OK"]).await;
                            return;
                        }
                        Err(error) => error,
                    }
                }
            };
            let _ = cx.prompt(PromptLevel::Warning, &crate::told::told(&error), None, &["OK"]).await;
        }).detach();
    }

    fn question(&self, index: usize, book: &Book, question: Question, c: &Colours, cx: &mut Context<Self>) -> Div {
        let (marks, cloud) = (book.marks.len(), self.kit.cloud.read(cx));
        // A book that lies in a cloud stays on the shelf: as one that can be fetched. So does one of the books folder, which comes first when it
        // lies in both. Its file goes when the book is deleted, but the same one may lie there once more.
        let goes = self.kit.model.read(cx).file(index).map(|facts| facts.path).filter(|_| question != Question::TakeOff);
        let there = Away::of(Kind::ALL.into_iter().filter(|kind| cloud.is_there(index, *kind, cx)));
        let (elsewhere, in_folder) = (there != Away::default(), cloud.is_in_folder(index, goes.as_deref(), cx));
        let named = |key: &str| fill(key, &[("in", &names::within(there))]);
        let (what, about, yes) = match question {
            Question::TakeOff if in_folder => (t("about.off.ask"), t("about.off.how.folder"), t("about.off.yes")),
            Question::TakeOff if elsewhere => (t("about.off.ask"), named("about.off.how.there"), t("about.off.yes")),
            Question::TakeOff => (t("about.off.ask"), t("about.off.how"), t("about.off.yes")),
            Question::Really if in_folder => (t("about.really.ask"), t("about.really.how.folder"), t("about.really.yes")),
            Question::Really if elsewhere => (t("about.really.ask"), named("about.really.how.there"), t("about.really.yes")),
            Question::Delete if marks > 0 => {
                let marks = plural("ui.bookmarks", marks as u64);
                (t("about.delete.ask"), fill("about.delete.how.marks", &[("marks", &marks)]), t("about.delete.yes"))
            }
            Question::Delete => (t("about.delete.ask"), t("about.delete.how"), t("about.delete.yes")),
            Question::Really => (t("about.really.ask"), t("about.really.how"), t("about.really.yes")),
        };
        let yes = pill("yes", yes, c).h(px(38.)).rounded(px(19.)).on_click(cx.listener(move |this, _, window, cx| match question {
            Question::Delete => {
                this.asks = Some(Question::Really);
                cx.notify();
            }
            Question::TakeOff | Question::Really => {
                let model = this.kit.model.clone();
                this.asks = None;
                this.close(window, cx);
                match question {
                    Question::TakeOff => this.take_off(index, cx),
                    _ => model.update(cx, |model, cx| model.delete(index, true, cx)),
                }
            }
        }));
        // The harmless answer is the bright one, and it stands where the last press was: whoever presses twice loses nothing.
        let no =
            lamp_button("no", 38., c).px(px(18.)).child(say(700., 15., 20., t("about.keep"))).on_click(cx.listener(|this, _, _, cx| {
                this.asks = None;
                cx.notify();
            }));
        let answers = div().mt(px(16.)).flex().flex_col().items_start().gap(px(8.));
        let answers = if question == Question::Really { answers.child(no).child(yes) } else { answers.child(yes).child(no) };
        div()
            .child(title(22., 27., what).text_color(c.title))
            .child(say(500., 15., 21., about).mt(px(8.)).text_color(c.text))
            .child(answers)
    }
}

/// Signs of what can be done with a file.
const ANEW: &str = "M19 12A7 7 0 1 1 16.4 6.6M16.8 2.8V7H12.6";
const BIN: &str = "M4.5 6.5H19.5M9 6.5V4H15V6.5M6.5 6.5L7.4 20H16.6L17.5 6.5M10.2 10V16.5M13.8 10V16.5";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_has_few_figures() {
        let numbers = |bytes: u64| size(bytes).split_whitespace().next().unwrap_or_default().to_owned();
        assert_eq!([300, 40_000, 1_048_576, 1_500_000, 23_400_000].map(numbers), ["1", "40", "1", "1,4", "22"]);
    }
}
