//! What the buttons of the bar open: the contents, the bookmarks, the search, the type.
use super::*;
use crate::{
    app::Topic,
    book::letters::fold,
    prefs::{Columns, PageMargin, Spacing, Width},
};

/// Height of a line in the contents, of a bookmark, of a found place.
pub const CHAPTER: f32 = 39.;
pub const MARK: f32 = 62.;
pub const FOUND: f32 = 34.;
/// The lists are this wide; the row at their foot, where one types, stays in its place while the list above it grows.
const WIDE: f32 = 480.;
const FOOT: f32 = 44.;
const PAD: f32 = 12.;
const TILE: f32 = 148.;
const ACROSS: usize = 3;
/// The contents show so many lines at once. The search fewer: the found place on the page behind it shall be seen.
pub const SHOWN: usize = 12;
pub const SHOWN_FOUND: usize = 9;

// Signs of the menu, on its grid of 20.
const LOOK: &str = "M9 14.5A5.5 5.5 0 1 0 9 3.5A5.5 5.5 0 0 0 9 14.5M13 13L17 17";
const MARK_SIGN: &str = "M6 3.5H14V16.5L10 13.5L6 16.5Z";
const COPY: &str = "M7.5 6.5H16.5V17.5H7.5ZM4.5 13.5H3.5V2.5H12.5V3.5";
const PARAGRAPH: &str = "M3.5 5H16.5M3.5 10H16.5M3.5 15H11";
const LIGHT: &str = "M7 4.5L15 10L7 15.5Z";
// Signs of the type on the same grid: lines with two straight edges, a word that is cut, a paragraph with an indent.
const JUSTIFY: &str = "M3.5 5H16.5M3.5 8.3H16.5M3.5 11.7H16.5M3.5 15H16.5M1.4 3.4V16.6M18.6 3.4V16.6";
const HYPHENS: &str = "M3.5 5H12.2M14.6 5H17.2M3.5 10H16.5M3.5 15H10.5";
const INDENT: &str = "M8 5H16.5M3.5 8.3H16.5M3.5 11.7H16.5M3.5 15H12";

/// A choice that is on or off: its sign, its name, whether it is on, how it is set.
type Switch = (&'static str, &'static str, bool, fn(&mut Type, bool));

/// So far a line of the contents goes in for every one that it lies in, and no deeper than so often.
const DEEPER: f32 = 14.;
const DEEPEST: u8 = 3;

/// A line in the list of found places.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line {
    /// A chapter with something in it, one of the `sections` of the reader.
    Chapter(usize),
    Hit(usize),
}

/// The lines of the contents that fit what was typed, by their numbers: all of them, or those with this number or name. Among a few that were
/// looked for a name over others is one that can be found too.
fn fitting(rows: &[Row], typed: &str) -> Vec<usize> {
    let query = fold(typed.trim());
    let numbered = |row: &Row| row.heading.number.is_some_and(|n| n.to_string().starts_with(&query));
    // "Chapter 14" as well as "14" and as a word of the name.
    let named = |row: &Row| fold(&row.heading.name).contains(&query) || fold(&row.heading.title()).contains(&query);
    (0..rows.len()).filter(|&n| query.is_empty() || numbered(&rows[n]) || named(&rows[n])).collect()
}

/// The contents, what was typed, and the lines that fit it.
pub type Fitting = Option<(Rc<[Row]>, SharedString, Rc<[usize]>)>;

/// The line that a line of the contents lies in, the nearest one.
fn over(rows: &[Row], n: usize) -> Option<usize> {
    (0..n).rev().find(|&above| rows[above].level < rows[n].level)
}

/// Which line stands first so that another one is seen with some around it. Always whole lines, and none moves without need.
fn first_line(line: usize, first: usize, shown: usize, around: usize) -> usize {
    if line < first + around {
        line.saturating_sub(around)
    } else if line + around >= first + shown {
        line + around + 1 - shown
    } else {
        first
    }
}

/// A list that begins here covers these words, or nearly.
fn lies_over((left, top): (f32, f32), (x, y, w, h): (f32, f32, f32, f32)) -> bool {
    const AIR: f32 = 12.;
    y + h > top - AIR && x < left + WIDE + AIR && x + w > left - AIR
}

/// Of the present place, the usual one and the one at the far side the first that covers nothing; the present one when all do.
fn aside(now: f32, far: f32, covers: impl Fn(f32) -> bool) -> f32 {
    [now, 0., far].into_iter().find(|&aside| !covers(aside)).unwrap_or(now)
}

/// The found places under the titles of their chapters; `section` tells in which one a place lies.
pub fn found_lines(hits: &[Hit], section: impl Fn(Place) -> usize) -> Vec<Line> {
    let mut lines = Vec::with_capacity(hits.len() + 8);
    let mut last = None;
    for (n, hit) in hits.iter().enumerate() {
        let own = section(hit.place());
        if last.replace(own) != Some(own) {
            lines.push(Line::Chapter(own));
        }
        lines.push(Line::Hit(n));
    }
    lines
}

impl Reading {
    /// The contents, and which of their lines fit the filter. Asked for several times in a frame: a book may have thousands of them.
    pub fn chapters(&self, cx: &App) -> (Rc<[Row]>, Rc<[usize]>) {
        let (rows, typed) = (self.kit.reader.read(cx).contents(), self.filter.read(cx).text());
        let mut kept = self.fitting.borrow_mut();
        let known = kept.as_ref().filter(|known| Rc::ptr_eq(&known.0, &rows) && known.1 == typed);
        let found = known.map_or_else(|| fitting(&rows, &typed).into(), |known| known.2.clone());
        *kept = Some((rows.clone(), typed, found.clone()));
        (rows, found)
    }

