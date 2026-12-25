//! Where the books lie, the progress as a file, and the shelf that was made up for people without books.
use super::{
    parts::{gap, quiet},
    *,
};
use crate::{model::Model, play, start};
use orbit_core::trouble::Trouble;
use std::path::{Path, PathBuf};

/// Name of the file that the progress is saved as, the same as in the exchange.
const PROGRESS: &str = "orbit-progress-v1.json";

/// So many letters of a way have room beside the buttons.
const WAY: usize = 46;

/// A folder as a person writes it: without the part that is the same for everything of this person. Of a long way the middle is left out: its
/// end says which folder it is.
fn short(folder: &Path) -> SharedString {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    let words = match folder.strip_prefix(&home) {
        Ok(rest) if !home.as_os_str().is_empty() => rest.display().to_string(),
        _ => folder.display().to_string(),
    };
    let parts: Vec<&str> = words.split(['\\', '/']).filter(|part| !part.is_empty()).collect();
    let way = |parts: &[&str]| parts.join(" \u{203a} ");
    let whole = way(&parts);
    let cut = |from: usize| format!("{} \u{203a} \u{2026} \u{203a} {}", parts[0], way(&parts[from..]));
    match whole.chars().count() {
        ..=WAY => whole,
        _ => (2..parts.len()).map(cut).find(|way| way.chars().count() <= WAY).unwrap_or(whole),
    }
    .into()
}

