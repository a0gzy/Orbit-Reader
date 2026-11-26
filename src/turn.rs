use crate::{books::Book, reading};
use eframe::egui::{self, Color32, FontId, Painter, Rect, TextureHandle, Vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Duration, Instant},
};

pub type Location = (usize, usize);

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Turn,
    Slide,
    Fade,
    Off,
}

impl Style {
    pub const OPTIONS: [Self; 4] = [Self::Turn, Self::Slide, Self::Fade, Self::Off];

    pub fn label(self) -> &'static str {
        match self {
            Self::Turn => "Переворот",
            Self::Slide => "Сдвиг",
            Self::Fade => "Плавная смена",
            Self::Off => "Без анимации",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Transition {
    pub from: Location,
    pub to: Location,
    pub forward: bool,
    started: Instant,
    initial: f32,
    accepted: bool,
}

impl Transition {
    pub fn new(from: Location, to: Location, forward: bool, initial: f32, accepted: bool) -> Self {
        Self {
            from,
            to,
            forward,
            started: Instant::now(),
            initial,
            accepted,
        }
    }

    pub fn progress(self) -> Option<f32> {
        let duration = if self.accepted { 0.18 } else { 0.12 };
        let t = self.started.elapsed().as_secs_f32() / duration;
        if t >= 1. {
            return None;
        }
        let end = if self.accepted { 1. } else { 0. };
        Some(egui::lerp(self.initial..=end, 1. - (1. - t).powi(3)))
    }
}

pub fn drag_progress(dx: f32, width: f32) -> f32 {
    (dx.abs() / (width * 0.72)).min(0.92)
}

pub fn drag_turns(dx: f32, dy: f32, width: f32) -> bool {
    dx.abs() >= (width * 0.12).clamp(54., 144.) && dx.abs() > dy.abs()
}

pub struct Spread<'a> {
    pub area: Rect,
    pub columns: usize,
    pub font: FontId,
    pub ink: Color32,
    pub muted: Color32,
    pub book: &'a Book,
    pub toc: &'a [crate::books::TocEntry],
}

#[derive(Default)]
pub struct Pagination {
    key: Option<(String, Vec2, FontId, f32)>,
    chapters: BTreeMap<usize, ChapterPages>,
    recent: VecDeque<usize>,
}

struct ChapterPages {
    chars: Vec<char>,
    sections: Vec<Section>,
    painted: VecDeque<(usize, usize, reading::Page)>,
}

struct Section {
    start: usize,
    limit: usize,
    ends: Vec<usize>,
}

impl Section {
    fn complete(&self) -> bool {
        self.ends.last().copied().unwrap_or(self.start) == self.limit
    }

    fn page_at(&self, offset: usize) -> usize {
        self.ends.partition_point(|end| *end <= offset)
    }
}

impl Spread<'_> {
    fn column_width(&self) -> f32 {
        (self.area.width() - 28. * (self.columns - 1) as f32) / self.columns as f32
    }

    fn size(&self) -> Vec2 {
        Vec2::new(self.column_width() - 48., self.area.height() - 68.)
    }

