#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_stay_separate_from_paper_and_each_other_even_on_small_windows() {
        for (w, h) in [(1366., 768.), (1920., 1080.), (1024., 600.), (800., 600.), (500., 800.), (240., 200.), (640., 180.)] {
            let bounds = Rect::from_min_size(pos2(12., 17.), vec2(w, h));
            for (left, letters) in [(false, false), (true, false), (false, true), (true, true)] {
                let layout = Layout::new(bounds).handed(left).letters(letters);
                for accept in [true, false] {
                    assert!(!layout.paper.intersects(layout.mix_choice(accept)));
                    assert!(bounds.contains_rect(layout.mix_choice(accept)));
                }
                assert!(!layout.mix_choice(false).intersects(layout.mix_choice(true)));
                let mut targets = vec![
                    layout.paper,
                    layout.library(),
                    layout.tool_status(),
                    layout.track(),
                    layout.sample(),
                    layout.picker(),
                    layout.focus(),
                    layout.mix(),
                    layout.replay(),
                    layout.home(),
                    layout.export(),
                    layout.magic(),
                    layout.more(),
                ];
                targets.extend((0..6).map(|i| layout.category(i)));
                if letters {
                    targets.extend((0..5).map(|i| layout.alphabet(i)));
                }
                targets.extend((0..4).map(|i| layout.header(i)));
                targets.extend((0..layout.slots()).map(|i| layout.tool(i)));
                targets.extend((0..56).map(|i| layout.color(i)));
                targets.extend((0..3).map(|i| layout.width(i)));
                for (i, rect) in targets.iter().enumerate() {
                    assert!(rect.is_positive() && bounds.contains_rect(*rect));
                    for other in &targets[..i] {
                        assert!(!rect.intersects(*other), "{rect:?} overlaps {other:?} at {w}x{h}");
                    }
                }
            }
        }
    }
    #[test]
    fn letter_shelf_keeps_the_paper_and_reaches_a_partial_last_row() {
        for (w, h, cols) in [(1366., 768., 4), (800., 600., 3), (360., 640., 10)] {
            for left in [false, true] {
                let layout = Layout::new(Rect::from_min_size(pos2(0., 0.), vec2(w, h))).handed(left);
                let paper = layout.paper;
                let layout = layout.letters(true);
                assert_eq!(layout.paper, paper);
                assert_eq!(layout.columns(), cols);
                assert!(layout.slots() >= 10);
                assert!(layout.tool(0).width() >= 30. * layout.scale);
                for i in 0..5 {
                    assert!(!layout.grid().intersects(layout.alphabet(i)));
                }
                for count in 1..100 {
                    let first = layout.clamp_start(usize::MAX, count);
                    assert_eq!(first % cols, 0);
                    assert!(first + layout.slots() >= count);
                    if first > 0 {
                        assert!(first + layout.slots() - count < cols);
                    }
                }
            }
        }
    }

    #[test]
    fn standard_screen_keeps_design_coordinates() {
        let layout = Layout::new(Rect::from_min_size(egui::Pos2::ZERO, vec2(1366., 768.)));
        assert_eq!(layout.paper, Rect::from_min_max(pos2(160., 52.), pos2(1182., 768.)));
        assert_eq!(layout.slots(), 20);
        assert_eq!(layout.width(1).center(), pos2(683., 26.));
        assert_eq!(layout.tool(0).width(), 66.);
        assert_eq!(layout.color(0).width(), 44.);
        assert_eq!(layout.header(3).size(), vec2(112., 46.));
    }
}

use egui::{Rect, pos2, vec2};

/// The header and side rails share the same scale and paper edges.
pub(in crate::tokapen) struct Layout {
    bounds: Rect,
    pub scale: f32,
    pub paper: Rect,
    pub portrait: bool,
    left: bool,
    letters: bool,
}

