//! Where every book stands on the shelf, and the way there: whenever something changes, all books go from where they are to
//! where they belong in one movement. All numbers are design units, counted from the beginning of the shelf.
use crate::{
    look::spines::Spine,
    look::weighty,
    model::Section,
    ui::{Ease, Face, Mix, Moves, curve},
};
use gpui::{App, SharedString};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

/// A book in the row. With three tags it stands in three groups: the second number tells them apart.
pub type Key = (usize, usize);

/// Between two books of a group, and between two that show their covers; the empty place that the open book left; the hinge between a
/// spine and its cover.
const GAP: f32 = 4.;
const FACED: f32 = 18.;
pub const EMPTY: f32 = 36.;
/// The flap of the jacket beside the cover of a book that is pulled out: there stand its words.
pub const FLAP: f32 = 170.;
pub const HINGE: f32 = 2.;
/// Room before and after a book that is pulled out, and after the last one of a group.
const BEFORE: f32 = 8.;
const AFTER: f32 = 12.;
const AT_END: f32 = 6.;
/// Between two groups: when they do not fit and scroll, and at most when they do: all of them stand together under the lamp.
const APART: f32 = 24.;
const FAR: f32 = 150.;
/// Behind a name, before whatever comes next.
const AIR: f32 = 14.;
/// The size of a name, and what is reckoned for it: its letters may come out a little wider.
const NAME: (f32, f32) = (20., 21.);
/// On a shelf that scrolls anyway a group with one thin book is as wide as its name, up to this width.
const NAMED: f32 = 170.;
/// A group shows how many books it has from this number on.
const COUNTED: usize = 5;

/// A book at one moment.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stand {
    pub x: f32,
    /// How far it is pulled out: 0 a spine among others, 1 the whole cover beside it, and the flap with its words.
    pub out: f32,
    /// How much its cover stands beside it anyway: 1 on a small shelf.
    pub face: f32,
    /// 1 for the place that the open book left.
    pub gap: f32,
    /// 0 for a book that is not shown any more or not yet.
    pub here: f32,
}

impl Mix for Stand {
    fn mix(self, to: Self, share: f32) -> Self {
        let m = |a: f32, b: f32| a.mix(b, share);
        Self {
            x: m(self.x, to.x),
            out: m(self.out, to.out),
            face: m(self.face, to.face),
            gap: m(self.gap, to.gap),
            here: m(self.here, to.here),
        }
    }
}

impl Stand {
    /// How much of its cover is turned to the front.
    pub fn front(&self) -> f32 {
        self.out.max(self.face)
    }

    /// The width that it takes now.
    pub fn width(&self, spine: &Spine) -> f32 {
        spine.w.mix(EMPTY, self.gap) + self.front() * (HINGE + spine.cover()) + self.out * FLAP
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slot {
    pub key: Key,
    /// Its place in the row of books; None for one that is going away.
    pub at: Option<usize>,
    from: Stand,
    to: Stand,
}

/// The name under a group.
#[derive(Clone, PartialEq, Debug)]
pub struct Label {
    pub name: SharedString,
    pub note: Option<SharedString>,
    /// A thin line goes on to the end of the group.
    pub line: bool,
    /// Left edge, width, how much it is seen.
    from: [f32; 3],
    to: [f32; 3],
}

/// What the shelf is laid out from.
pub struct Books<'a> {
    pub sections: &'a [Section],
    pub spines: &'a [Arc<Spine>],
    /// The open book leaves a gap; one book may be pulled out.
    pub open: usize,
    pub pulled: Option<Key>,
    /// Words beside the name of a long group.
    pub note: &'a dyn Fn(&[usize]) -> SharedString,
    /// The name of the group that is left over, and of a shelf without groups.
    pub rest: SharedString,
    pub whole: SharedString,
    /// The width that fits without scrolling.
    pub room: f32,
}

pub struct Row {
    pub slots: Vec<Slot>,
    pub labels: Vec<Label>,
    /// Everything, and whether it is more than fits.
    pub width: f32,
    pub scrolls: bool,
    /// So few books that all of them show their covers.
    faces: bool,
    share: Ease,
}

impl Moves for Row {
    fn step(&mut self) -> bool {
        let moved = self.share.step();
        if moved && !self.share.moving() {
            self.slots.retain(|slot| slot.to.here > 0.);
            self.labels.retain(|label| label.to[2] > 0.);
        }
        moved
    }
}

/// One group, counted from its own left edge.
struct Group {
    slots: Vec<(Key, usize, Stand)>,
    label: Option<(SharedString, Option<SharedString>, bool, f32, f32)>,
    width: f32,
}

/// The largest height of books whose covers all have room beside their spines, as a share of the highest one in the sketch, when `others` of
/// them stand beside the place of the open one. None when there are too many: nobody makes books small to show their faces.
pub fn high_with_faces(room: f32, others: usize) -> Option<f32> {
    /// The highest book of the sketch, and a spine that is wide.
    const BOOK: (f32, f32) = (350., 80.);
    const LEAST: f32 = 0.7;
    let one = (room - EMPTY - FLAP - FACED) / others.max(1) as f32 - FACED - HINGE - BOOK.1;
    Some(one * 1.5 / BOOK.0).filter(|high| *high >= LEAST)
}

impl Books<'_> {
    /// Whether every book has room for its cover, and one of them for its flap besides: a small shelf shows its faces instead of three
    /// spines in the dark. It does not depend on what is pulled out, so nothing closes because of that.
    fn has_room_for_faces(&self) -> bool {
        let books = self.sections.iter().flat_map(|section| &section.books).filter_map(|&book| Some((book, self.spines.get(book)?)));
        let wide = |(book, spine): (usize, &Arc<Spine>)| FACED + if book == self.open { EMPTY } else { spine.w + HINGE + spine.cover() };
        let between = self.sections.len().saturating_sub(1) as f32 * (APART - FACED);
        books.map(wide).sum::<f32>() + between + FLAP <= self.room
    }