    fn chapter_pages<'a>(
        &self,
        ui: &egui::Ui,
        pages: &'a mut Pagination,
        chapter: usize,
    ) -> &'a mut ChapterPages {
        let layout = (self.size(), &self.font, ui.ctx().pixels_per_point());
        if !pages.key.as_ref().is_some_and(|(book, size, font, scale)| {
            book == &self.book.id && (*size, font, *scale) == layout
        }) {
            pages.chapters.clear();
            pages.recent.clear();
            pages.key = Some((self.book.id.clone(), layout.0, self.font.clone(), layout.2));
        }
        pages.recent.retain(|c| *c != chapter);
        pages.recent.push_back(chapter);
        if pages.recent.len() > 3 {
            pages.chapters.remove(&pages.recent.pop_front().unwrap());
        }
        pages.chapters.entry(chapter).or_insert_with(|| {
            let chars: Vec<_> = self.book.chapters[chapter].text.chars().collect();
            let mut starts = vec![0];
            starts.extend(
                self.toc
                    .iter()
                    .filter(|t| t.chapter == chapter && t.offset < chars.len())
                    .map(|t| t.offset),
            );
            starts.sort_unstable();
            starts.dedup();
            starts.push(chars.len());
            let sections = starts
                .windows(2)
                .map(|p| Section {
                    start: p[0],
                    limit: p[1],
                    ends: vec![],
                })
                .collect();
            ChapterPages {
                chars,
                sections,
                painted: VecDeque::new(),
            }
        })
    }

    fn extend_index(
        &self,
        ui: &egui::Ui,
        chapter: usize,
        chars: &[char],
        section: &mut Section,
        textures: &mut BTreeMap<String, Option<TextureHandle>>,
    ) {
        let started = Instant::now();
        while !section.complete() {
            let start = section.ends.last().copied().unwrap_or(section.start);
            let end = reading::layout_page(
                ui,
                self.size(),
                &self.book.chapters[chapter],
                &chars[..section.limit],
                start,
                &self.font,
                self.ink,
                textures,
                false,
            )
            .end;
            if end <= start {
                break;
            }
            section.ends.push(end);
            if started.elapsed() >= Duration::from_millis(3) {
                if !section.complete() {
                    ui.ctx().request_repaint();
                }
                break;
            }
        }
    }

    /// Keep indexing work outside of the animation frames. Long chapters continue incrementally.
    pub fn index(
        &self,
        ui: &egui::Ui,
        pages: &mut Pagination,
        (chapter, offset): Location,
        textures: &mut BTreeMap<String, Option<TextureHandle>>,
    ) {
        let data = self.chapter_pages(ui, pages, chapter);
        let index = data
            .sections
            .partition_point(|section| section.limit <= offset)
            .min(data.sections.len() - 1);
        self.extend_index(
            ui,
            chapter,
            &data.chars,
            &mut data.sections[index],
            textures,
        );
    }

    pub fn draw(
        &self,
        ui: &egui::Ui,
        pages: &mut Pagination,
        location: Location,
        textures: &mut BTreeMap<String, Option<TextureHandle>>,
        painter: Option<&Painter>,
        dx: f32,
        opacity: f32,
    ) -> usize {
        let data = self.chapter_pages(ui, pages, location.0);
        let chapter = &self.book.chapters[location.0];
        let section_index = data
            .sections
            .partition_point(|section| section.limit <= location.1)
            .min(data.sections.len() - 1);
        let section = &data.sections[section_index];
        let mut end = location.1;
        let width = self.column_width();
        for col in 0..self.columns {
            if col > 0 && end >= section.limit {
                break;
            }
            let current = section.page_at(end);
            let limit = section.ends.get(current).copied().unwrap_or(section.limit);
            let top = self.area.min + Vec2::new(col as f32 * (width + 28.) + dx, 0.);
            let stored = data
                .painted
                .iter()
                .position(|&(start, stop, _)| start == end && stop == limit);
            let page = if let Some(i) = stored {
                data.painted.remove(i).unwrap().2
            } else {
                reading::layout_page(
                    ui,
                    self.size(),
                    chapter,
                    &data.chars[..limit],
                    end,
                    &self.font,
                    self.ink,
                    textures,
                    true,
                )
            };
            if let Some(painter) = painter {
                let title = self
                    .toc
                    .iter()
                    .rev()
                    .find(|t| t.chapter == location.0 && t.offset <= end)
                    .map_or(chapter.title.as_str(), |t| t.title.as_str());
                let muted = self.muted.gamma_multiply(opacity);
                painter.text(
                    top + Vec2::new(24., 14.),
                    egui::Align2::LEFT_TOP,
                    title,
                    FontId::proportional(12.),
                    muted,
                );
                page.paint(painter, top + Vec2::new(24., 44.), self.ink, opacity);
                if end < section.limit {
                    let total = if section.complete() {
                        section.ends.len().to_string()
                    } else {
                        "…".into()
                    };
                    let label = if section.ends.get(current).is_some() {
                        format!("{} / {total}", current + 1)
                    } else {
                        "…".into()
                    };
                    painter.text(
                        egui::pos2(top.x + width / 2., self.area.bottom() - 9.),
                        egui::Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(12.),
                        muted,
                    );
                }
            }
            let start = end;
            end = page.end;
            data.painted.push_back((start, limit, page));
            if data.painted.len() > 10 {
                data.painted.pop_front();
            }
            if end <= start {
                break;
            }
        }
        end
    }

    pub fn previous(
        &self,
        ui: &egui::Ui,
        pages: &mut Pagination,
        (chapter, offset): Location,
        textures: &mut BTreeMap<String, Option<TextureHandle>>,
    ) -> Option<Location> {
        if chapter == 0 && offset == 0 {
            return Some((0, 0));
        }
        let target = if offset == 0 { chapter - 1 } else { chapter };
        let data = self.chapter_pages(ui, pages, target);
        let limit = if target == chapter {
            offset
        } else {
            data.chars.len()
        };
        let i = data
            .sections
            .partition_point(|section| section.limit < limit)
            .min(data.sections.len() - 1);
        let section = &mut data.sections[i];
        self.extend_index(ui, target, &data.chars, section, textures);
        if !section.complete() && section.ends.last().is_none_or(|end| *end < limit) {
            return None;
        }
        let before = section.ends.partition_point(|end| *end < limit);
        let index = if limit == section.limit {
            (before / self.columns * self.columns).checked_sub(1)
        } else {
            before.checked_sub(self.columns)
        };
        let start = index.map_or(section.start, |j| section.ends[j]);
        Some((target, start))
    }

    pub fn animate(
        &self,
        ui: &egui::Ui,
        pages: &mut Pagination,
        cache: &mut BTreeMap<String, Option<TextureHandle>>,
        style: Style,
        from: Location,
        to: Location,
        forward: bool,
        p: f32,
    ) {
        let painter = ui.painter().with_clip_rect(self.area);
        let sign = if forward { 1. } else { -1. };
        match style {
            Style::Slide => {
                let width = self.area.width();
                self.draw(
                    ui,
                    pages,
                    from,
                    cache,
                    Some(&painter),
                    -sign * width * p,
                    1.,
                );
                self.draw(
                    ui,
                    pages,
                    to,
                    cache,
                    Some(&painter),
                    sign * width * (1. - p),
                    1.,
                );
            }
            Style::Fade => {
                self.draw(ui, pages, from, cache, Some(&painter), 0., 1. - p);
                self.draw(ui, pages, to, cache, Some(&painter), 0., p);
            }
            Style::Turn => {
                let mut old = self.area;
                let mut new = self.area;
                let x = self.area.left() + self.area.width() * if forward { 1. - p } else { p };
                if forward {
                    old.max.x = x;
                    new.min.x = x;
                } else {
                    old.min.x = x;
                    new.max.x = x;
                }
                self.draw(
                    ui,
                    pages,
                    to,
                    cache,
                    Some(&painter.with_clip_rect(new)),
                    sign * 14. * (1. - p),
                    1.,
                );
                self.draw(
                    ui,
                    pages,
                    from,
                    cache,
                    Some(&painter.with_clip_rect(old)),
                    0.,
                    1.,
                );
                let strength = (std::f32::consts::PI * p).sin().max(0.);
                for strip in 0..10 {
                    let left = x + sign * strip as f32 * 2.;
                    let right = left + sign * 2.;
                    let shadow = Rect::from_min_max(
                        egui::pos2(left.min(right), self.area.top()),
                        egui::pos2(left.max(right), self.area.bottom()),
                    );
                    painter.rect_filled(
                        shadow,
                        0.,
                        Color32::from_black_alpha((strength * (10 - strip) as f32 * 8.) as u8),
                    );
                }
                painter.line_segment(
                    [
                        egui::pos2(x, self.area.top()),
                        egui::pos2(x, self.area.bottom()),
                    ],
                    egui::Stroke::new(1_f32, self.ink.gamma_multiply(strength * 0.4)),
                );
            }
            Style::Off => {
                self.draw(ui, pages, to, cache, Some(&painter), 0., 1.);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_offsets_match_page_numbers_and_restart_at_toc_boundaries() {
        let mut book = crate::books::sample();
        let text = "Одна строка, и ещё немного текста. ".repeat(180);
        let boundary = text.chars().count();
        book.chapters[0].text = format!("{text}{text}");
        let toc = vec![crate::books::TocEntry {
            title: "Подглава".into(),
            chapter: 0,
            offset: boundary,
        }];
        let mut pages = Pagination::default();
        let mut textures = BTreeMap::new();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let spread = Spread {
                    area: Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(690., 440.)),
                    columns: 2,
                    font: FontId::proportional(21.),
                    ink: Color32::BLACK,
                    muted: Color32::GRAY,
                    book: &book,
                    toc: &toc,
                };
                for _ in 0..200 {
                    spread.index(ui, &mut pages, (0, 0), &mut textures);
                    if pages.chapters[&0].sections[0].complete() {
                        break;
                    }
                }
                let first = &pages.chapters[&0].sections[0];
                assert!(first.complete() && first.ends.len() > 2);
                let second_page_end = first.ends[1];
                let last_page_end = *first.ends.last().unwrap();
                assert_eq!(first.page_at(first.ends[0]), 1);
                assert_eq!(last_page_end, boundary);
                assert_eq!(
                    spread.draw(ui, &mut pages, (0, 0), &mut textures, None, 0., 1.),
                    second_page_end
                );
                spread.index(ui, &mut pages, (0, boundary), &mut textures);
                let next = &pages.chapters[&0].sections[1];
                assert_eq!(next.page_at(boundary), 0);
                assert!(next.ends.first().is_some_and(|end| *end > boundary));
            });
        });
    }
}