impl Settings {
    /// Asks for a file or a folder with the dialog of Windows and gives it to `then`.
    fn ask(
        &mut self,
        folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        if play::playing() {
            if let Some(path) = play::answer() {
                then(self, path, cx);
            }
            return;
        }
        let options = PathPromptOptions { files: !folder, directories: folder, multiple: false, prompt: None };
        let chosen = cx.prompt_for_paths(options);
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| then(this, path, cx));
            }
        })
        .detach();
    }

    /// Everything that was read goes into a file.
    fn save_progress(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let write = |this: &mut Self, file: PathBuf, cx: &mut Context<Self>| {
            let done = this.kit.model.update(cx, |model, cx| Model::save_progress(model, file, cx));
            this.tell(done, |()| t("settings.progress.saved"), "settings.progress.not.saved", cx);
        };
        if play::playing() {
            if let Some(file) = play::answer() {
                write(self, file, cx);
            }
            return;
        }
        let chosen = cx.prompt_for_new_path(&start::home(), Some(PROGRESS));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(file))) = chosen.await {
                let _ = this.update(cx, |this, cx| write(this, file, cx));
            }
        })
        .detach();
    }

    fn load_progress(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask(false, window, cx, |this, file, cx| {
            let done = this.kit.model.update(cx, |model, cx| Model::load_progress(model, file, cx));
            let words =
                |found: usize| if found == 0 { t("settings.progress.same") } else { plural("settings.progress.loaded", found as u64) };
            this.tell(done, words, "settings.progress.wrong", cx);
        });
    }

    /// Says how something ended that takes a moment.
    fn tell<T: 'static>(
        &mut self,
        done: Task<Result<T, Trouble>>,
        words: impl FnOnce(T) -> SharedString + 'static,
        trouble: &'static str,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let said = match done.await {
                Ok(found) => words(found),
                Err(error) => {
                    eprintln!("progress: {error}");
                    t(trouble)
                }
            };
            let _ = this.update(cx, |this, cx| this.note.say(said, cx, |this| &mut this.note));
        })
        .detach();
    }

    /// A folder with its name, where it is and what can be done with it.
    fn folder(name: &'static str, about: SharedString, folder: &Path, buttons: Vec<Stateful<Div>>, c: &Night) -> Div {
        let place = title(19., 26., short(folder)).mt(px(5.)).text_color(c.title).truncate();
        let words = div().flex_1().min_w_0().child(say(600., 16., 20., t(name)).text_color(c.text)).child(place);
        div()
            .py(px(10.))
            .child(div().flex().items_center().gap(px(20.)).child(words).child(div().flex().flex_none().gap(px(8.)).children(buttons)))
            .child(quiet(about, c).mt(px(4.)))
    }

    pub(super) fn books(&mut self, c: &Night, cx: &mut Context<Self>) -> Div {
        let set = prefs(cx).clone();
        let makes = self.kit.model.read(cx).makes_example();
        let (folder, library, example, count) = {
            let model = self.kit.model.read(cx);
            let here = model.shelf().books.iter().filter(|book| book.here()).count();
            (start::books_folder_of(&set, model.folder()), model.folder().to_owned(), model.example(), here)
        };
        let open =
            |id: &'static str, folder: PathBuf| pill(id, t("settings.open"), c).on_click(move |_, _, cx| start::open_folder(&folder, cx));
        let mut buttons = Vec::new();
        if set.books.folder.is_some() {
            let usual = pill("usual-folder", t("settings.folder.usual"), c);
            buttons.push(usual.on_click(|_, _, cx| prefs::change(cx, |prefs| prefs.books.folder = None)));
        }
        buttons.push(pill("choose", t("settings.folder.choose"), c).on_click(cx.listener(|this, _, window, cx| {
            this.ask(true, window, cx, |_, folder, cx| prefs::change(cx, |prefs| prefs.books.folder = Some(folder)));
        })));
        buttons.push(open("open-books", folder.clone()));
        let about = if set.books.keep_files { "settings.keep.about" } else { "settings.keep.not" };
        let keep = self.toggle("keep", ("settings.keep", Some(about)), set.books.keep_files, c, |prefs, on| {
            prefs.books.keep_files = on;
        });
        let save = pill("save", t("settings.progress.save"), c).on_click(cx.listener(|this, _, window, cx| this.save_progress(window, cx)));
        let load = pill("load", t("settings.progress.load"), c).on_click(cx.listener(|this, _, window, cx| this.load_progress(window, cx)));
        let kit = self.kit.clone();
        let shelf = pill(
            "shelf",
            t(match () {
                _ if example => "settings.shelf.own",
                _ if makes => "settings.shelf.comes",
                _ => "settings.shelf.example",
            }),
            c,
        )
        .when(makes, |shelf| shelf.opacity(0.6))
        .on_click(move |_, window, cx| kit.show_shelf(!example, window, cx));
        let named = |name: &'static str, about: &'static str, buttons: Vec<Stateful<Div>>| {
            let words =
                div().flex_1().min_w_0().child(say(600., 16., 20., t(name)).text_color(c.text)).child(quiet(t(about), c).mt(px(3.)));
            div().py(px(10.)).flex().items_center().gap(px(20.)).child(words).child(div().flex().flex_none().gap(px(8.)).children(buttons))
        };
        div()
            .child(Self::folder("settings.folder", t("settings.folder.about"), &folder, buttons, c))
            .child(keep)
            .child(gap(c))
            .child(Self::folder(
                "settings.library",
                match count {
                    0 => t("settings.library.none"),
                    count => fill("settings.library.about", &[("books", &plural("ui.count.books", count as u64))]),
                },
                &library,
                vec![open("open-library", library.clone())],
                c,
            ))
            .child(gap(c))
            .child(named("settings.progress", "settings.progress.about", vec![load, save]))
            .child(gap(c))
            .child(named("settings.shelf", if example { "settings.shelf.now" } else { "settings.shelf.about" }, vec![shelf]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn a_folder_is_written_as_the_way_to_it() {
        assert_eq!(short(Path::new("D:/Books/Old")), "D: \u{203a} Books \u{203a} Old");
        let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
        assert_eq!(short(&home.join("Documents").join("Orbit Reader")), "Documents \u{203a} Orbit Reader");
        let long = short(Path::new("D:/A folder with a name/And another one in it/Books of the last ten years/New"));
        assert_eq!(long, "D: \u{203a} \u{2026} \u{203a} Books of the last ten years \u{203a} New");
        // One single endless name is cut by the line itself.
        assert!(short(&Path::new("D:/").join("a".repeat(80))).chars().count() > WAY);
    }
}
