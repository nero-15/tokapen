#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_stay_separate_from_paper_and_each_other_even_on_small_windows() {
        for (w, h) in [(1366., 768.), (1920., 1080.), (500., 800.), (240., 200.), (640., 180.)] {
            let bounds = Rect::from_min_size(pos2(12., 17.), vec2(w, h));
            for left in [false, true] {
                let layout = Layout::new(bounds).handed(left);
                for accept in [true, false] {
                    assert!(layout.paper.contains_rect(layout.mix_choice(accept)));
                }
                assert!(!layout.mix_choice(false).intersects(layout.mix_choice(true)));
                let mut targets = vec![
                    layout.paper,
                    layout.clear(),
                    layout.sample(),
                    layout.focus(),
                    layout.mix(),
                    layout.replay(),
                    layout.home(),
                    layout.export(),
                    layout.magic(),
                    layout.more(),
                ];
                targets.extend((0..4).map(|i| layout.header(i)));
                targets.extend((0..15).map(|i| layout.tool(i)));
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
        assert_eq!(layout.paper, Rect::from_min_max(pos2(124., 52.), pos2(1198., 768.)));
        assert_eq!(layout.tool(14).center().y, layout.clear().center().y);
        assert!(layout.tool(14).right() < layout.clear().left());
        assert_eq!(layout.color(55).center().x, 1343.5);
        assert_eq!(layout.width(1).center(), pos2(683., 26.));
        assert_eq!(layout.tool(0).size(), vec2(59., 85.));
        assert_eq!(layout.color(0).size(), vec2(40., 42.));
        assert_eq!(layout.header(3).size(), vec2(112., 46.));
    }
}

use egui::{Rect, pos2, vec2};

/// The header and side rails share the same scale and paper edges.
pub(super) struct Layout {
    bounds: Rect,
    pub scale: f32,
    pub paper: Rect,
    pub portrait: bool,
    left: bool,
}

impl Layout {
    pub fn new(bounds: Rect) -> Self {
        let scale = (bounds.width() / 1100.).min(bounds.height() / 768.).min(1.);
        let paper = Rect::from_min_max(bounds.min + vec2(124., 52.) * scale, bounds.max - vec2(168., 0.) * scale);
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
            self.paper = self.paper.translate(vec2(44. * self.scale, 0.));
        }
        self
    }
    fn top_cell(&self, n: usize) -> Rect {
        let (row, col, cols) = if n < 7 { (0, n, 7.) } else { (1, n - 7, 6.) };
        let step = self.bounds.width() / cols;
        let s = self.scale;
        Rect::from_center_size(self.bounds.min + vec2(step * col as f32 + step / 2., (29. + 56. * row as f32) * s), vec2(step - 6. * s, 50. * s))
    }
    pub fn more(&self) -> Rect {
        if self.portrait {
            return self.top_cell(5);
        }
        self.top(444., 80.)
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
        self.top(360., 78.)
    }
    pub fn replay(&self) -> Rect {
        if self.portrait {
            return self.top_cell(9);
        }
        self.top(-434., 116.)
    }
    pub fn export(&self) -> Rect {
        if self.portrait {
            return self.top_cell(10);
        }
        self.top(-312., 98.)
    }
    pub fn focus(&self) -> Rect {
        if self.portrait {
            return self.top_cell(11);
        }
        self.top(-208., 84.)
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
        let x = if self.left { self.paper.right() } else { self.bounds.left() } + (31.5 + 61. * (i % 2) as f32) * self.scale;
        let step = (self.paper.height() - 4. * self.scale) / 8.;
        let y = self.paper.top() + 2. * self.scale + step * ((i / 2) as f32 + 0.5);
        Rect::from_center_size(pos2(x, y), vec2(59. * self.scale, step - 4. * self.scale))
    }

    pub fn clear(&self) -> Rect {
        self.tool(15)
    }

    pub fn sample(&self) -> Rect {
        if self.portrait {
            return Rect::from_min_size(
                self.paper.left_bottom() + vec2(self.bounds.width() * 0. + 2., 4. * self.scale),
                vec2(self.bounds.width() / 2. - 4., 46. * self.scale),
            );
        }
        Rect::from_min_size(
            if self.left { self.bounds.left_top() + vec2(0., 52. * self.scale) } else { self.paper.right_top() } + vec2(4., 4.) * self.scale,
            vec2(160., 46.) * self.scale,
        )
    }

    pub fn mix(&self) -> Rect {
        if self.portrait {
            return Rect::from_min_size(
                self.paper.left_bottom() + vec2(self.bounds.width() * 0.5 + 2., 4. * self.scale),
                vec2(self.bounds.width() / 2. - 4., 46. * self.scale),
            );
        }
        Rect::from_min_size(
            if self.left { self.bounds.left_top() + vec2(0., 52. * self.scale) } else { self.paper.right_top() } + vec2(4., 52.) * self.scale,
            vec2(160., 40.) * self.scale,
        )
    }

    pub fn mix_choice(&self, accept: bool) -> Rect {
        let x = if accept { 110. } else { -110. };
        Rect::from_center_size(self.paper.center() + vec2(x, 140.) * self.scale, vec2(186., 76.) * self.scale)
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
        let x = if self.left { self.bounds.left() } else { self.paper.right() } + (22.5 + 41. * (i % 4) as f32) * self.scale;
        let step = (self.paper.height() - 100. * self.scale) / 14.;
        let y = self.paper.top() + 96. * self.scale + step * ((i / 4) as f32 + 0.5);
        Rect::from_center_size(pos2(x, y), vec2(40. * self.scale, step - 2. * self.scale))
    }
}
