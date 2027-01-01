//! Lines onto pages. Every page has the same number of rows, so that lines of facing pages stand at the same height; only where
//! paragraphs stand apart by a part of a line the grid is finer than that.
//! Where the pages end is decided for the whole chapter at once: no line of a paragraph alone at the foot or at the head
//! of a page, no heading without text under it, and pages as full as possible. Paragraphs that can be set in one line
//! less or more without looking worse help with that.
use std::{collections::BTreeMap, ops::Range};

/// A paragraph, a heading, a picture: what a page is made of.
#[derive(Clone, Debug, Default)]
pub struct Item {
    /// Empty room above it in parts of a line, see `Grid::parts`; left out at the top of a page.
    pub above: u16,
    pub options: Vec<Choice>,
    /// Never cut between two pages.
    pub whole: bool,
    /// Not the last thing on a page.
    pub keep: bool,
    /// Rows at the beginning that stay together: beside a drop cap.
    pub together: u16,
    /// Looks lost at the head or at the foot of a page: a break between scenes.
    pub inner: bool,
    /// What it costs to begin a page with it: the second and the last line of a verse should not.
    pub clings: f32,
}

/// One way to set an item: so many rows, so much worse than the best one.
#[derive(Clone, Debug, Default)]
pub struct Choice {
    pub rows: u16,
    pub cost: f32,
    /// Bit n: row n ends inside a word. Rows after the 64th do not matter.
    pub hyphens: u64,
}

/// A part of an item on a page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub item: u32,
    pub option: u8,
    /// Rows of the item: `from..to`.
    pub from: u16,
    pub to: u16,
    /// Where it begins on its page, in parts of a line.
    pub at: u16,
}

pub type PageParts = Vec<Part>;

/// The pages that are to be filled.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    /// Lines of a page, and of the first one, where a title may stand.
    pub rows: usize,
    pub first: usize,
    /// Pages that are seen together.
    pub columns: usize,
    /// So many steps make a line: 1 when all lines stand on rows, 2 when paragraphs stand apart by half a line.
    pub parts: u16,
}

/// Item, row in it, option: where a page begins.
type Start = (u32, u16, u8);

struct Way {
    cost: f32,
    before: Option<Start>,
    parts: PageParts,
    free: u16,
    number: u32,
}

const LONELY: f32 = 900.;

/// Empty rows at the foot of a page that is not the last one.
fn short(free: f32) -> f32 {
    const PRICES: [f32; 4] = [0., 14., 60., 150.];
    match PRICES.get(free as usize + 1) {
        Some(next) => PRICES[free as usize] + (next - PRICES[free as usize]) * free.fract(),
        None => 150. + 70. * (free - 3.),
    }
}

/// What it costs to go on with row `row` of an item on the next page.
fn tear(item: &Item, option: &Choice, row: u16, turns: bool) -> f32 {
    let left = option.rows - row;
    let mut cost = 0.;
    if row < 2.max(item.together) {
        cost += LONELY;
    }
    if left < 2 {
        cost += LONELY;
    }
    if row <= 64 && option.hyphens >> (row - 1) & 1 == 1 {
        cost += if turns { 14. } else { 7. };
    }
    cost
}

#[derive(Clone, Copy)]
struct Cell {
    cost: f32,
    option: u8,
    /// Room used before this item, what is empty above it not counted.
    used: u16,
}

const NONE: Cell = Cell { cost: f32::INFINITY, option: 0, used: 0 };

/// Puts items on pages.
pub fn pages(items: &[Item], grid: Grid) -> Vec<PageParts> {
    let mut frontier: BTreeMap<Start, Way> = BTreeMap::new();
    let mut done: BTreeMap<Start, Way> = BTreeMap::new();
    let end = items.len() as u32;
    frontier.insert((0, 0, 0), Way { cost: 0., before: None, parts: Vec::new(), free: 0, number: 0 });
    let mut table: Vec<Vec<Cell>> = Vec::new();
    while let Some((start, way)) = frontier.pop_first() {
        if start.0 == end {
            done.insert(start, way);
            break;
        }
        expand(items, start, &way, grid, &mut table, &mut frontier);
        done.insert(start, way);
    }
    let mut out = Vec::new();
    let mut at = Some((end, 0, 0));
    while let Some(way) = at.and_then(|start| done.remove(&start)) {
        at = way.before;
        if at.is_some() {
            out.push(way.parts);
        }
    }
    out.reverse();
    if out.is_empty() {
        out.push(Vec::new());
    }
    out
}