impl Layout {
    pub fn new(bounds: Rect) -> Self {
        let scale = (bounds.width() / 1100.).min(bounds.height() / 768.).min(1.);
        // Widen only into unused horizontal desk space. Keep the old fit on narrow screens.
        let slack = ((bounds.width() / scale - 292. - (bounds.height() / scale - 68.) * (3508. / 2480.) - 16.) / 52.).clamp(0., 1.);
        let paper = Rect::from_min_max(bounds.min + vec2(124. + 36. * slack, 52.) * scale, bounds.max - vec2(168. + 16. * slack, 0.) * scale);
        if bounds.height() >= bounds.width() * 1.4 && bounds.width() >= 360. {
            let scale = (bounds.width() / 640.).min(1.);
            let paper = Rect::from_min_max(bounds.min + vec2(0., 258.) * scale, bounds.max - vec2(0., 236.) * scale);
            return Self { bounds, scale, paper, portrait: true, left: false, letters: false };
        }
        Self { bounds, scale, paper, portrait: false, left: false, letters: false }
    }

    pub fn handed(mut self, left: bool) -> Self {
        self.left = left;
        if left && !self.portrait {
            self.paper = self.paper.translate(vec2((self.bounds.right() - self.paper.right()) - (self.paper.left() - self.bounds.left()), 0.));
        }
        self
    }
    fn top_cell(&self, n: usize) -> Rect {
        let (row, col, cols) = (n / 8, n % 8, 8.);
        let step = self.bounds.width() / cols;
        let s = self.scale;
        Rect::from_center_size(self.bounds.min + vec2(step * col as f32 + step / 2., (29. + 56. * row as f32) * s), vec2(step - 6. * s, 50. * s))
    }
    pub fn more(&self) -> Rect {
        if self.portrait {
            return self.top_cell(5);
        }
        self.top(360., 163.)
    }

    fn top(&self, offset: f32, width: f32) -> Rect {
        let k = if offset > 0. { ((self.bounds.width() / self.scale * 0.5 - 100.) / 524.).min(1.) } else { 1. };
        let (offset, width) = (offset * k, width * k);
        let x = if offset < 0. { self.bounds.right() + offset * self.scale } else { self.bounds.left() + offset * self.scale };
        Rect::from_min_size(pos2(x, self.bounds.top() + 3. * self.scale), vec2(width, 46.) * self.scale)
    }
    pub fn home(&self) -> Rect {
        if self.portrait {
            return self.top_cell(0);
        }
        self.top(6., 72.)
    }
    pub fn header(&self, i: usize) -> Rect {
        if self.portrait {
            return self.top_cell([1, 2, 3, 12][i]);
        }
        match i {
            0 => self.top(84., 94.),
            1 => self.top(184., 82.),
            2 => self.top(272., 82.),
            _ => self.top(-118., 112.),
        }
    }
    pub fn magic(&self) -> Rect {
        if self.portrait {
            return self.top_cell(4);
        }
        self.shelf_button(1)
    }
    pub fn replay(&self) -> Rect {
        if self.portrait {
            return self.top_cell(9);
        }
        self.top(-434., 84.)
    }
    pub fn export(&self) -> Rect {
        if self.portrait {
            return self.top_cell(10);
        }
        self.top(-344., 108.)
    }
    pub fn focus(&self) -> Rect {
        if self.portrait {
            return self.top_cell(11);
        }
        self.top(-230., 106.)
    }

    pub fn width(&self, i: usize) -> Rect {
        if self.portrait {
            return self.top_cell(6 + i);
        }
        let center = self.bounds.center_top() + vec2((i as f32 - 1.) * 64., 26.) * self.scale;
        Rect::from_center_size(center, vec2(60., 46.) * self.scale)
    }