    /// The line of the contents where the reader is now.
    pub fn here(&self, cx: &App) -> usize {
        let reader = self.kit.reader.read(cx);
        let (rows, section) = (reader.contents(), reader.left().section);
        (0..rows.len()).filter(|&n| !rows[n].over).nth(section).unwrap_or(0)
    }

    /// The found places as they are listed.
    pub fn found_lines(&self, cx: &App) -> Vec<Line> {
        let reader = self.kit.reader.read(cx);
        found_lines(reader.found(), |place| reader.section_of(place))
    }

    /// Brings a line into view.
    pub fn show_line(&self, line: usize, height: f32, shown: usize, around: usize) {
        let first = (self.list.target() / height).round() as usize;
        self.list.to(first_line(line, first, shown, around) as f32 * height);
    }

    pub fn reveal_picture(&self, index: usize) {
        self.show_line(index / ACROSS, TILE, 3, 0);
    }

    /// How high the list above the foot wants to be.
    pub fn list_height(&self, what: &Open, cx: &App) -> f32 {
        let reader = self.kit.reader.read(cx);
        match what {
            Open::Pictures => reader.gallery().map_or(92., |items| (items.len().div_ceil(ACROSS).min(3) as f32 * TILE).max(92.)),
            Open::Contents => match self.chapters(cx).1.len() {
                0 => 58.,
                n => n.min(SHOWN) as f32 * CHAPTER,
            },
            Open::Marks => match reader.marks().len() {
                0 => 74.,
                n => n.min(7) as f32 * MARK,
            },
            Open::Search if reader.found().is_empty() => 58.,
            Open::Search => 30. + self.found_lines(cx).len().min(SHOWN_FOUND) as f32 * FOUND,
            _ => 0.,
        }
    }

    /// Whether an open list lies over a place on the ground, so far to both sides of it.
    pub fn is_under_list(&self, x: f32, half: f32) -> bool {
        let left = (room().w - bar::WIDE) / 2. + self.aside.at;
        let is_list = matches!(self.layer.get(), Some(Open::Contents | Open::Pictures | Open::Marks | Open::Search));
        is_list && x + half > left && x - half < left + WIDE
    }

    /// Where the found word that was shown last stands in the window: left, top, width, height.
    fn hit_at(&self, cx: &App) -> Option<[f32; 4]> {
        let (stand, reader) = (self.shape().stand, self.kit.reader.read(cx));
        let (hit, spread) = (reader.found().get(self.hit?)?, reader.spread().filter(|_| reader.turning().is_none())?);
        let on_page = |(n, page): (usize, &Rc<Page>)| {
            let band = *page.bands(hit.chars.clone()).first()?;
            Some([stand.left + stand.step * n as f32 + band.x, stand.top + band.y, band.w, band.h])
        };
        spread.pages.iter().filter(|page| page.chapter() == hit.chapter).enumerate().find_map(on_page)
    }

    /// While searching, bring the selected line out from under the menus without reflowing the text.
    pub fn search_shift(&self, cx: &App) -> f32 {
        if !matches!(self.layer.get(), Some(Open::Search)) {
            return 0.;
        }
        let Some([_, y, _, h]) = self.hit_at(cx) else { return 0. };
        y.clamp(120., (room().bottom(674.) - h).max(120.)) - y
    }

    /// How far the list of the search goes to the side: from hit to hit it stays open, and each of them shall be seen. It stands at the left
    /// end of the bar or at the right one, and stays where it is as long as it can.
    pub fn list_aside(&self, cx: &App) -> f32 {
        let (left, now) = ((room().w - bar::WIDE) / 2., self.aside.target());
        let Some([x, y, w, h]) = self.hit_at(cx) else { return now };
        let top = room().bottom(bar::TOP) - 14. - self.list_height(&Open::Search, cx) - FOOT - 6. - 2. * PAD;
        aside(now, bar::WIDE - WIDE, |aside| lies_over((left + aside, top), (x, y, w, h)))
    }

    pub fn list_sheet(&self, what: &Open, cx: &mut Context<Self>) -> Div {
        let tabs = matches!(what, Open::Contents | Open::Pictures).then(|| self.contents_tabs(what, cx));
        let (list, foot) = match what {
            Open::Pictures => (self.picture_grid(cx), div()),
            Open::Contents => (self.contents(cx), self.typing("reader.go", &self.filter)),
            Open::Marks => (self.marks(cx), self.mark_here(cx)),
            _ => (self.found(cx), self.typing("reader.find", &self.search)),
        };
        let (paper, list_at) = (self.paper.at, self.list.at());
        // Lines go softly under both ends.
        let edge = |from: Hsla, to: Hsla| div().absolute().left_0().w_full().h(px(18.)).bg(down(from, to));
        let clear = paper.shelf.opacity(0.);
        let long = matches!(what, Open::Contents | Open::Pictures | Open::Marks);
        let list = div()
            .relative()
            .w_full()
            .h(px(self.tall.at))
            .overflow_hidden()
            .child(list)
            .when(long && list_at > 1., |list| list.child(edge(paper.shelf, clear).top_0()))
            .when(list_at < self.list.end() - 1., |list| list.child(edge(clear, paper.shelf).bottom_0()));
        // Escape closes the list at once: the field in it would first empty itself.
        let close = cx.listener(|this, _: &keys::Back, window, cx| {
            this.close(window, cx);
            cx.stop_propagation();
        });
        let foot = div().h(px(FOOT + 6.)).pt(px(6.)).child(foot);
        sheet(&paper)
            .w(px(WIDE))
            .p(px(PAD))
            .capture_action(close)
            .children(tabs)
            .child(list)
            .when(*what != Open::Pictures, |s| s.child(foot))
    }

