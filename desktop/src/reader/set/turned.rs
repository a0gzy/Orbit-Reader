//! Lines with words that are written from the right.
use super::*;
use crate::reader::bidi;

/// Something of a line with its width: a letter with the signs on it, or the space between two words, which has no characters.
struct Thing {
    level: u8,
    width: f32,
    chars: Range<usize>,
}

impl Setter<'_> {
    /// As `place_line`. The letters are told in the order of the text, each at the place where it is seen.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn place_turned(
        &self,
        draft: &Draft,
        levels: &Levels,
        paragraph: &Paragraph,
        n: usize,
        line: &Cut,
        row: &mut Row,
        out: &mut Set,
    ) {
        let (first, begins) = (draft.from as u32, draft.base as u32);
        let fit = paragraph.fit(line, n);
        let size = draft.size;
        let ideal = if draft.centred { self.space * draft.size / self.layout.size } else { paragraph.ideal_space() };
        let base = self.stands(draft);
        let pieces = &draft.pieces[line.from as usize..=line.to as usize];
        let (glyphs, edges) = (&draft.shaped.glyphs, draft.edges());
        let mut things: Vec<Thing> = Vec::new();
        // The letters of these scripts hold on to each other: what a line needs goes between the words.
        let mut missing = 0.;
        for (k, piece) in pieces.iter().enumerate() {
            let (from, to) = (piece.from as usize, piece.to as usize);
            let start = glyphs.partition_point(|glyph| glyph.at < begins + piece.from);
            let own = glyphs[start..].iter().take_while(|glyph| glyph.at < begins + piece.to).map(|glyph| (glyph.at - begins) as usize);
            let mut starts: Vec<usize> = std::iter::once(from).chain(own).collect();
            starts.dedup();
            for (n, &begin) in starts.iter().enumerate() {
                let end = starts.get(n + 1).copied().unwrap_or(to);
                let (level, spread) = (levels.at(begin), fit.letter * (end - begin) as f32);
                let own = if level % 2 == 1 { 0. } else { spread };
                missing += spread - own;
                things.push(Thing { level, width: (edges[end] - edges[begin]) * fit.scale + own, chars: begin..end });
            }
            if k + 1 < pieces.len() {
                let width = match piece.after {
                    After::Space { stretch, .. } => ideal + fit.space * stretch,
                    After::Cell { gap } => gap,
                    _ => continue,
                };
                things.push(Thing { level: levels.at(to), width, chars: to..to });
            }
        }
        let spaces = things.iter().filter(|thing| thing.chars.is_empty()).count();
        things.iter_mut().filter(|thing| thing.chars.is_empty()).for_each(|space| space.width += missing / spaces as f32);
        let last = pieces[pieces.len() - 1].to as usize;
        let hyphen = line.hyphen.then_some(things.len());
        if line.hyphen {
            things.push(Thing { level: levels.at(last - 1), width: self.hyphen_width * fit.scale, chars: last..last });
        }
        let wide: f32 = things.iter().map(|thing| thing.width).sum();
        let begin = draft.left + draft.measure.start(n);
        let left = match () {
            _ if draft.centred => (self.layout.width - wide) / 2.,
            _ if levels.is_turned() => self.layout.width - begin - wide,
            _ => begin,
        };
        let seen = bidi::order(&things.iter().map(|thing| thing.level).collect::<Vec<_>>());
        let (mut lefts, mut x) = (vec![0.; things.len()], left);
        for n in seen {
            lefts[n] = x;
            x += things[n].width;
        }
        for (thing, left) in things.iter().zip(&lefts).filter(|(thing, _)| !thing.chars.is_empty()) {
            let start = glyphs.partition_point(|glyph| glyph.at < begins + thing.chars.start as u32);
            for glyph in glyphs[start..].iter().take_while(|glyph| glyph.at < begins + thing.chars.end as u32) {
                let own = (glyph.at - begins) as usize;
                if lines::drawn(draft.set[own]) {
                    let x = left + (glyph.x - edges[thing.chars.start]) * fit.scale;
                    push(
                        out,
                        &draft.shaped,
                        glyph,
                        x,
                        if draft.bare { HYPHEN } else { first + own as u32 },
                        Self::how(draft, own, size, base),
                    );
                }
            }
            if draft.accents.struck.iter().any(|struck| struck.contains(&thing.chars.start)) {
                let (row, y) = (out.rows.len() as u32, base - self.metrics.x * draft.size * 0.52);
                out.strokes.push(Stroke { row, left: *left, right: left + thing.width, y, thick: draft.size * 0.05, between: false });
            }
        }
        if let Some(n) = hyphen {
            for glyph in &self.hyphen.glyphs {
                push(out, &self.hyphen, glyph, lefts[n] + glyph.x, (first + last as u32) | HYPHEN, (size, base, Tone::Text));
            }
        }
        row.chars = if draft.bare { 0..0 } else { first + pieces[0].from..first + pieces[pieces.len() - 1].to };
        (row.left, row.right, row.ratio) = (left, left + wide, line.ratio);
    }
}
