#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_stay_separate_from_paper_and_each_other_even_on_small_windows() {
        for (w, h) in [(1366., 768.), (1920., 1080.), (1024., 600.), (800., 600.), (500., 800.), (240., 200.), (640., 180.)] {
            let bounds = Rect::from_min_size(pos2(12., 17.), vec2(w, h));
            for left in [false, true] {
                let layout = Layout::new(bounds).handed(left);
                for accept in [true, false] {
                    assert!(!layout.paper.intersects(layout.mix_choice(accept)));
                    assert!(bounds.contains_rect(layout.mix_choice(accept)));
                }
                assert!(!layout.mix_choice(false).intersects(layout.mix_choice(true)));
                let mut targets = vec![
                    layout.paper,
                    layout.library(),
                    layout.forward(),
                    layout.start(),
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
    fn standard_screen_keeps_design_coordinates() {
        let layout = Layout::new(Rect::from_min_size(egui::Pos2::ZERO, vec2(1366., 768.)));
        assert_eq!(layout.paper, Rect::from_min_max(pos2(160., 52.), pos2(1182., 768.)));
        assert_eq!(layout.slots(), 20);
        assert_eq!(layout.width(1).center(), pos2(683., 26.));
        assert_eq!(layout.tool(0).width(), 70.);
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
            return Self { bounds, scale, paper, portrait: true, left: false };
        }
        Self { bounds, scale, paper, portrait: false, left: false }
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

    pub fn tool(&self, i: usize) -> Rect {
        if self.portrait {
            let dx = self.bounds.width() / 8.;
            return Rect::from_center_size(
                self.bounds.min + vec2(dx * ((i % 8) as f32 + 0.5), (149. + 70. * (i / 8) as f32) * self.scale),
                vec2(dx - 3. * self.scale, 66. * self.scale),
            );
        }
        let rail = self.tools();
        let step = (rail.height() - 104. * self.scale) / 10.;
        let x = rail.left() + (i % 2) as f32 * rail.width() * 0.5 + rail.width() * 0.25;
        let y = rail.top() + 50. * self.scale + (i / 2) as f32 * step + 0.5 * step;
        Rect::from_center_size(pos2(x, y), vec2(rail.width() * 0.5 - 10. * self.scale, step - 4. * self.scale))
    }
    pub fn clamp_start(&self, i: usize) -> usize {
        let cols = self.columns();
        let count = super::super::model::PEN_COUNT.saturating_sub(self.slots());
        (i / cols).min(count.div_ceil(cols)) * cols
    }
    pub fn slots(&self) -> usize {
        if self.portrait { 16 } else { 20 }
    }
    pub fn columns(&self) -> usize {
        if self.portrait { 8 } else { 2 }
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
            return self.top_cell([13, 4, 14, 15][index]);
        }
        let r = self.tools();
        let step = r.width() * 0.5;
        let y = if index < 2 { r.top() + 25. * self.scale } else { r.bottom() - 27. * self.scale };
        Rect::from_center_size(pos2(r.left() + ((index % 2) as f32 + 0.5) * step, y), vec2(step - 6. * self.scale, 42. * self.scale))
    }
    pub fn library(&self) -> Rect {
        self.shelf_button(0)
    }
    pub fn start(&self) -> Rect {
        self.shelf_button(2)
    }
    pub fn forward(&self) -> Rect {
        self.shelf_button(3)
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