    /// `allow`: how far a name may go beside its books; `named`: the groups make room for their names.
    fn groups(&self, allow: f32, faces: bool, named: bool, cx: &App) -> Vec<Group> {
        let (mut seen, mut at) = (HashMap::<usize, usize>::new(), 0);
        let (mut groups, mut sections) = (Vec::new(), Vec::new());
        for section in self.sections {
            let (mut x, mut slots) = (0., Vec::new());
            for (k, &book) in section.books.iter().enumerate() {
                let nth = seen.entry(book).or_default();
                let key = (book, *nth);
                *nth += 1;
                let place = at;
                at += 1;
                let last = k + 1 == section.books.len();
                let after = match () {
                    _ if last => 0.,
                    _ if faces => FACED,
                    _ => GAP,
                };
                let Some(spine) = self.spines.get(book) else { continue };
                let plain = Stand { x, out: 0., face: if faces { 1. } else { 0. }, gap: 0., here: 1. };
                if book == self.open {
                    // The light falls into the place it left.
                    slots.push((key, place, Stand { gap: 1., face: 0., ..plain }));
                    x += EMPTY + after;
                } else if self.pulled == Some(key) {
                    x += BEFORE;
                    let out = Stand { x, out: 1., ..plain };
                    slots.push((key, place, out));
                    x += out.width(spine) + if last { AT_END } else { AFTER.max(after) };
                } else {
                    slots.push((key, place, plain));
                    x += plain.width(spine) + after;
                }
            }
            if !slots.is_empty() {
                let allow = if named { allow.max(NAMED - x) } else { allow };
                let label = self.label(section, x, allow.max(16.), cx);
                let name = label.as_ref().map_or(0., |label| label.4 - AIR);
                groups.push(Group { slots, label, width: if named { x.max(name) } else { x } });
                sections.push(section);
            }
        }
        self.end_at_margin(&mut groups, &sections, allow, cx);
        groups
    }

    /// The last name may be longer than its group, and after that there is only the margin: it ends where the books end and begins before
    /// them. The name before it leaves it that room.
    fn end_at_margin(&self, groups: &mut [Group], sections: &[&Section], allow: f32, cx: &App) {
        let Some((last, others)) = groups.split_last_mut() else { return };
        let Some((.., left, wide)) = last.label.as_mut() else { return };
        let over = (*wide - AIR) * NAME.0 / NAME.1 - last.width;
        if over <= 0. {
            return;
        }
        if others.is_empty() {
            // The only group stands in the middle under the lamp, and so does its name.
            *left = -over / 2.;
            return;
        }
        *left = -over;
        let place = others.len() - 1;
        others[place].label = self.label(sections[place], others[place].width, (allow - over).max(0.), cx);
    }

