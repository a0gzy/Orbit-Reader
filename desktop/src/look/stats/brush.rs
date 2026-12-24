//! Rectangles and words painted by hand into one element, in design units from its corner. A chart of hundreds of pieces costs
//! less this way than ten elements that have to be laid out, and every piece may be anywhere at any moment.
use crate::ui::prelude::*;

/// Left, top, width, height.
pub type Rect = [f32; 4];

/// Type of a few words: face, weight, size, height of the line.
#[derive(Clone, Copy)]
pub struct Letters(pub Face, pub f32, pub f32, pub f32);

/// Figures under and over columns.
pub const fn figures(size: f32, line: f32) -> Letters {
    Letters(Face::Narrow, 900., size, line)
}

/// Small words.
pub const fn small(weight: f32, size: f32, line: f32) -> Letters {
    Letters(Face::Sans, weight, size, line)
}

pub struct Brush<'a> {
    corner: Point<Pixels>,
    wide: f32,
    window: &'a mut Window,
    cx: &'a mut App,
}

/// An element over the whole of its parent that paints itself. It takes no mouse events.
pub fn painted(paint: impl FnOnce(&mut Brush) + 'static) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| paint(&mut Brush { corner: bounds.origin, wide: design(bounds.size.width), window, cx }),
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

impl Brush<'_> {
    /// Width of the element that is painted.
    pub fn wide(&self) -> f32 {
        self.wide
    }

    /// For paths: where the element begins, and the window.
    pub fn window(&mut self) -> (Point<Pixels>, &mut Window) {
        (self.corner, self.window)
    }

    /// For the widths of words.
    pub fn app(&self) -> &App {
        self.cx
    }

    fn bounds(&self, [x, y, w, h]: Rect) -> Bounds<Pixels> {
        Bounds::new(self.corner + point(px(x), px(y)), size(px(w), px(h)))
    }

    pub fn rect(&mut self, rect: Rect, paint: impl Into<Background>) {
        if rect[2] > 0. && rect[3] > 0. {
            let bounds = self.bounds(rect);
            self.window.paint_quad(gpui::fill(bounds, paint));
        }
    }

    /// Words with their left edge, their middle or their right edge at `x`, the line from `y` down. Returns how wide they are.
    pub fn words(&mut self, text: &SharedString, x: f32, y: f32, align: TextAlign, letters: Letters, colour: Hsla) -> f32 {
        let Letters(face, weight, size, line) = letters;
        let run = TextRun {
            len: text.len(),
            font: face.font(weight),
            color: colour,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = self.window.text_system().shape_line(text.clone(), px(size * face.scale()), &[run], None);
        let wide = design(shaped.width());
        let left = match align {
            TextAlign::Left => x,
            TextAlign::Center => x - wide / 2.,
            TextAlign::Right => x - wide,
        };
        // On whole dots: every quarter of a dot sideways would be other pictures of the letters.
        let dots = self.window.scale_factor();
        let whole = |at: Pixels| gpui::px((f32::from(at) * dots).round() / dots);
        let at = self.corner + point(px(left), px(y - face.raise() * size));
        // A letter without a picture is no reason to stop a frame.
        let _ = shaped.paint(point(whole(at.x), whole(at.y)), px(line), TextAlign::Left, None, self.window, self.cx);
        wide
    }
}
