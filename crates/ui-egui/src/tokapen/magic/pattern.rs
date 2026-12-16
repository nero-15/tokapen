use super::*;
use egui::Color32;

#[derive(Clone)]
pub(super) struct Tile {
    n: usize,
    pixels: Vec<Option<[u8; 3]>>,
}
impl Default for Tile {
    fn default() -> Self {
        Self { n: 16, pixels: vec![None; 16 * 16] }
    }
}
impl Tile {
    // The swatch is independent of later drawing or erasing over the first repeat.
    // Four adjacent grayscale samples store one RGBA cell in a non-spot channel.
    pub(super) fn channel(&self) -> photocraft_doc::AlphaChannel {
        let mut mask = Surface::new(PixelFormat::GRAY8);
        let mut cells = vec![0.; self.n * self.n * 4];
        for (value, pixel) in self.pixels.iter().zip(cells.chunks_exact_mut(4)) {
            if let Some([r, g, b]) = value {
                pixel.copy_from_slice(&[*r as f32 / 255., *g as f32 / 255., *b as f32 / 255., 1.]);
            }
        }
        mask.write_region(Area::new(0, 0, (self.n * 4) as i32, self.n as i32), &cells);
        photocraft_doc::AlphaChannel::new(format!("とかぺん・もよう{}", self.n), mask)
    }
    pub(super) fn from_channel(channel: &photocraft_doc::AlphaChannel) -> Option<Self> {
        if channel.spot.is_some() || channel.surface.channels() != 1 {
            return None;
        }
        let n = match channel.name.as_str() {
            "とかぺん・もよう16" => 16,
            "とかぺん・もよう32" => 32,
            _ => return None,
        };
        let samples = channel.surface.read_region(Area::new(0, 0, (n * 4) as i32, n as i32));
        let pixels = samples.chunks_exact(4).map(|p| (p[3] > 0.5).then(|| [p[0], p[1], p[2]].map(|v| (v * 255.).round() as u8))).collect();
        Some(Self { n, pixels })
    }
    fn resize(&mut self, n: usize) {
        let mut pixels = vec![None; n * n];
        for (i, value) in pixels.iter_mut().enumerate() {
            *value = self.pixels[(i / n * self.n / n) * self.n + i % n * self.n / n];
        }
        self.pixels = pixels;
        self.n = n;
    }
    fn put(&mut self, x: i32, y: i32, color: Option<[u8; 3]>) {
        let n = self.n as i32;
        self.pixels[(y.rem_euclid(n) * n + x.rem_euclid(n)) as usize] = color;
    }
    fn segment(&mut self, a: [i32; 2], b: [i32; 2], color: Option<[u8; 3]>) {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let steps = dx.abs().max(dy.abs()).max(1);
        for i in 0..=steps {
            self.put(a[0] + dx * i / steps, a[1] + dy * i / steps, color);
        }
    }
    pub(super) fn fill(&self, surface: &mut Surface, bounds: Area) {
        let step = (384 / self.n) as i32;
        for y in (0..bounds.y1).step_by(step as usize) {
            for x in (0..bounds.x1).step_by(step as usize) {
                if let Some(rgb) = self.pixels[(y / step) as usize % self.n * self.n + (x / step) as usize % self.n] {
                    let [r, g, b] = rgb.map(|v| v as f32 / 255.);
                    surface.fill_rect(Area::new(x, y, x + step, y + step).intersect(&bounds), &[r, g, b, 1.]);
                }
            }
        }
    }
    fn display(&self, ui: &Ui, rect: Rect, count: usize) {
        let p = ui.painter();
        let step = rect.width() / (self.n * count) as f32;
        p.rect_filled(rect, 0, WHITE);
        for y in 0..self.n * count {
            for x in 0..self.n * count {
                let r = Rect::from_min_size(rect.min + vec2(x as f32, y as f32) * step, Vec2::splat(step));
                if let Some([r1, g, b]) = self.pixels[(y % self.n) * self.n + x % self.n] {
                    p.rect_filled(r, 0, Color32::from_rgb(r1, g, b));
                }
                if count == 1 {
                    p.rect_stroke(r, 0, Stroke::new(0.5, SELECTED), StrokeKind::Inside);
                }
            }
        }
        p.rect_stroke(rect, 0, Stroke::new(1., EDGE), StrokeKind::Inside);
    }
}
pub(super) struct Editor {
    pub(super) tile: Tile,
    undo: Vec<Tile>,
    last: Option<[i32; 2]>,
    color: Option<[u8; 3]>,
}
impl Editor {
    fn checkpoint(&mut self) {
        if self.undo.len() == 64 {
            self.undo.remove(0);
        }
        self.undo.push(self.tile.clone());
    }
}
pub(super) fn show(ui: &Ui, kit: &mut Kit, s: f32) -> Option<bool> {
    let color = kit.rgb();
    let editor = kit.pad.tile.get_or_insert_with(|| Editor { tile: kit.studio.pattern.clone(), undo: Vec::new(), last: None, color: Some(color) });
    let at = |x, y| ui.max_rect().center() + vec2(x, y) * s;
    let main = Rect::from_center_size(at(-112., -1.), Vec2::splat(364. * s));
    let preview = Rect::from_center_size(at(214., -69.), Vec2::splat(202. * s));
    let hit = ui.interact(main.expand(24. * s), ui.make_persistent_id("dot-editor"), Sense::click_and_drag());
    if (hit.clicked() || hit.is_pointer_button_down_on())
        && let Some(pos) = hit.interact_pointer_pos()
    {
        let cell = (pos - main.min) / main.width() * editor.tile.n as f32;
        let point = [cell.x.floor() as i32, cell.y.floor() as i32];
        if editor.last.is_none() {
            editor.checkpoint();
        }
        editor.tile.segment(editor.last.unwrap_or(point), point, editor.color);
        editor.last = Some(point);
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        editor.last = None;
    }
    editor.tile.display(ui, main, 1);
    editor.tile.display(ui, preview, 3);
    for (i, (n, label)) in [(16, "16 × 16"), (32, "32 × 32"), (0, "けす"), (1, "もどす")].into_iter().enumerate() {
        let selected = editor.tile.n == n || (n == 0 && editor.color.is_none());
        if button(ui, Rect::from_center_size(at(-369., -128. + i as f32 * 85.), vec2(97., 68.) * s), label, WHITE, selected).clicked() {
            match n {
                0 => editor.color = None,
                1 => {
                    if let Some(tile) = editor.undo.pop() {
                        editor.tile = tile;
                    }
                }
                _ if n != editor.tile.n => {
                    editor.checkpoint();
                    editor.tile.resize(n);
                }
                _ => (),
            }
        }
    }
    for (i, rgb) in
        [color, [29, 36, 43], [232, 67, 64], [251, 184, 55], [56, 155, 105], [40, 129, 196], [152, 106, 210], [248, 142, 186]].into_iter().enumerate()
    {
        let r = Rect::from_center_size(at(122. + i as f32 % 4. * 62., 78. + (i / 4) as f32 * 63.), Vec2::splat(53. * s));
        let label = format!("どっとのいろ {}", i + 1);
        let active = editor.color == Some(rgb);
        if state_hit(ui, r, &format!("magic.dot.color.{i}"), &label, true, Some(active)).clicked() {
            editor.color = Some(rgb);
        }
        let [r1, g, b] = rgb;
        ui.painter().circle(r.center(), r.width() * 0.44, Color32::from_rgb(r1, g, b), Stroke::new(if active { 4. } else { 1. }, INK));
    }
    for (i, label) in ["やめる", "あたらしいかみに しく"].into_iter().enumerate() {
        let r = Rect::from_center_size(at(-175. + i as f32 * 333., 243.), vec2(305., 74.) * s);
        if button(ui, r, label, WHITE, i == 1).clicked() {
            if i == 0 || editor.tile.pixels.iter().any(Option::is_some) {
                return Some(i == 1);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrapping_and_repeat_leave_no_grid_in_the_pixels() {
        let mut tile = Tile::default();
        tile.segment([15, 0], [17, 0], Some([255, 0, 0]));
        for i in [0, 1, 15] {
            assert_eq!(tile.pixels[i], Some([255, 0, 0]));
        }
        let mut surface = Surface::new(PixelFormat::RGBA8);
        tile.fill(&mut surface, Area::new(0, 0, 768, 100));
        for x in 360..432 {
            assert_eq!(surface.rgba(x, 0), [1., 0., 0., 1.]);
        }
        assert_eq!(surface.rgba(432, 0)[3], 0.);
        tile.resize(32);
        assert_eq!(tile.pixels[31], tile.pixels[0]);
        assert_eq!(Tile::from_channel(&tile.channel()).unwrap().pixels, tile.pixels);
    }
}