    fn label(&self, section: &Section, width: f32, allow: f32, cx: &App) -> Option<(SharedString, Option<SharedString>, bool, f32, f32)> {
        let name = match section {
            section if section.rest => &self.rest,
            section if section.title.is_empty() => &self.whole,
            section => &section.title,
        };
        let name = name.clone();
        let long = Face::Narrow.width(900., &name, cx) * NAME.1 + AIR;
        let w = width.max(long.min(width + allow));
        let note = (section.books.len() >= COUNTED).then(|| (self.note)(&section.books));
        let wide = |note: &SharedString| Face::Sans.width(600., note, cx) * 14. + 10.;
        let note = note.filter(|note| long + wide(note) + 10. < w);
        let line = w - long - note.as_ref().map_or(0., wide) > 48.;
        (w > 30.).then_some((name, note, line, 0., w))
    }
}

/// Time to pull a book out.
pub const PULL: Duration = Duration::from_millis(240);
/// Time for all books together to open or to close.
const OPENS: Duration = Duration::from_millis(460);

impl Row {
    pub fn new() -> Self {
        Self { slots: Vec::new(), labels: Vec::new(), width: 0., scrolls: false, faces: false, share: Ease::new(1.) }
    }

    pub fn now(&self, slot: &Slot) -> Stand {
        slot.from.mix(slot.to, self.share.at)
    }

    /// Where it will be when everything has come to rest.
    pub fn goal(&self, slot: &Slot) -> Stand {
        slot.to
    }

    /// Left edge, width and presence of a name.
    pub fn label(&self, label: &Label) -> [f32; 3] {
        label.from.mix(label.to, self.share.at)
    }

    pub fn find(&self, key: Key) -> Option<&Slot> {
        self.slots.iter().find(|slot| slot.key == key)
    }

    /// Lays the shelf out anew. `time`: how long everything goes to its new place, None for at once.
    pub fn arrange(&mut self, books: &Books, time: Option<Duration>, cx: &App) {
        // First with little room for the names, then with the room that is left between the groups.
        let between = |groups: &[Group]| groups.len().saturating_sub(1).max(1) as f32;
        let sum = |groups: &[Group]| groups.iter().map(|group| group.width).sum::<f32>();
        let faces = books.has_room_for_faces();
        let tight = books.groups(16., faces, false, cx);
        let scrolls = sum(&tight) + tight.len().saturating_sub(1) as f32 * APART > books.room;
        // Never more than that: a long name ends before the next group.
        let groups = books.groups(((books.room - sum(&tight)) / between(&tight)).min(FAR) - 8., faces, scrolls, cx);
        let inner = sum(&groups) + groups.len().saturating_sub(1) as f32 * APART;
        self.scrolls = inner > books.room;
        let gap = if self.scrolls { APART } else { ((books.room - sum(&groups)) / between(&groups)).clamp(APART, FAR) };
        let old: HashMap<Key, Stand> = self.slots.iter().map(|slot| (slot.key, self.now(slot))).collect();
        // A name goes with its books, however far: it never stands there twice.
        let mut old_labels: Vec<(SharedString, [f32; 3])> =
            self.labels.iter().map(|label| (label.name.clone(), self.label(label))).filter(|(_, stand)| stand[2] > 0.).collect();
        // Everything stands in the middle, under the lamp.
        let wide = sum(&groups) + groups.len().saturating_sub(1) as f32 * gap;
        let mut x = if self.scrolls { 0. } else { ((books.room - wide) / 2.).round() };
        let (mut slots, mut labels) = (Vec::new(), Vec::<Label>::new());
        for group in groups {
            for (key, at, stand) in group.slots {
                let to = Stand { x: (stand.x + x).round(), ..stand };
                let from = old.get(&key).copied().unwrap_or(Stand { here: 0., ..to });
                slots.push(Slot { key, at: Some(at), from, to });
            }
            if let Some((name, note, line, left, w)) = group.label {
                let to = [(left + x).round(), w, 1.];
                let known = old_labels.iter().enumerate().filter(|(_, (old, _))| *old == name);
                let near = known.min_by(|(_, a), (_, b)| (a.1[0] - to[0]).abs().total_cmp(&(b.1[0] - to[0]).abs())).map(|(at, _)| at);
                let from = near.map_or([to[0], to[1], 0.], |near| old_labels.swap_remove(near).1);
                labels.push(Label { name, note, line, from, to });
            }
            x += group.width + gap;
        }
        self.width = if self.scrolls { inner } else { books.room };
        if time.is_some() && self.stands_as(&slots, &labels) {
            return;
        }
        if time.is_none() {
            slots.iter_mut().for_each(|slot| slot.from = slot.to);
            labels.iter_mut().for_each(|label| label.from = label.to);
        } else {
            // What is not shown any more goes away where it stands.
            let there: HashSet<Key> = slots.iter().map(|slot| slot.key).collect();
            for (key, from) in old.into_iter().filter(|(key, from)| !there.contains(key) && from.here > 0.) {
                slots.push(Slot { key, at: None, from, to: Stand { here: 0., ..from } });
            }
            for (name, from) in old_labels {
                labels.push(Label { name, note: None, line: false, from, to: [from[0], from[1], 0.] });
            }
        }
        (self.slots, self.labels) = (slots, labels);
        // More books have come, or fewer are left: all of them close or open in the movement in which the others come or go.
        let time = if self.faces == faces { time } else { time.map(|time| time.max(OPENS)) };
        self.faces = faces;
        self.share = Ease::new(0.).time(time.unwrap_or(PULL)).curve(weighty);
        if time.is_some() { self.share.to(1.) } else { self.share.set(1.) }
    }

