//! All measurements are in source or output pixels, never screen coordinates.
use super::{Outcome, files::FAILED};

const WORKING_LIMIT: u64 = 1024 * 1024 * 1024;
pub(super) const MEMORY: &str = "処理用のメモリ上限を超えます。小さなサイズを選んでください。";
pub(super) const LIMIT: &str = "1600万画素・一辺16383pxまで。半分や原寸を選べます。";

pub(super) fn fits([w, h]: [u32; 2]) -> bool {
    w > 0 && h > 0 && w <= 16383 && h <= 16383 && w * h <= 16_000_000
}

fn mul_div(a: u32, b: u32, c: u32) -> u32 {
    ((u64::from(a) * u64::from(b) + u64::from(c / 2)) / u64::from(c.max(1))).clamp(1, u32::MAX as u64) as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Area {
    pub(super) fn fit([w, h]: [u32; 2], [a, b]: [u32; 2]) -> Self {
        let width = mul_div(h, a, b).min(w);
        let height = mul_div(w, b, a).min(h);
        Self { x: (w - width) / 2, y: (h - height) / 2, w: width, h: height }
    }
    pub(super) fn size(self) -> [u32; 2] {
        [self.w, self.h]
    }
    pub(super) fn valid(self, [w, h]: [u32; 2]) -> bool {
        self.w > 0 && self.h > 0 && self.w <= w && self.h <= h && self.x <= w - self.w && self.y <= h - self.h
    }
    pub(super) fn move_to(&mut self, pos: [i32; 2], [w, h]: [u32; 2]) {
        self.x = pos[0].clamp(0, w.saturating_sub(self.w) as i32) as u32;
        self.y = pos[1].clamp(0, h.saturating_sub(self.h) as i32) as u32;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum Paper {
    #[default]
    A4,
    A5,
    Postcard,
}

impl Paper {
    pub(super) fn mm(self, portrait: bool) -> (f64, f64) {
        let (long, short) = match self {
            Self::A4 => (297., 210.),
            Self::A5 => (210., 148.),
            Self::Postcard => (148., 100.),
        };
        if portrait { (short, long) } else { (long, short) }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Plan {
    pub source: [u32; 2],
    composite_bytes: u64,
    pub size: [u32; 2],
    pub crop: Option<Area>,
    pub ratio: Option<[u32; 2]>,
    pub paper: Paper,
    pub portrait: bool,
    pub margin: u32,
    pub quality: u8,
    pub lossless: bool,
    pub transparent: bool,
}
impl Plan {
    pub(super) fn new(w: u32, h: u32) -> Self {
        Self {
            source: [w, h],
            composite_bytes: 0,
            size: [w, h],
            crop: None,
            ratio: Some([w, h]),
            paper: Paper::default(),
            portrait: false,
            margin: 0,
            quality: 95,
            lossless: true,
            transparent: false,
        }
    }
    pub(super) fn for_document(doc: &photocraft_doc::Document) -> Outcome<Self> {
        let mut plan = Self::new(doc.size.width, doc.size.height);
        if !fits(plan.source) {
            return Err(LIMIT);
        }
        // Every encoder here receives only flattened pixels, never TIFF layers.
        plan.composite_bytes = photocraft_io::estimate_export_bytes_with(doc, "tiff", false);
        plan.validate()?;
        Ok(plan)
    }
    // RGB preview + RGBA artwork + cropped RGBA, image's vertical f32 filter pass,
    // resized pixels, destination, and room for encoded output and codec staging.
    pub(super) fn scratch_bytes(&self) -> u64 {
        let pixels = |[w, h]: [u32; 2]| u64::from(w) * u64::from(h);
        let crop = self.area();
        let [_, _, w, h] = self.content();
        let resizing = if [w, h] == crop.size() { 0 } else { pixels(crop.size()) * 4 + pixels([crop.w, h]) * 16 + pixels([w, h]) * 4 };
        self.composite_bytes.saturating_add(pixels(self.source) * 7 + resizing + pixels(self.size) * 16)
    }
    pub(super) fn flip(&mut self) {
        self.size.swap(0, 1);
        if let Some(ratio) = &mut self.ratio {
            ratio.swap(0, 1);
        }
        if let Some(old) = self.crop {
            let mut next = Area::fit([old.h.min(self.source[0]), old.w.min(self.source[1])], [old.h, old.w]);
            let centered = |pos: u32, previous: u32, size: u32| (pos * 2 + previous).saturating_sub(size) as i32 / 2;
            next.move_to([centered(old.x, old.w, next.w), centered(old.y, old.h, next.h)], self.source);
            self.crop = Some(next);
        }
    }
    pub(super) fn reset(&mut self) {
        self.crop = None;
        self.preset(self.source)
    }
    pub(super) fn preset(&mut self, size: [u32; 2]) {
        self.size = size;
        self.ratio = Some(size);
        if self.crop.is_some() {
            self.crop = Some(Area::fit(self.source, size));
        }
    }
    pub(super) fn area(&self) -> Area {
        self.crop.unwrap_or(Area { x: 0, y: 0, w: self.source[0], h: self.source[1] })
    }
    pub(super) fn validate(&self) -> Outcome<()> {
        if !fits(self.size) || !fits(self.source) {
            return Err(LIMIT);
        }
        if !self.area().valid(self.source) || self.margin > 30 {
            return Err(FAILED);
        }
        if self.scratch_bytes() > WORKING_LIMIT {
            return Err(MEMORY);
        }
        Ok(())
    }
    pub(super) fn change_side(&mut self, side: usize, value: u32) {
        self.size[side] = value;
        if let Some(r) = self.ratio {
            self.size[1 - side] = mul_div(value, r[1 - side], r[side]);
        }
    }
    pub(super) fn scale(&mut self, num: u32, den: u32) {
        let mut size = self.area().size();
        for n in &mut size {
            *n = mul_div(*n, num, den);
        }
        self.size = size;
        self.ratio = Some(self.area().size());
    }
    pub(super) fn content(&self) -> [u32; 4] {
        let a = Area::fit(self.size, self.area().size());
        [a.x, a.y, a.w, a.h]
    }
    pub(super) fn points(&self) -> (f64, f64) {
        let (w, h) = self.paper.mm(self.portrait);
        (w * 72. / 25.4, h * 72. / 25.4)
    }
    pub(super) fn paper_margin(&self) -> f64 {
        f64::from(self.margin) * 72. / 25.4
    }
}
