#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adult_gate_closes_after_three_misses() {
        let mut gate = Gate::new(42);
        assert_eq!(gate.enter(0), Answer::Retry);
        assert_eq!(gate.enter(0), Answer::Retry);
        assert_eq!(gate.enter(0), Answer::Exit);
        let mut gate = Gate::new(2);
        assert_eq!(gate.enter(gate.left * gate.right), Answer::Adult);
    }

    #[test]
    fn eraser_remembers_drawing_tool_and_sizes() {
        let mut kit = Kit::default();
        kit.select(Pen::Chalk);
        kit.set_width(2);
        kit.select(Pen::Eraser);
        kit.set_width(0);
        kit.color(1);
        assert_eq!(kit.pen, Pen::Chalk);
        assert_eq!(kit.width(), 2);
        assert_eq!(kit.shade, 1);
        kit.select(Pen::Eraser);
        assert_eq!(kit.width(), 0);
    }

    #[test]
    fn special_brush_is_restored_with_its_width_after_erasing() {
        for &pen in &TOOLS[5..] {
            let mut kit = Kit::default();
            kit.select(pen);
            kit.set_width(2);
            kit.select(Pen::Eraser);
            assert_eq!(kit.width(), 1);
            kit.color(41);
            assert_eq!((kit.pen, kit.shade, kit.width()), (pen, 41, 2));
        }
    }

    #[test]
    fn paper_fits_and_keeps_aspect() {
        for (w, h) in [(1366., 768.), (960., 540.), (500., 800.)] {
            let z = fit(w, h, 3508., 2480.);
            assert!(z > 0. && z * 3508. <= w + 0.01 && z * 2480. <= h + 0.01);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Pen {
    Ink,
    Chalk,
    Soft,
    Eraser,
    Bucket,
    Dots,
    Spray,
    Marker,
    Rainbow,
    Star,
    Mirror,
    Firework,
    Flower,
    Heart,
    Confetti,
    Neon,
    Stardust,
    Pearl,
    Road,
    Rails,
    Feet,
    Band,
    Flutter,
    Ribbon,
    Grass,
    Fur,
    Foam,
    Four,
    Six,
    Eight,
    Spectrum,
    Sky,
    Cover,
    Water,
    Wash,
    Dry,
    Round,
    CutStar,
    Leaf,
    Snap,
    Pull,
    Swirl,
    Wave,
}

impl Pen {
    pub fn is_magic(self) -> bool {
        self as usize >= TOOLS.len()
    }
}

pub const TOOLS: [Pen; 15] = [
    Pen::Ink,
    Pen::Chalk,
    Pen::Soft,
    Pen::Eraser,
    Pen::Bucket,
    Pen::Dots,
    Pen::Spray,
    Pen::Marker,
    Pen::Rainbow,
    Pen::Star,
    Pen::Mirror,
    Pen::Firework,
    Pen::Flower,
    Pen::Heart,
    Pen::Confetti,
];

// The basic pens keep their historical order. Stencils and new-paper
// operations are present on the shelf but still require their own confirmation.
pub(super) const EFFECTS: [Pen; 28] = {
    use Pen::*;
    [
        Stardust, Feet, Neon, Foam, Ribbon, Road, Rails, Pearl, Band, Flutter, Grass, Fur, Four, Six, Eight, Snap, Water, Wash, Dry, Pull, Swirl, Wave, Round,
        CutStar, Leaf, Spectrum, Sky, Cover,
    ]
};
pub(super) const PEN_COUNT: usize = TOOLS.len() + EFFECTS.len();
pub(super) fn shelf(index: usize) -> Option<Pen> {
    TOOLS.iter().chain(EFFECTS.iter()).nth(index).copied()
}
#[test]
fn shelf_lists_every_pen_once() {
    assert_eq!(PEN_COUNT, Pen::Wave as usize + 1);
    for i in 0..PEN_COUNT {
        assert!((0..i).all(|j| shelf(j) != shelf(i)));
    }
    assert_eq!(shelf(PEN_COUNT), None);
}

pub struct Kit {
    pub pressure: bool,
    pub steady: bool,
    pub(super) studio: super::screen::magic::Studio,
    pub magic_open: bool,
    pub magic_pen: Pen,
    pub(super) pad: super::screen::magic::Pad,
    pub pen: Pen,
    last: Pen,
    pub shade: usize,
    pub(super) mixed: Option<[u8; 3]>,
    pub(super) mixer: super::mix::Mixer,
    widths: [usize; Pen::Wave as usize + 1],
    pub focused: bool,
    pub(super) hide_tools: bool,
    pub(super) hide_palette: bool,
    pub(super) kana: bool,
    pub(super) first_pen: usize,
    pub(super) scroll: f32,
    pub(super) rail: Option<egui::Rect>,
    pub(super) showing_color: bool,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            pressure: false,
            steady: false,
            studio: Default::default(),
            pen: Pen::Ink,
            last: Pen::Ink,
            shade: 3,
            mixed: None,
            mixer: Default::default(),
            widths: [1; Pen::Wave as usize + 1],
            magic_open: false,
            magic_pen: Pen::Neon,
            pad: Default::default(),
            focused: false,
            hide_tools: false,
            hide_palette: false,
            kana: false,
            first_pen: 0,
            scroll: 0.,
            rail: None,
            showing_color: false,
        }
    }
}

impl Kit {
    pub fn select(&mut self, pen: Pen) {
        self.studio.cancel_gesture();
        self.pen = pen;
        if pen == Pen::Bucket {
            self.studio.stencil = None;
        }
        if pen.is_magic() {
            self.magic_pen = pen;
        }
        if !matches!(pen, Pen::Bucket | Pen::Eraser) {
            self.last = pen;
        }
    }

    pub fn color(&mut self, shade: usize) {
        if self.pen == Pen::Eraser {
            self.select(self.last);
        }
        self.mixed = None;
        self.shade = shade;
    }

    pub(super) fn set_magic_width(&mut self, pen: Pen, width: usize) {
        self.widths[pen as usize] = width;
    }
    pub(super) fn magic_width(&self, pen: Pen) -> usize {
        self.widths[pen as usize]
    }
    pub fn width(&self) -> usize {
        self.widths[self.pen as usize]
    }
    pub fn set_width(&mut self, width: usize) {
        self.widths[self.pen as usize] = width;
    }
}

pub fn fit(w: f32, h: f32, doc_w: f32, doc_h: f32) -> f32 {
    (w / doc_w.max(1.)).min(h / doc_h.max(1.)).max(0.001)
}

pub struct Gate {
    pub left: u8,
    pub right: u8,
    pub number: u8,
    misses: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Retry,
    Exit,
    Adult,
}

impl Gate {
    pub fn new(seed: u64) -> Self {
        Self { left: 6 + (seed % 4) as u8, right: 4 + ((seed / 4) % 6) as u8, number: 0, misses: 0 }
    }
    pub fn missed(&self) -> bool {
        self.misses > 0
    }
    pub fn enter(&mut self, number: u8) -> Answer {
        if number == self.left * self.right {
            return Answer::Adult;
        }
        self.number = 0;
        self.misses += 1;
        if self.misses >= 3 { Answer::Exit } else { Answer::Retry }
    }
}