/// Tries every good end of the page that begins at `start`.
fn expand(items: &[Item], start: Start, way: &Way, grid: Grid, table: &mut Vec<Vec<Cell>>, frontier: &mut BTreeMap<Start, Way>) {
    let (first, row, option) = start;
    let parts = grid.parts;
    let room = if way.number == 0 { grid.first } else { grid.rows }.max(1) as u16 * parts;
    let lines = |room: u16| room as f32 / parts as f32;
    let right = grid.columns > 1 && way.number % 2 == 1;
    let turns = grid.columns == 1 || right;
    // All choices for an item use whole rows and have the same gap. The fractional
    // part is fixed for each prefix, so one cell per whole row is sufficient.
    let width = (room / parts) as usize + 1;
    let mut fraction = 0;
    let mut ends: Vec<(Start, f32, u16, usize, u16, Option<Part>)> = Vec::new();
    let uneven = |free: u16| if right { 9. * lines(free.abs_diff(way.free)) } else { 0. };
    let mut n = 0;
    loop {
        let index = first as usize + n;
        if table.len() <= n {
            table.push(Vec::new());
        }
        table[n].clear();
        table[n].resize(width, NONE);
        let item = &items[index];
        let mut any = false;
        let above = if n == 0 { 0 } else { item.above };
        for used in (fraction..=room).step_by(parts as usize) {
            // What stood on the page before this item.
            let base = if n == 0 { if used == 0 { 0. } else { break } } else { table[n - 1][(used / parts) as usize].cost };
            if !base.is_finite() {
                continue;
            }
            let edge = if n == 0 && item.inner { 45. } else { 0. };
            for (o, choice) in item.options.iter().enumerate() {
                if n == 0 && row > 0 && o != option as usize {
                    continue;
                }
                let (from, own) = if n == 0 && row > 0 { (row, 0.) } else { (0, choice.cost + edge) };
                let rows = choice.rows - from;
                let cost = base + own;
                let fits = room.saturating_sub(used + above) / parts;
                if rows <= fits {
                    let cell = &mut table[n][((used + above) / parts + rows) as usize];
                    if cost < cell.cost {
                        *cell = Cell { cost, option: o as u8, used };
                    }
                    any = true;
                }
                // Cut inside: the page is full, or nearly.
                if !item.whole {
                    for here in (fits.saturating_sub(2)..=fits).rev().filter(|k| *k >= 1 && *k < rows) {
                        let free = room - used - above - here * parts;
                        let at = from + here;
                        let cost = cost + tear(item, choice, at, turns) + short(lines(free)) + uneven(free);
                        let part = Part { item: index as u32, option: o as u8, from, to: at, at: used + above };
                        ends.push(((index as u32, at, o as u8), cost, free, n, used, Some(part)));
                    }
                }
            }
        }
        if !any {
            break;
        }
        let last = index + 1 == items.len();
        fraction = (fraction + above) % parts;
        for used in (fraction..=room).step_by(parts as usize) {
            let cost = table[n][(used / parts) as usize].cost;
            if !cost.is_finite() {
                continue;
            }
            let free = room - used;
            let cost = cost
                + if last {
                    // The last page may be short, but not a scrap.
                    match used.div_ceil(parts) {
                        1 => 130.,
                        2 => 60.,
                        3 => 20.,
                        _ => 0.,
                    }
                } else {
                    short(lines(free))
                        + uneven(free)
                        + if item.keep { LONELY + 100. } else { items[index + 1].clings }
                        + if item.inner { 60. } else { 0. }
                };
            ends.push(((index as u32 + 1, 0, 0), cost, free, n + 1, used, None));
        }
        if last {
            break;
        }
        n += 1;
    }
    if ends.is_empty() {
        // Taller than the page: it is cut, or it stands there alone and is clipped.
        let item = &items[first as usize];
        let choice = &item.options[option as usize];
        let to = (row + room / parts).min(choice.rows).max(row + 1);
        let next = if item.whole || to >= choice.rows { (first + 1, 0, 0) } else { (first, to, option) };
        let to = if item.whole { choice.rows } else { to };
        ends.push((next, LONELY, 0, 0, 0, Some(Part { item: first, option, from: row, to, at: 0 })));
    }
    // Pages with much free space only where there is nothing better.
    let least = ends.iter().filter(|e| e.0.0 < items.len() as u32).map(|e| e.2).min().unwrap_or(0);
    let shortest = least.max(3 * parts);
    for (next, cost, free, whole, used, part) in ends {
        if free > shortest && next.0 < items.len() as u32 {
            continue;
        }
        let cost = way.cost + cost;
        if frontier.get(&next).is_some_and(|old| old.cost <= cost) {
            continue;
        }
        let mut page: PageParts = part.into_iter().collect();
        let (mut n, mut used) = (whole, used);
        while n > 0 {
            n -= 1;
            let cell = table[n][(used / parts) as usize];
            let index = first as usize + n;
            let from = if n == 0 { row } else { 0 };
            let to = items[index].options[cell.option as usize].rows;
            page.push(Part { item: index as u32, option: cell.option, from, to, at: used - (to - from) * parts });
            used = cell.used;
        }
        page.reverse();
        frontier.insert(next, Way { cost, before: Some(start), parts: page, free, number: way.number + 1 });
    }
}

