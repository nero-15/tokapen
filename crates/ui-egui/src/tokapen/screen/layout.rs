#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_stay_separate_from_paper_and_each_other_even_on_small_windows() {
        for (w, h) in [(1366., 768.), (1920., 1080.), (500., 800.), (240., 200.), (640., 180.)] {
            let bounds = Rect::from_min_size(pos2(12., 17.), vec2(w, h));
            let layout = Layout::new(bounds);
            let mut targets = vec![layout.paper, layout.clear()];
            targets.extend((0..4).map(|i| layout.header(i)));
            targets.extend((0..5).map(|i| layout.tool(i, true)));
            targets.extend((0..14).map(|i| layout.color(i)));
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
        assert_eq!(layout.paper, Rect::from_min_max(pos2(152., 96.), pos2(1126., 768.)));
        assert_eq!(layout.color(13).center(), pos2(1286., 624.));
        assert_eq!(layout.clear().min, pos2(12., 682.));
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
        // A lower scale clamp lets the last tool overlap clear on short windows.
        let scale = (bounds.width() / 1120.).min(bounds.height() / 768.).min(1.3);
        let paper = Rect::from_min_max(bounds.min + vec2(152., 96.) * scale, bounds.max - vec2(240., 0.) * scale);
        Self { bounds, scale, paper }
    }

    pub fn header(&self, i: usize) -> Rect {
        let x = if i == 3 { self.bounds.right() - 188. * self.scale } else { self.bounds.left() + (16. + i as f32 * 180.) * self.scale };
        Rect::from_min_size(pos2(x, self.bounds.top() + 8. * self.scale), vec2(164., 80.) * self.scale)
    }

    pub fn tool(&self, i: usize, active: bool) -> Rect {
        let offset = vec2(if active { 20. } else { 8. }, 16. + i as f32 * 108.);
        Rect::from_min_size(pos2(self.bounds.left(), self.paper.top()) + offset * self.scale, vec2(124., 92.) * self.scale)
    }

    pub fn clear(&self) -> Rect {
        Rect::from_min_size(self.bounds.left_bottom() + vec2(12., -86.) * self.scale, vec2(128., 68.) * self.scale)
    }

    fn swatch(&self, x: f32, y: f32) -> Rect {
        Rect::from_center_size(self.paper.right_top() + vec2(x, y) * self.scale, vec2(64., 64.) * self.scale)
    }

    pub fn color(&self, i: usize) -> Rect {
        self.swatch(80. + 80. * (i % 2) as f32, 48. + 80. * (i / 2) as f32)
    }

    pub fn width(&self, i: usize) -> Rect {
        self.swatch(40. + 80. * i as f32, 615.)
    }
}