    fn contents_tabs(&self, what: &Open, cx: &Context<Self>) -> Div {
        let paper = self.paper.at;
        let tab = |open: Open, key: &'static str| {
            let active = *what == open;
            let button = paper.press(key).flex_1().h(px(38.)).rounded(px(11.)).justify_center().child(say(600., 16., 21., t(key)));
            if active {
                button.bg(paper.well).text_color(paper.title)
            } else {
                button.text_color(paper.soft).on_click(cx.listener(move |this, _, window, cx| this.toggle(open.clone(), window, cx)))
            }
        };
        div().flex().gap(px(6.)).mb(px(10.)).child(tab(Open::Contents, "ui.contents")).child(tab(Open::Pictures, "reader.pictures"))
    }

    fn picture_grid(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(items) = self.kit.reader.read(cx).gallery() else { return self.nothing(t("reader.pictures.wait")) };
        if items.is_empty() {
            return self.nothing(t("reader.pictures.none"));
        }
        let (paper, rows) = (self.paper.at, items.len().div_ceil(ACROSS));
        let make = cx.processor(move |this: &mut Self, range: Range<usize>, window, cx| {
            let mut tile = |index: usize| {
                let item = &items[index];
                let picture = this.kit.reader.update(cx, |reader, cx| reader.thumbnail(&item.file, window, cx));
                let reader = this.kit.reader.read(cx);
                let broken = reader.thumbnail_broken(&item.file);
                let heading = reader.at(item.place).heading.title();
                let number = (index + 1).to_string();
                let caption =
                    (heading.as_ref() != number).then(|| say(500., 13., 18., heading).min_w_0().truncate().text_color(paper.soft));
                let shown = picture.map(|image| img(image).object_fit(ObjectFit::Contain).size_full());
                let preview = div()
                    .w(px(136.))
                    .h(px(114.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .overflow_hidden()
                    .bg(paper.floor)
                    .children(shown)
                    .when(broken, |p| p.child(say(500., 13., 17., t("reader.picture.broken")).text_center()));
                let label = div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .max_w_full()
                    .h(px(24.))
                    .child(say(700., 14., 18., number).text_color(paper.title))
                    .children(caption);
                let tile = paper
                    .press(("illustration", index))
                    .w(px(TILE))
                    .h(px(TILE - 2.))
                    .rounded(px(10.))
                    .flex_col()
                    .p(px(5.))
                    .child(preview)
                    .child(label);
                if broken {
                    tile.opacity(0.65)
                } else {
                    tile.on_click(cx.listener(move |this, _, window, cx| this.preview(index, window, cx)))
                }
            };
            range
                .map(|row| {
                    let indices = row * ACROSS..((row + 1) * ACROSS).min(items.len());
                    div().flex().h(px(TILE)).children(indices.map(&mut tile)).into_any_element()
                })
                .collect()
        });
        ui::rows("illustrations", &self.list, rows, TILE, make).bar(scroll_look(&paper)).size_full().into_any_element()
    }

    /// The foot of a list where one types: a word before the field, as in the sketch.
    fn typing(&self, word: &'static str, field: &Entity<Field>) -> Div {
        let (paper, inside) = (self.paper.at, field.clone());
        let focus = move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
            inside.update(cx, |field, cx| field.focus(window, cx));
            window.prevent_default();
        };
        let pill = div().flex_1().h(px(38.)).px(px(15.)).rounded(px(19.)).bg(paper.floor).cursor_text().flex().items_center();
        div()
            .h(px(FOOT))
            .pl(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(say(600., 15., 19., t(word)).text_color(paper.quiet))
            .child(pill.child(field.clone()).on_mouse_down(MouseButton::Left, focus))
    }

    /// What a list says when it has nothing to show.
    fn nothing(&self, words: SharedString) -> AnyElement {
        div()
            .size_full()
            .px(px(12.))
            .flex()
            .items_center()
            .child(say(600., 15., 20., words).flex_1().min_w_0().text_color(self.paper.at.quiet))
            .into_any_element()
    }

    fn line(&self, id: impl Into<ElementId>) -> Stateful<Div> {
        self.paper.at.press(id).w_full().h_full().px(px(12.)).rounded(px(10.)).gap(px(14.))
    }

    fn contents(&self, cx: &mut Context<Self>) -> AnyElement {
        let (rows, found) = self.chapters(cx);
        if found.is_empty() {
            return self.nothing(t("reader.no.chapter"));
        }
        let (paper, left, picked, here) = (self.paper.at, self.kit.reader.read(cx).left(), self.picked, self.here(cx));
        // Numbers of three figures need more room; without numbers there is no column for them.
        let number = |&n: &usize| rows[n].heading.number.filter(|_| !rows[n].over);
        let figures = found.iter().filter_map(number).max().map(|n| n.to_string().len());
        let highest = rows.iter().map(|row| row.level).min().unwrap_or(0);
        // Among a few that were looked for each stands for itself, and says where it lies.
        let looks = found.len() < rows.len();
        let count = found.len();
        let make = cx.processor(move |this: &mut Self, range: Range<usize>, _, cx| {
            let line = |at: usize| {
                let (n, row) = (found[at], rows[found[at]].clone());
                let deep = if looks { 0. } else { f32::from((row.level - highest).min(DEEPEST)) * DEEPER };
                let place = row.place;
                let jump = cx.listener(move |this: &mut Self, _: &ClickEvent, window, cx| this.jump(place, window, cx));
                if row.over && !looks {
                    let name = title(15., 20., row.heading.title()).text_color(paper.quiet).truncate();
                    let line = this.line(n).items_end().pl(px(12. + deep)).pb(px(4.));
                    return line
                        .when(picked == Some(at), |line| line.bg(paper.quiet.opacity(0.14)))
                        .child(name)
                        .on_click(jump)
                        .into_any_element();
                }
                let (here, read) = (n == here, row.read >= 1.);
                let number = row.heading.number.map(|n| n.to_string()).unwrap_or_default();
                let time = match here && left.chapter_minutes > 0 {
                    _ if !prefs(cx).reading.time_left => "".into(),
                    true => fill("ui.more", &[("time", &numbers::span(left.chapter_minutes))]),
                    // A cover has no words, and nothing to say about its time.
                    false if row.words == 0 => "".into(),
                    false => numbers::span(row.minutes),
                };
                let colour = if here {
                    paper.text
                } else if read {
                    paper.quiet
                } else {
                    paper.hush
                };
                let above = over(&rows, n).filter(|_| looks).map(|above| rows[above].heading.title());
                let name = title(17., 24., row.heading.name).min_w_0().truncate();
                this.line(n)
                    .pl(px(12. + deep))
                    .when(here, |line| line.bg(paper.well))
                    .when(picked == Some(at) && !here, |line| line.bg(paper.quiet.opacity(0.14)))
                    .text_color(colour)
                    .children(figures.map(|figures| {
                        let number =
                            div().w(px(6. + 8.6 * figures as f32)).flex_none().flex().justify_end().child(figure(20., 22., number));
                        number.text_color(if here { paper.lamp } else { paper.quiet })
                    }))
                    .child(match above {
                        None => name.flex_1(),
                        // The part it lies in, as far as there is room behind its name.
                        Some(above) => div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(name.flex_none().max_w_full())
                            .child(title(14., 20., above).flex_1().min_w_0().truncate().text_color(paper.quiet)),
                    })
                    .when(row.marks > 0, |line| {
                        let flag = div().id("flag").child(icon_on(24., FLAG, 16., 1.6, paper.quiet, true));
                        line.child(flag.tooltip(paper.hint(plural("ui.bookmarks", row.marks as u64))))
                    })
                    .child(say(600., 14., 18., time).flex_none().text_color(paper.quiet))
                    .on_click(jump)
                    .into_any_element()
            };
            range.map(line).collect()
        });
        // While the sheet gets lower for a few that were found, they already lie beside the field.
        let above = (self.tall.at - count as f32 * CHAPTER).max(0.);
        ui::rows("contents", &self.list, count, CHAPTER, make).pad(above, 0.).bar(scroll_look(&paper)).size_full().into_any_element()
    }

    /// The foot of the bookmarks: one for the pages that are open, or its removal.
    fn mark_here(&self, cx: &mut Context<Self>) -> Div {
        let (paper, reader) = (self.paper.at, self.kit.reader.read(cx));
        let marked = reader.spread().is_some_and(|spread| spread.pages.iter().any(|page| reader.marks_on(page).next().is_some()));
        let toggle = self.kit.reader.clone();
        let words = t(if marked { "ui.mark.off" } else { "ui.mark.on" });
        let here = paper
            .press("here")
            .flex_1()
            .h_full()
            .px(px(12.))
            .rounded(px(10.))
            .gap(px(10.))
            .child(icon_on(24., FLAG, 21., 1.7, if marked { paper.lamp } else { paper.quiet }, marked))
            .child(say(600., 15., 19., words))
            .on_click(move |_, _, cx| toggle.update(cx, |reader, cx| reader.toggle_mark(cx)));
        let undo = self.removed.clone().map(|mark| {
            let back = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.removed = None;
                this.kit.reader.update(cx, |reader, cx| reader.set_mark(mark.place, true, cx));
            });
            pill("undo", t("reader.mark.undo"), &paper).on_click(back)
        });
        div().h(px(FOOT)).flex().items_center().gap(px(8.)).child(here).children(undo)
    }

    fn marks(&self, cx: &mut Context<Self>) -> AnyElement {
        let marks = self.kit.reader.read(cx).marks();
        if marks.is_empty() {
            return self.nothing(t("reader.no.marks"));
        }
        let (paper, count) = (self.paper.at, marks.len());
        let make = cx.processor(move |this: &mut Self, range: Range<usize>, _, cx| {
            let line = |at: usize| {
                let mark = marks[at].clone();
                let peek = this.kit.reader.read(cx).at(mark.place);
                let place = listed(&peek.heading.title(), &fill("ui.page", &[("n", &peek.page.to_string())]));
                let words = div()
                    .flex_1()
                    .min_w_0()
                    .child(title(17., 24., mark.words.clone()).truncate())
                    .child(say(500., 14., 18., place).text_color(paper.quiet).truncate());
                let to = mark.place;
                let remove = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.kit.reader.update(cx, |reader, cx| reader.set_mark(mark.place, false, cx));
                    this.removed = Some(mark.clone());
                    cx.notify();
                });
                let cross = paper.round(("remove", at), CROSS, 32.).tooltip(paper.hint(t("reader.mark.remove"))).on_click(remove);
                // It lies over the end of the words, which have the whole line for themselves otherwise.
                let cross = div()
                    .absolute()
                    .right(px(8.))
                    .rounded(px(16.))
                    .bg(paper.shelf)
                    .invisible()
                    .group_hover("mark", |s| s.visible())
                    .child(cross);
                this.line(at)
                    .relative()
                    .group("mark")
                    .child(words)
                    .child(cross)
                    .on_click(cx.listener(move |this, _, window, cx| this.jump(to, window, cx)))
                    .into_any_element()
            };
            range.map(line).collect()
        });
        rows("marks", &self.list, count, MARK, make).bar(scroll_look(&paper)).size_full().into_any_element()
    }

    fn found(&self, cx: &mut Context<Self>) -> AnyElement {
        let reader = self.kit.reader.read(cx);
        let (count, busy, asked) = (reader.found().len(), reader.is_searching(), !reader.query().is_empty());
        if count == 0 {
            let words = match (asked, busy) {
                (false, _) => "reader.search.how",
                (_, true) => "reader.search.busy",
                _ => "ui.not.found",
            };
            return self.nothing(t(words));
        }
        let (paper, chosen, lines, sections) = (self.paper.at, self.hit, self.found_lines(cx), reader.sections());
        let chapters = lines.iter().filter(|line| matches!(line, Line::Chapter(_))).count();
        let sum = if count >= MOST {
            fill("reader.search.most", &[("n", &numbers::grouped(count as u64))])
        } else {
            let (sum, chapters) = (plural("reader.search.sum", count as u64), plural("reader.search.chapters", chapters as u64));
            fill("reader.search.sum.in", &[("sum", &sum), ("chapters", &chapters)])
        };
        let all = lines.len();
        let make = cx.processor(move |this: &mut Self, range: Range<usize>, _, cx| {
            let line = |at: usize| {
                let reader = this.kit.reader.read(cx);
                match lines[at] {
                    Line::Chapter(chapter) => div()
                        .h_full()
                        .px(px(12.))
                        .pb(px(3.))
                        .flex()
                        .items_end()
                        .children(
                            sections
                                .get(chapter)
                                .map(|row| title(15., 20., row.heading.title()).flex_1().truncate().text_color(paper.quiet)),
                        )
                        .into_any_element(),
                    Line::Hit(n) => {
                        // While the next search runs the list may already be shorter.
                        let Some(hit) = reader.found().get(n) else { return div().into_any_element() };
                        let page = reader.at(hit.place()).page.to_string();
                        let words = |text: SharedString| title(16., 22., text);
                        let text = div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .overflow_hidden()
                            .text_color(paper.text)
                            .child(words(hit.lead(18).to_owned().into()).flex_none())
                            .child(words(hit.found.clone()).flex_none().text_color(paper.lamp))
                            .child(words(hit.after.clone()).flex_1().min_w_0().truncate());
                        this.line(n)
                            .when(chosen == Some(n), |line| line.bg(paper.well))
                            .child(text)
                            .child(say(600., 14., 18., page).flex_none().text_color(paper.quiet))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.show_hit(n, cx);
                                this.close(window, cx);
                            }))
                            .into_any_element()
                    }
                }
            };
            range.map(line).collect()
        });
        let head = div().h(px(30.)).px(px(12.)).child(say(600., 14., 18., sum).text_color(paper.quiet));
        let list = rows("found", &self.list, all, FOUND, make).bar(scroll_look(&paper)).flex_1().w_full();
        div().size_full().flex().flex_col().child(head).child(list).into_any_element()
    }

    // ---- Over the page ----------------------------------------------------------------------------------------------

    /// What can be done with marked words and their place.
    pub fn word_menu(&self, chosen: Chosen, cx: &mut Context<Self>) -> Div {
        /// Words of this length can be looked for; more of them stand hardly twice in a book.
        const FOUND: usize = 36;
        let (view, name) = (cx.entity(), chosen.clone());
        let act = move |act: fn(&mut Self, &SharedString, Place, &mut Window, &mut Context<Self>)| {
            let (view, chosen) = (view.clone(), name.clone());
            move |window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.close(window, cx);
                    act(this, &chosen.text, chosen.place(), window, cx);
                });
            }
        };
        let mut items = Vec::new();
        if !chosen.text.is_empty() {
            let copy = act(|_, words, _, _, cx| ui::clipboard::write(words.to_string(), cx));
            items.push(Item::new(t("ui.field.copy"), copy).icon(COPY).hint("Ctrl+C"));
        }
        // The paragraph is marked, and the same menu goes on with it. This line stays then: the others keep their places under the mouse.
        if let Some(whole) = self.paragraph_of(&chosen, cx) {
            let (view, more) = (cx.entity(), whole != chosen);
            let all = move |_: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.layer.change(|open| *open = Open::Words(whole.clone()));
                    cx.notify();
                })
            };
            items.push(Item::new(t("reader.word.all"), all).icon(PARAGRAPH).on(more));
        }
        // A comma alone is nothing to look for.
        let is_word = chosen.text.chars().any(char::is_alphanumeric);
        if is_word && chosen.text.chars().count() <= FOUND && !chosen.text.contains('\n') {
            let find = act(|this, word, _, window, cx| {
                this.toggle(Open::Search, window, cx);
                this.search.update(cx, |field, cx| field.set_text(word, cx));
                this.kit.reader.update(cx, |reader, cx| reader.search(word, cx));
            });
            items.push(Item::new(fill("reader.word.find", &[("word", &chosen.text)]), find).icon(LOOK));
        }
        let mark = act(|this, _, place, _, cx| this.kit.reader.update(cx, |reader, cx| reader.set_mark(place, true, cx)));
        items.push(Item::new(t("reader.word.mark"), mark).icon(MARK_SIGN));
        let light = act(|this, _, place, _, cx| {
            this.kit.reader.update(cx, |reader, cx| {
                if reader.auto().is_none() {
                    reader.toggle_auto(cx);
                }
                reader.auto_from(place.offset, cx);
                reader.hold_auto(false, cx);
            })
        });
        items.push(Item::new(t("reader.word.auto"), light).icon(LIGHT));
        menu(&menu_look(&self.paper.at), items)
    }

    // ---- Type -------------------------------------------------------------------------------------------------------

    /// What one changes while reading; everything else is on the page of the settings.
    pub fn type_sheet(&self, cx: &mut Context<Self>) -> Div {
        let (paper, letters) = (self.paper.at, self.letters.clone());
        // Faces of books, each written in itself. One of Windows that was chosen in the settings stands in the last place.
        let mut faces: [(SharedString, SharedString); 4] = [
            ("".into(), "Spectral".into()),
            (Face::Book.family(), "Literata".into()),
            (Face::Soft.family(), "Ysabeau".into()),
            ("Georgia".into(), "Georgia".into()),
        ];
        if faces.iter().all(|(family, _)| *family != letters.face) {
            faces[3] = (letters.face.clone().into(), letters.face.clone().into());
        }
        let own = faces[3].0 == "Georgia";
        let face = |(n, (family, name)): (usize, (SharedString, SharedString))| {
            let chosen = letters.face == family;
            let kind = if n == 3 && !own { name.clone() } else { t(if n == 2 { "ui.sans" } else { "ui.serif" }) };
            let sample = Type { face: family.to_string(), ..Type::default() };
            // A name that is too long begins at its place and goes softly at the end of it.
            paper
                .press(("face", n))
                .flex_col()
                .justify_center()
                .flex_1()
                .min_w_0()
                .h(px(76.))
                .rounded(px(12.))
                .border_2()
                .border_color(if chosen { paper.lamp } else { paper.quiet.opacity(0.25) })
                .overflow_hidden()
                .child(sample.written(26., 36., t("reader.letters"), cx))
                .child(say(500., 13., 17., name).max_w(px(60.)).truncate().text_color(if chosen { paper.text } else { paper.quiet }))
                .tooltip(paper.hint(kind))
                .on_click(cx.listener(move |this, _, _, cx| this.change_type(|letters| letters.face = family.to_string(), cx)))
        };
        // Three or two drawings side by side, one of them chosen.
        let choice = |key: &'static str, now: usize, signs: &'static [(&'static str, &'static str)], set: fn(&mut Type, usize)| {
            let one = |(n, (d, hint)): (usize, &(&'static str, &'static str))| {
                let press = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.change_type(|letters| set(letters, n), cx));
                paper
                    .press((key, n))
                    .w(px(46.))
                    .h(px(34.))
                    .rounded(px(17.))
                    .justify_center()
                    .when(n == now, |one| one.bg(paper.well).text_color(paper.lamp))
                    .child(sign(d, 20., 1.5))
                    .tooltip(paper.hint(t(hint)))
                    .on_click(press)
            };
            let signs = div()
                .flex()
                .rounded(px(17.))
                .bg(paper.floor.opacity(0.6))
                .text_color(paper.quiet)
                .children(signs.iter().enumerate().map(one));
            div().mt(px(10.)).flex().items_center().justify_between().child(say(600., 15., 19., t(key))).child(signs)
        };
        // The same signs, but every one of them is on or off for itself.
        let switch = |(n, (d, hint, on, set)): (usize, Switch)| {
            let press = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.change_type(|letters| set(letters, !on), cx));
            paper
                .press(("switch", n))
                .w(px(44.))
                .h(px(34.))
                .rounded(px(17.))
                .justify_center()
                .text_color(if on { paper.lamp } else { paper.quiet })
                .bg(if on { paper.well } else { paper.floor.opacity(0.6) })
                .child(sign(d, 20., 1.5))
                .tooltip(paper.hint(t(hint)))
                .on_click(press)
        };
        let switches: [Switch; 3] = [
            (JUSTIFY, "reader.justify", letters.justify, |letters, on| letters.justify = on),
            (HYPHENS, "reader.hyphens", letters.hyphens, |letters, on| letters.hyphens = on),
            (INDENT, "reader.indent", letters.indent, |letters, on| letters.indent = on),
        ];
        let switches = div().flex().gap(px(3.)).children(switches.into_iter().enumerate().map(switch));
        const WIDE: [Width; 3] = [Width::Narrow, Width::Normal, Width::Wide];
        const WIDTHS: [(&str, &str); 3] = [
            ("M7.5 5H12.5M7.5 8.3H12.5M7.5 11.7H12.5M7.5 15H12.5", "reader.width.0"),
            ("M5 5H15M5 8.3H15M5 11.7H15M5 15H15", "reader.width.1"),
            ("M2.5 5H17.5M2.5 8.3H17.5M2.5 11.7H17.5M2.5 15H17.5", "reader.width.2"),
        ];
        const PAGES: [(&str, &str); 3] = [
            // As much as goes from one edge of the window to the other.
            ("M2 4.5V15.5M18 4.5V15.5M5 10H15M7.6 7.4L5 10L7.6 12.6M12.4 7.4L15 10L12.4 12.6", "reader.auto"),
            ("M6 3.5H14V16.5H6Z", "reader.one"),
            ("M2.5 4.5H9.2V15.5H2.5ZM10.8 4.5H17.5V15.5H10.8Z", "reader.two"),
        ];
        const COLUMNS: [Columns; 3] = [Columns::Auto, Columns::One, Columns::Two];
        // The line stays when there is nothing to undo: the sheet stands on the bar, and all above it would move.
        let foot = div().mt(px(12.)).h(px(32.)).flex().items_center().justify_center();
        let width = WIDE
            .iter()
            .position(|&width| PageMargin::Side.get(&Type { width, ..Type::default() }) == PageMargin::Side.get(&letters))
            .unwrap_or(usize::MAX);
        type Adjust = Rc<dyn Fn(&mut Type, i32)>;
        let adjust_row = |key: &'static str, text: SharedString, value: i32, (min, max): (i32, i32), step: i32, set: Adjust| {
            let adjust = |more: bool| {
                let next = if more { value + step } else { value - step };
                let set = set.clone();
                let button = paper
                    .press((key, more as usize))
                    .w(px(42.))
                    .h(px(34.))
                    .rounded(px(17.))
                    .justify_center()
                    .child(glyph(if more { PLUS } else { MINUS }, 18.));
                if (more && value == max) || (!more && value == min) {
                    button.opacity(0.35)
                } else {
                    button.on_click(cx.listener(move |this, _, _, cx| this.change_type(|page| set(page, next), cx)))
                }
            };
            let controls = div()
                .flex()
                .items_center()
                .rounded(px(17.))
                .bg(paper.floor.opacity(0.6))
                .child(adjust(false))
                .child(figure(20., 24., text).w(px(54.)).text_center())
                .child(adjust(true));
            div().mt(px(8.)).flex().items_center().justify_between().child(say(600., 15., 19., t(key))).child(controls)
        };
        let spacing = Spacing::ALL.map(|kind| {
            let set = Rc::new(move |page: &mut Type, tick| kind.set(page, tick));
            adjust_row(kind.key(), numbers::decimals(kind.value(&letters), 2), kind.tick(&letters), kind.range(), 1, set)
        });
        let margins = PageMargin::ALL.map(|margin| {
            let value = margin.get(&letters);
            let (min, max) = margin.bounds();
            let set = Rc::new(move |page: &mut Type, next: i32| margin.set(page, next as u16));
            adjust_row(margin.key(), value.to_string().into(), value.into(), (min.into(), max.into()), 8, set)
        });
        let columns = COLUMNS.iter().position(|columns| *columns == letters.columns).unwrap_or(0);
        let foot = if letters.is_usual() {
            foot.child(say(600., 14., 18., t("reader.usual")).text_color(paper.quiet))
        } else {
            let usual = |letters: &mut Type| *letters = letters.usual();
            let back = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.change_type(usual, cx));
            let button = paper.press("usual").h_full().px(px(14.)).rounded(px(16.)).child(say(600., 14., 18., t("reader.usual.back")));
            foot.child(button.on_click(back))
        };
        sheet(&paper)
            .w(px(382.))
            .p(px(18.))
            .child(div().flex().gap(px(8.)).children(faces.into_iter().enumerate().map(face)))
            .child(self.size_slider(cx))
            .children(spacing)
            .child(choice("reader.width", width, &WIDTHS, |letters, n| {
                letters.width = WIDE[n];
                letters.side = None;
            }))
            .child(choice("ui.pages", columns, &PAGES, |letters, n| letters.columns = COLUMNS[n]))
            .children(margins)
            .child(
                div().mt(px(10.)).flex().items_center().justify_between().child(say(600., 15., 19., t("reader.setting"))).child(switches),
            )
            .child(
                div()
                    .mt(px(14.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(say(600., 15., 19., t("settings.day")))
                    .child(self.papers(cx)),
            )
            .child(foot)
            .child(self.all_settings(cx))
    }

    /// The way to everything else that can be set.
    fn all_settings(&self, cx: &Context<Self>) -> Div {
        let more = pill("more", t("reader.type.more"), &self.paper.at);
        let more = more.on_click(cx.listener(|this, _, window, cx| {
            this.close(window, cx);
            this.kit.clone().settings(Topic::Page, window, cx);
        }));
        div().mt(px(6.)).flex().justify_center().child(more)
    }

    /// The page takes the size under the hand as soon as the last one is seen: every size has to be set and its letters drawn, and a hand goes
    /// through ten of them in a second. `now`: it lets go.
    pub fn follow_size(&mut self, now: bool, cx: &mut Context<Self>) {
        let Some(held) = self.size_held else { return };
        let size = (page::SMALLEST + held * (page::LARGEST - page::SMALLEST)).round();
        let ready = self.shown == self.letters && !self.leap.way.moving() && self.kit.reader.read(cx).is_set();
        if size != self.letters.size && (now || ready) {
            self.change_type(|letters| letters.size = size, cx);
        }
    }

    /// A small arc without a bend: the dot is pulled between a small and a large letter.
    fn size_slider(&self, cx: &Context<Self>) -> Div {
        const LONG: f32 = 216.;
        let (paper, view) = (self.paper.at, cx.entity());
        let share = self.size_held.unwrap_or((self.letters.size - page::SMALLEST) / (page::LARGEST - page::SMALLEST));
        let (left, y) = (0.5, 20.);
        let mut line = Drawing::new();
        let dot = left + share * LONG;
        line.line(&format!("M{left} {y}H{}", left + LONG), 1.4, paper.quiet.opacity(0.5)).round(
            &format!("M{left} {y}H{dot}"),
            3.,
            paper.lamp,
        );
        line.dot((dot, y), 13., paper.lamp.opacity(0.2)).dot((dot, y), 6.5, paper.lamp);
        let pull = scrub("size", move |s, _, cx| {
            view.update(cx, |this, cx| {
                // The dot stays under the hand, the letters go from size to size.
                if s.held() {
                    this.size_held = Some(s.along());
                    this.follow_size(false, cx);
                } else if s.phase == Phase::Up {
                    this.follow_size(true, cx);
                    this.size_held = None;
                }
                if s.held() || s.phase == Phase::Up {
                    cx.notify();
                }
            });
        });
        let letter = |size: f32, by: f32, key: &'static str| {
            paper
                .press(key)
                .w(px(36.))
                .h(px(40.))
                .rounded(px(18.))
                .justify_center()
                .child(ui::words(Face::Serif, 400., size, 40., t("ui.sample")))
                .tooltip(paper.hint(t(key)))
                .on_click(cx.listener(move |this, _, _, cx| this.bigger(by, cx)))
        };
        div()
            .mt(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .child(letter(15., -1., "reader.smaller"))
            .child(div().relative().w(px(LONG + 1.)).h(px(40.)).child(Rc::new(line).show()).child(pull.reach(6.)))
            .child(letter(27., 1., "reader.bigger"))
            .child(figure(20., 24., numbers::decimal(self.letters.size)).w(px(34.)).text_center().text_color(paper.title))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn a_line_comes_into_view_by_whole_lines() {
        // Nine lines are shown, from the tenth on, and two shall be seen around the one that is meant.
        assert_eq!([12, 15, 16].map(|line| first_line(line, 10, 9, 2)), [10, 10, 10]);
        assert_eq!([17, 30, 11, 1].map(|line| first_line(line, 10, 9, 2)), [11, 24, 9, 0]);
    }

    #[test]
    fn the_list_never_lies_over_the_word_that_was_found() {
        // At the left end of the bar and at its right end, 402 from the top of the window.
        let at = |now: f32, word: (f32, f32)| aside(now, 580., |aside| lies_over((190. + aside, 402.), (word.0, word.1, 50., 24.)));
        // Low on the left page it goes to the right, and it comes back only when it has to.
        assert_eq!((at(0., (300., 489.)), at(580., (300., 489.)), at(580., (300., 120.)), at(580., (900., 600.))), (580., 580., 580., 0.));
        assert_eq!((at(0., (300., 200.)), at(0., (1000., 600.))), (0., 0.));
        // On a single page in the middle too.
        assert_eq!((at(0., (560., 500.)), at(580., (980., 500.)), at(0., (690., 500.))), (580., 0., 0.));
    }

    #[test]
    fn lines_are_found_by_their_number_and_their_name() {
        let line = |title: &str, level: u8, over| Row { level, over, heading: crate::book::heading(title), ..Row::default() };
        let rows = [
            line("Part 1. Autumn", 0, true),
            line("Section 1.4", 1, true),
            line("Chapter 1. The sea", 2, false),
            line("Chapter 14. A letter", 2, false),
            line("Winter", 0, true),
            line("Chapter 2", 1, false),
        ];
        let found = |typed: &str| fitting(&rows, typed);
        assert_eq!((found(" ").len(), found("1"), found("14"), found("chapter 14")), (6, vec![0, 1, 2, 3], vec![3], vec![3]));
        assert_eq!((found("section 1.4"), found("LETTER"), found("winter"), found("x")), (vec![1], vec![3], vec![4], vec![]));
        assert_eq!(
            [over(&rows, 0), over(&rows, 1), over(&rows, 3), over(&rows, 4), over(&rows, 5)],
            [None, Some(0), Some(1), None, Some(4)]
        );
    }

    #[test]
    fn found_places_stand_under_their_chapters() {
        let hit = |chapter: usize| Hit { chapter, chars: 0..1, share: 0., before: "".into(), found: "".into(), after: "".into() };
        let lines = found_lines(&[hit(2), hit(2), hit(5)], |place| place.chapter);
        assert_eq!(lines, [Line::Chapter(2), Line::Hit(0), Line::Hit(1), Line::Chapter(5), Line::Hit(2)]);
        assert!(found_lines(&[], |_| 0).is_empty());
    }
}
