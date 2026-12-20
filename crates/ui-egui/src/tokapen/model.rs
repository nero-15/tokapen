#[cfg(test)]
mod tests {
    use super::*;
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

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::tokapen) enum PenGroup {
    #[default]
    All,
    Basic,
    Effects,
    Recent,
    Favorites,
    Letters,
}
impl PenGroup {
    pub const ALL: [Self; 6] = [Self::All, Self::Basic, Self::Effects, Self::Recent, Self::Favorites, Self::Letters];
    pub const BRUSHES: [Self; 5] = [Self::All, Self::Basic, Self::Effects, Self::Recent, Self::Favorites];
    pub fn label(self, kana: bool) -> &'static str {
        let labels = if kana {
            ["すべて", "きほん", "こうか", "さいきん", "おきにいり", "もじスタンプ"]
        } else {
            ["すべて", "基本", "効果", "最近", "お気に入り", "文字スタンプ"]
        };
        labels[self as usize]
    }
}

// A scratch tool is only selectable when its paper is active.
pub(super) const EFFECTS: [Pen; 28] = {
    use Pen::*;
    [
        Stardust, Feet, Neon, Foam, Ribbon, Road, Rails, Pearl, Band, Flutter, Grass, Fur, Four, Six, Eight, Snap, Water, Wash, Dry, Pull, Swirl, Wave, Round,
        CutStar, Leaf, Spectrum, Sky, Cover,
    ]
};
pub(super) const PEN_COUNT: usize = TOOLS.len() + EFFECTS.len();
#[cfg(test)]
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
    pub(super) letter: Option<char>,
    letter_width: usize,
    last: super::letters::Item,
    pub shade: usize,
    pub(super) mixed: Option<[u8; 3]>,
    pub(super) mixer: super::mix::Mixer,
    widths: [usize; Pen::Wave as usize + 1],
    pub focused: bool,
    pub(super) hide_tools: bool,
    pub(super) hide_palette: bool,
    pub(super) kana: bool,
    pub(super) shelf: super::screen::Shelf,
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
            letter: None,
            letter_width: 1,
            last: super::letters::Item::Brush(Pen::Ink),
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
            shelf: Default::default(),
            scroll: 0.,
            rail: None,
            showing_color: false,
        }
    }
}

impl Kit {
    pub fn select(&mut self, pen: Pen) {
        self.studio.cancel_gesture();
        self.letter = None;
        self.pen = pen;
        if pen == Pen::Bucket {
            self.studio.stencil = None;
        }
        if pen.is_magic() {
            self.magic_pen = pen;
        }
        if !matches!(pen, Pen::Bucket | Pen::Eraser) {
            self.last = super::letters::Item::Brush(pen);
        }
    }

    pub(super) fn select_letter(&mut self, ch: char) {
        self.studio.stencil = None;
        self.select(Pen::Ink);
        self.letter = Some(ch);
        self.last = super::letters::Item::Letter(ch);
    }

    pub fn color(&mut self, shade: usize) {
        use super::letters::Item;
        if self.pen == Pen::Eraser {
            match self.last {
                Item::Letter(ch) => self.select_letter(ch),
                Item::Brush(pen) => self.select(if self.studio.available(pen) { pen } else { Pen::Ink }),
            }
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
        if self.letter.is_some() { self.letter_width } else { self.widths[self.pen as usize] }
    }
    pub fn set_width(&mut self, width: usize) {
        if self.letter.is_some() {
            self.letter_width = width;
        } else {
            self.widths[self.pen as usize] = width;
        }
    }
}

pub fn fit(w: f32, h: f32, doc_w: f32, doc_h: f32) -> f32 {
    (w / doc_w.max(1.)).min(h / doc_h.max(1.)).max(0.001)
}