    pub fn letters(mut self, enabled: bool) -> Self {
        self.letters = enabled;
        self
    }
    fn tab(&self, area: Rect, row: usize, col: usize, cols: usize) -> Rect {
        let s = self.scale;
        let step = (area.width() - s) / cols as f32;
        Rect::from_min_size(area.min + vec2(s + col as f32 * step, (2. + 45. * row as f32) * s), vec2(step - s, 42. * s))
    }
    pub fn category(&self, index: usize) -> Rect {
        let cols = if self.portrait { 6 } else { 3 };
        self.tab(self.tools(), index / cols, index % cols, cols)
    }
    // In portrait the shelf has only two rows below the categories. Place the
    // five script tabs next to the list so a full set of digits is still visible.
    fn alphabet_area(&self) -> Rect {
        let mut r = self.list_area();
        if self.portrait {
            r.set_right(r.left() + 150. * self.scale);
        } else {
            r.set_bottom(r.top() + 92. * self.scale);
        }
        r
    }
    pub fn alphabet(&self, index: usize) -> Rect {
        let r = self.alphabet_area();
        if index < 3 { self.tab(r, 0, index, 3) } else { self.tab(r, 1, index - 3, 2) }
    }
    pub fn tool_status(&self) -> Rect {
        if self.portrait {
            return self.top_cell(14).union(self.top_cell(15));
        }
        let r = self.tools();
        let s = self.scale;
        Rect::from_min_size(r.left_bottom() + vec2(3., -91.) * s, vec2(r.width() - 6. * s, 42. * s))
    }
    fn list_area(&self) -> Rect {
        let mut r = self.tools();
        r.set_top(r.top() + (if self.portrait { 46. } else { 92. }) * self.scale);
        if !self.portrait {
            r.set_bottom(r.bottom() - 93. * self.scale);
        }
        r
    }
    pub fn grid(&self) -> Rect {
        let mut r = self.list_area();
        if self.letters {
            let tabs = self.alphabet_area();
            if self.portrait {
                r.set_left(tabs.right());
            } else {
                r.set_top(tabs.bottom());
            }
        }
        r
    }
    pub fn track(&self) -> Rect {
        let mut r = self.grid();
        r.set_left(r.right() - 20. * self.scale);
        r.set_right(r.right() - self.scale);
        r.shrink2(vec2(0., 2. * self.scale))
    }
    pub fn tool(&self, i: usize) -> Rect {
        let r = self.grid();
        let cols = self.columns();
        let step = vec2((self.track().left() - r.left()) / cols as f32, self.row_height());
        let center = r.min + vec2((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.5) * step;
        Rect::from_center_size(center, step - vec2(4., 4.) * self.scale)
    }
    fn rows(&self) -> usize {
        let row = if self.letters { 43. } else { 53. };
        if self.portrait { 2 } else { (self.grid().height() / (row * self.scale)).floor().clamp(10., 22.) as usize }
    }
    pub fn row_height(&self) -> f32 {
        self.grid().height() / self.rows() as f32
    }
    pub fn clamp_start(&self, i: usize, count: usize) -> usize {
        let cols = self.columns();
        (i / cols).min(count.saturating_sub(self.slots()).div_ceil(cols)) * cols
    }
    pub fn slots(&self) -> usize {
        self.rows() * self.columns()
    }
    pub fn columns(&self) -> usize {
        match (self.letters, self.portrait) {
            (false, false) => 2,
            (false, true) => 8,
            (true, true) => 10,
            // Reserve the scrollbar and at least 30 points plus padding per letter.
            (true, false) if self.grid().width() >= (20. + 4. * 34.) * self.scale => 4,
            (true, false) => 3,
        }
    }
    pub fn tools(&self) -> Rect {
        let mut r = self.bounds;
        if self.portrait {
            r.set_top(r.top() + 112. * self.scale);
            r.set_bottom(self.paper.top());
        } else {
            r.set_top(self.paper.top());
            if self.left {
                r.set_left(self.paper.right());
            } else {
                r.set_right(self.paper.left());
            }
        }
        r
    }
    fn shelf_button(&self, index: usize) -> Rect {
        if self.portrait {
            return self.top_cell([13, 4][index]);
        }
        let r = self.tools();
        let step = r.width() * 0.5;
        let y = r.bottom() - 25. * self.scale;
        Rect::from_center_size(pos2(r.left() + ((index % 2) as f32 + 0.5) * step, y), vec2(step - 6. * self.scale, 42. * self.scale))
    }
    pub fn library(&self) -> Rect {
        self.shelf_button(0)
    }
    pub fn workspace(&self, kit: &super::super::model::Kit) -> Rect {
        let mut pane = self.paper;
        let tools = kit.focused || kit.hide_tools;
        let colors = kit.focused || kit.hide_palette;
        if self.portrait {
            if tools {
                pane.set_top(self.bounds.top() + 112. * self.scale);
            }
            if colors {
                pane.set_bottom(self.bounds.bottom());
            }
        } else {
            if if self.left { colors } else { tools } {
                pane.set_left(self.bounds.left());
            }
            if if self.left { tools } else { colors } {
                pane.set_right(self.bounds.right());
            }
        }
        pane
    }
    pub fn sample(&self) -> Rect {
        if self.portrait {
            return Rect::from_min_size(self.paper.left_bottom() + vec2(2., 4. * self.scale), vec2(self.bounds.width() / 2. - 4., 46. * self.scale));
        }
        Rect::from_min_size(
            if self.left { self.bounds.left_top() + vec2(0., 52. * self.scale) } else { self.paper.right_top() } + vec2(4., 4.) * self.scale,
            vec2(self.palette_width() - 8. * self.scale, 46. * self.scale),
        )
    }

    pub fn mix(&self) -> Rect {
        let mut r = self.color_commands();
        r.set_right(r.center().x - self.scale);
        r
    }
    pub fn picker(&self) -> Rect {
        let mut r = self.color_commands();
        r.set_left(r.center().x + self.scale);
        r
    }
    fn color_commands(&self) -> Rect {
        if self.portrait {
            return Rect::from_min_size(
                self.paper.left_bottom() + vec2(self.bounds.width() * 0.5 + 2., 4. * self.scale),
                vec2(self.bounds.width() / 2. - 4., 46. * self.scale),
            );
        }
        Rect::from_min_size(
            if self.left { self.bounds.left_top() + vec2(0., 52. * self.scale) } else { self.paper.right_top() } + vec2(4., 52.) * self.scale,
            vec2(self.palette_width() - 8. * self.scale, 40. * self.scale),
        )
    }

    pub fn mix_choice(&self, accept: bool) -> Rect {
        if accept { self.picker() } else { self.mix() }
    }

    fn palette_width(&self) -> f32 {
        if self.left { self.paper.left() - self.bounds.left() } else { self.bounds.right() - self.paper.right() }
    }
    pub fn recent(&self, i: usize) -> Rect {
        let panel = self.color(0).union(self.color(55));
        let (cols, rows) = if self.portrait { (8, 1.) } else { (2, 4.) };
        let step = vec2(panel.width() / cols as f32, (panel.height() / rows).min(90. * self.scale));
        let center = panel.min + vec2((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.5) * step;
        Rect::from_center_size(center, step - vec2(4., 4.) * self.scale)
    }
    pub fn color(&self, i: usize) -> Rect {
        if self.portrait {
            let dx = self.bounds.width() / 14.;
            let (row, col) = (i % 4, i / 4);
            return Rect::from_center_size(
                self.paper.left_bottom() + vec2(dx * (col as f32 + 0.5), (75. + 45. * row as f32) * self.scale),
                vec2(dx - 1., 43. * self.scale),
            );
        }
        let dx = (self.palette_width() - 4. * self.scale) / 4.;
        let x = if self.left { self.bounds.left() } else { self.paper.right() } + 2. * self.scale + dx * ((i % 4) as f32 + 0.5);
        let step = (self.paper.height() - 100. * self.scale) / 14.;
        let y = self.paper.top() + 96. * self.scale + step * ((i / 4) as f32 + 0.5);
        Rect::from_center_size(pos2(x, y), vec2(dx - self.scale, step - 2. * self.scale))
    }
}
