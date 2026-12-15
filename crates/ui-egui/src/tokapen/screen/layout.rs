#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_stay_separate_from_paper_and_each_other_even_on_small_windows() {
        for (w, h) in [(1366., 768.), (1920., 1080.), (500., 800.), (240., 200.), (640., 180.)] {
            let bounds = Rect::from_min_size(pos2(12., 17.), vec2(w, h));
            let layout = Layout::new(bounds);
            for accept in [true, false] {
                assert!(layout.paper.contains_rect(layout.mix_choice(accept)));
            }
            assert!(!layout.mix_choice(false).intersects(layout.mix_choice(true)));
            let mut targets = vec![layout.paper, layout.clear(), layout.sample(), layout.focus(), layout.mix(), layout.replay()];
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
}

impl Layout {
    pub fn new(bounds: Rect) -> Self {
        let scale = (bounds.width() / 1100.).min(bounds.height() / 768.).min(1.);
        let paper = Rect::from_min_max(bounds.min + vec2(124., 52.) * scale, bounds.max - vec2(168., 0.) * scale);
        Self { bounds, scale, paper }
    }

    pub fn header(&self, i: usize) -> Rect {
        let x = if i == 3 { self.bounds.right() - 62. * self.scale } else { self.bounds.left() + (62. + 118. * i as f32) * self.scale };
        Rect::from_center_size(pos2(x, self.bounds.top() + 26. * self.scale), vec2(112., 46.) * self.scale)
    }

    pub fn replay(&self) -> Rect {
        let x = (self.width(2).right() + self.focus().left()) / 2.;
        Rect::from_center_size(pos2(x, self.header(0).center().y), vec2(144., 46.) * self.scale)
    }

    pub fn focus(&self) -> Rect {
        self.header(3).translate(vec2(-118., 0.) * self.scale)
    }

    pub fn width(&self, i: usize) -> Rect {
        let center = self.bounds.center_top() + vec2((i as f32 - 1.) * 78., 26.) * self.scale;
        Rect::from_center_size(center, vec2(74., 46.) * self.scale)
    }

    pub fn tool(&self, i: usize) -> Rect {
        let x = self.bounds.left() + (31.5 + 61. * (i % 2) as f32) * self.scale;
        let step = (self.paper.height() - 4. * self.scale) / 8.;
        let y = self.paper.top() + 2. * self.scale + step * ((i / 2) as f32 + 0.5);
        Rect::from_center_size(pos2(x, y), vec2(59. * self.scale, step - 4. * self.scale))
    }

    pub fn clear(&self) -> Rect {
        self.tool(15)
    }

    pub fn sample(&self) -> Rect {
        Rect::from_min_size(self.paper.right_top() + vec2(4., 4.) * self.scale, vec2(160., 46.) * self.scale)
    }

    pub fn mix(&self) -> Rect {
        Rect::from_min_size(self.paper.right_top() + vec2(4., 52.) * self.scale, vec2(160., 40.) * self.scale)
    }

    pub fn mix_choice(&self, accept: bool) -> Rect {
        let x = if accept { 110. } else { -110. };
        Rect::from_center_size(self.paper.center() + vec2(x, 140.) * self.scale, vec2(186., 76.) * self.scale)
    }

    pub fn color(&self, i: usize) -> Rect {
        let x = self.paper.right() + (22.5 + 41. * (i % 4) as f32) * self.scale;
        let step = (self.paper.height() - 100. * self.scale) / 14.;
        let y = self.paper.top() + 96. * self.scale + step * ((i / 4) as f32 + 0.5);
        Rect::from_center_size(pos2(x, y), vec2(40. * self.scale, step - 2. * self.scale))
    }
}