    /// Whether everything already is, or is on its way to, where it belongs. The model tells of a change every minute.
    fn stands_as(&mut self, slots: &[Slot], labels: &[Label]) -> bool {
        let staying = self.slots.iter().filter(|slot| slot.to.here > 0.);
        let same =
            staying.clone().count() == slots.len() && staying.zip(slots).all(|(a, b)| a.key == b.key && a.at == b.at && a.to == b.to);
        let known = |new: &Label| {
            self.labels.iter().any(|old| (&old.name, &old.note, old.line, old.to) == (&new.name, &new.note, new.line, new.to))
        };
        same && labels.iter().all(known) && labels.len() == self.labels.iter().filter(|label| label.to[2] > 0.).count()
    }

    /// The hand holds the movement at this share of its way.
    pub fn hold(&mut self, share: f32) {
        self.share.set(share.clamp(0., 1.));
    }

    pub fn held(&self) -> f32 {
        self.share.at
    }

    /// It goes the rest of its way.
    pub fn let_go(&mut self) {
        self.share = Ease::new(self.share.at).time(PULL).curve(curve::out);
        self.share.to(1.);
    }

    /// The view jumped by this way: what is still on its way does not jump with it.
    pub fn shift(&mut self, by: f32) {
        self.slots.iter_mut().for_each(|slot| slot.from.x += by);
        self.labels.iter_mut().for_each(|label| label.from[0] += by);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{check, headless};
    use std::prelude::v1::test;

    fn spines(count: usize) -> Vec<Arc<Spine>> {
        let spine = Spine {
            face: Face::Narrow,
            w: 60.,
            h: 300.,
            strip: 90.,
            cut: 18.,
            falls: false,
            foot: 260.,
            size: 30.,
            lines: Vec::new(),
            number: None,
        };
        (0..count).map(|_| Arc::new(spine.clone())).collect()
    }

    fn section(title: &str, books: &[usize]) -> Section {
        Section { title: title.to_owned().into(), rest: title == "rest", books: books.to_vec() }
    }

    fn books<'a>(sections: &'a [Section], spines: &'a [Arc<Spine>], pulled: Option<Key>, room: f32) -> Books<'a> {
        Books { sections, spines, open: 0, pulled, note: &|_| "note".into(), rest: "without".into(), whole: "all".into(), room }
    }

    #[test]
    fn books_stand_side_by_side_and_make_room() {
        headless(async |cx| {
            cx.update(|cx| {
                let (sections, spines) = ([section("one", &[0, 1, 2]), section("rest", &[3, 4])], spines(5));
                let mut row = Row::new();
                row.arrange(&books(&sections, &spines, None, 916.), None, cx);
                let place = |row: &Row, book: usize| row.find((book, 0)).map(|slot| row.now(slot));
                // The open book leaves a gap in its group; the two groups stand in the middle, not too far from each other.
                let left = place(&row, 0).unwrap().x;
                check!(place(&row, 0) == Some(Stand { x: left, out: 0., face: 0., gap: 1., here: 1. }), "the gap");
                check!(place(&row, 1).unwrap().x == left + EMPTY + GAP, "its neighbour");
                let right = place(&row, 4).unwrap().x + 60.;
                check!(left > 0. && (left + right - 916.).abs() <= 1., "in the middle: {left} {right}");
                check!(place(&row, 3).unwrap().x - place(&row, 2).unwrap().x - 60. == FAR, "between the groups");
                check!(!row.scrolls && row.labels.len() == 2, "names");
                // One is pulled out: those after it go to the right, and all of it is one movement.
                row.arrange(&books(&sections, &spines, Some((1, 0)), 916.), Some(PULL), cx);
                let one = *row.find((1, 0)).unwrap();
                check!(row.now(&one).out == 0. && row.goal(&one).out == 1., "it starts where it was");
                let goal = |book: usize| row.goal(row.find((book, 0)).unwrap()).x;
                check!(goal(2) == goal(1) + 60. + HINGE + 200. + FLAP + AFTER, "room for its cover");
                // The same again changes nothing.
                let before = row.slots.clone();
                row.arrange(&books(&sections, &spines, Some((1, 0)), 916.), Some(PULL), cx);
                check!(row.slots == before, "nothing new");
                // Books that are not shown any more go away where they stand.
                row.arrange(&books(&sections[..1], &spines, None, 916.), Some(PULL), cx);
                let gone = row.slots.iter().filter(|slot| slot.at.is_none() && slot.to.here == 0.).count();
                check!(gone == 2 && row.labels.len() == 2, "two go away");
                Ok(())
            })
        });
    }

    #[test]
    fn covers_have_room_in_every_window() {
        // As in the sketch, and in a high window, where the books could be larger: a little lower they show their faces.
        assert_eq!([3, 4].map(|others| high_with_faces(1328., others).is_some_and(|high| high > 0.737)), [true, true]);
        assert_eq!((high_with_faces(1328., 5), high_with_faces(1328., 40)), (None, None));
        assert!(high_with_faces(1562., 5).is_some_and(|high| high < 0.85) && high_with_faces(1328., 0).is_some_and(|high| high > 1.05));
    }

    /// The first shelf that somebody has is small.
    #[test]
    fn a_small_shelf_shows_its_faces_and_closes_when_more_come() {
        headless(async |cx| {
            cx.update(|cx| {
                let (few, many) = ([section("one", &[0, 1, 2, 3])], [section("one", &[0, 1, 2, 3, 4, 5, 6])]);
                let (spines, room) = (spines(7), 1328.);
                let mut row = Row::new();
                row.arrange(&books(&few, &spines, None, room), None, cx);
                let goals = |row: &Row| row.slots.iter().filter(|slot| slot.at.is_some()).map(|slot| row.goal(slot)).collect::<Vec<_>>();
                let faced = |row: &Row| goals(row).iter().filter(|stand| stand.face == 1.).count();
                check!(faced(&row) == 3 && !row.scrolls, "all but the open one show their covers");
                let (first, second) = (goals(&row)[1], goals(&row)[2]);
                check!(second.x - first.x == 60. + HINGE + 200. + FACED, "a cover beside every spine: {} {}", first.x, second.x);
                // One that is pulled out adds its flap, and nobody closes because of that.
                row.arrange(&books(&few, &spines, Some((2, 0)), room), Some(PULL), cx);
                let ends = goals(&row).iter().map(|stand| stand.x + stand.width(&spines[0])).fold(0., f32::max);
                check!(faced(&row) == 3 && ends <= room, "with the flap: {ends}");
                // Three more: spines again, in one movement with those that come.
                row.arrange(&books(&many, &spines, None, room), Some(PULL), cx);
                let half = row.slots.iter().map(|slot| slot.from.mix(slot.to, 0.5)).collect::<Vec<_>>();
                check!(faced(&row) == 0 && half.iter().any(|stand| stand.face == 0.5), "they close");
                row.share.set(1.);
                // The last one is left alone: there is nothing to show, and nothing falls over.
                row.arrange(&books(&few[..0], &spines, None, room), None, cx);
                check!(row.slots.is_empty(), "nobody");
                Ok(())
            })
        });
    }

    #[test]
    fn a_long_shelf_scrolls_and_a_book_may_stand_twice() {
        headless(async |cx| {
            cx.update(|cx| {
                let spines = spines(30);
                let many: Vec<usize> = (0..30).collect();
                let sections = [section("many", &many), section("again", &[3, 4])];
                let mut row = Row::new();
                row.arrange(&books(&sections, &spines, None, 916.), None, cx);
                check!(row.scrolls && row.width > 1800., "it scrolls");
                let (first, second) = (row.find((3, 0)).unwrap(), row.find((3, 1)).unwrap());
                check!(row.now(second).x > row.now(first).x, "the same book in two groups");
                check!(row.labels[0].note.is_some() && row.labels[1].note.is_none(), "only a long group is counted");
                Ok(())
            })
        });
    }
}