/// What is filled of a page, from the first line to the last, in the steps of its grid.
pub fn filled(page: &[Part], parts: u16) -> Range<u16> {
    page.first().map_or(0, |p| p.at)..page.last().map_or(0, |p| p.at + (p.to - p.from) * parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(rows: &[(u16, f32)]) -> Item {
        Item { options: rows.iter().map(|&(rows, cost)| Choice { rows, cost, hyphens: 0 }).collect(), ..Default::default() }
    }

    /// Pages of so many rows, and all lines on rows.
    fn pages(items: &[Item], rows: usize, first: usize, columns: usize) -> Vec<PageParts> {
        super::pages(items, Grid { rows, first, columns, parts: 1 })
    }

    /// Every row of every item on exactly one page, in order, and nothing outside of the page.
    fn check(items: &[Item], pages: &[PageParts], rows: u16) {
        check_parts(items, pages, rows, 1);
    }

    fn check_parts(items: &[Item], pages: &[PageParts], rows: u16, parts: u16) {
        let mut next = (0, 0);
        for (n, page) in pages.iter().enumerate() {
            let mut at = 0;
            for part in page {
                assert_eq!((part.item, part.from), next, "page {n}: {page:?}");
                assert!(part.at >= at && part.to > part.from);
                at = part.at + (part.to - part.from) * parts;
                assert!(at <= rows * parts, "page {n}: {page:?}");
                let whole = items[part.item as usize].options[part.option as usize].rows;
                next = if part.to == whole { (part.item + 1, 0) } else { (part.item, part.to) };
            }
        }
        assert_eq!(next, (items.len() as u32, 0));
    }

    /// Lines of a paragraph that stand alone at the foot or at the head of a page.
    fn lonely(items: &[Item], pages: &[PageParts]) -> usize {
        pages
            .iter()
            .flatten()
            .filter(|p| {
                let rows = items[p.item as usize].options[p.option as usize].rows;
                p.to - p.from == 1 && rows > 1
            })
            .count()
    }

    #[test]
    fn no_line_is_alone_and_pages_are_full() {
        // Paragraphs of a real chapter: many of one and two lines, some long.
        let mut seed = 7u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % n
        };
        for rows in [8, 13, 18, 21, 30] {
            let items: Vec<Item> = (0..240)
                .map(|_| {
                    let n = [1, 1, 2, 2, 3, 4, 5, 7, 9, 12][next(10) as usize];
                    let mut options = vec![(n, 0.)];
                    if n > 4 {
                        options.push((n + 1, 20. + next(200) as f32));
                        options.push((n - 1, 20. + next(200) as f32));
                    }
                    text(&options)
                })
                .collect();
            for columns in [1, 2] {
                let pages = pages(&items, rows, rows - 5, columns);
                check(&items, &pages, rows as u16);
                assert_eq!(lonely(&items, &pages), 0, "{rows} rows");
                let free: usize = pages[1..pages.len() - 1].iter().map(|p| rows - filled(p, 1).end as usize).sum();
                assert!(free * 5 <= pages.len() * 2, "{rows} rows: {free} free rows on {} pages", pages.len());
            }
        }
    }

    #[test]
    fn paragraphs_stand_apart_by_a_part_of_a_line() {
        for (parts, above) in [(1, 1), (2, 1), (4, 1), (4, 3), (20, 5), (20, 10), (20, 15)] {
            let items: Vec<Item> = (0..150).map(|n| Item { above, ..text(&[([1, 2, 5, 3, 9, 4, 7][n % 7], 0.)]) }).collect();
            for columns in [1, 2] {
                let pages = super::pages(&items, Grid { rows: 18, first: 13, columns, parts });
                check_parts(&items, &pages, 18, parts);
                assert!(lonely(&items, &pages) < 2, "{parts} parts");
                for page in &pages {
                    // The first stands at the head of the page, between the others is what was asked for.
                    let gaps = page.windows(2).map(|p| p[1].at - p[0].at - (p[0].to - p[0].from) * parts);
                    assert!(page[0].at == 0 && gaps.into_iter().all(|gap| gap == above), "{page:?}");
                }
                let free: u16 = pages[1..pages.len() - 1].iter().map(|p| 18 * parts - filled(p, parts).end).sum();
                assert!(f32::from(free) <= pages.len() as f32 * 1.4 * f32::from(parts), "{parts} parts: {free} free on {}", pages.len());
            }
        }
    }

    #[test]
    fn fractional_gaps_survive_line_choices_and_page_breaks() {
        let parts = 20;
        for above in 0..=50 {
            let items: Vec<Item> =
                (0..100).map(|n| Item { above: if n % 7 == 0 { 0 } else { above }, ..text(&[(4, 0.), (3, 10.), (5, 12.)]) }).collect();
            let pages = super::pages(&items, Grid { rows: 18, first: 13, columns: 2, parts });
            check_parts(&items, &pages, 18, parts);
            assert!(filled(&pages[0], parts).end <= 13 * parts);
            for page in pages {
                assert_eq!(page[0].at, 0);
                for pair in page.windows(2) {
                    let end = pair[0].at + (pair[0].to - pair[0].from) * parts;
                    assert_eq!(pair[1].at - end, items[pair[1].item as usize].above);
                }
            }
        }
    }

    #[test]
    fn a_heading_stays_with_its_text_and_a_break_inside_the_page() {
        let heading = Item { above: 1, keep: true, whole: true, ..text(&[(1, 0.)]) };
        let stars = Item { above: 1, inner: true, whole: true, ..text(&[(1, 0.)]) };
        let after = Item { above: 1, ..text(&[(4, 0.)]) };
        for lead in 1..20 {
            let mut items = vec![text(&[(2, 0.)]); lead];
            items.extend([heading.clone(), text(&[(3, 0.)]), text(&[(5, 0.)]), stars.clone(), after.clone(), text(&[(6, 0.)])]);
            let pages = pages(&items, 12, 12, 2);
            check(&items, &pages, 12);
            for page in &pages {
                assert_ne!(page.last().unwrap().item as usize, lead, "{page:?}");
                assert!(page.first().unwrap().item as usize != lead + 3 || page.len() > 1);
            }
        }
    }

    #[test]
    fn a_picture_shrinks_a_little_or_goes_to_the_next_page() {
        let picture = Item { whole: true, ..text(&[(10, 0.), (9, 12.), (8, 24.), (7, 36.), (6, 48.)]) };
        for lead in 1..14u16 {
            let items = [text(&[(lead, 0.)]), picture.clone(), text(&[(20, 0.)])];
            let pages = pages(&items, 14, 14, 2);
            check(&items, &pages, 14);
        }
        // Taller than the page: it still gets one.
        let tall = [text(&[(1, 0.)]), Item { whole: true, ..text(&[(40, 0.)]) }, text(&[(1, 0.)])];
        let pages = pages(&tall, 14, 14, 2);
        assert_eq!(pages.len(), 3);
    }

    #[test]
    fn ends_and_small_things() {
        assert_eq!(pages(&[], 10, 5, 2), [vec![]]);
        let one = [text(&[(3, 0.)])];
        assert_eq!(pages(&one, 10, 5, 2), [vec![Part { item: 0, option: 0, from: 0, to: 3, at: 0 }]]);
        // The last page is not a scrap of one line when a paragraph can give one.
        let items = [text(&[(8, 0.)]), text(&[(8, 0.), (7, 40.)]), text(&[(5, 0.)])];
        assert_eq!(pages(&items, 10, 10, 1).len(), 2);
    }
}
