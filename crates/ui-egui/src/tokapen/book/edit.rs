//! The saved project contains the rendered pixels only. No input history or font files.
use super::*;
use egui::{ColorImage, FontId, Pos2, Sense, Stroke, TextBuffer, text::CharIndex};
use unicode_normalization::UnicodeNormalization;

const COLORS: [[u8; 3]; 6] = [[29, 49, 68], [220, 51, 82], [19, 116, 188], [17, 135, 89], [123, 74, 190], [255, 255, 255]];
const KANA: [&str; 2] = [
    "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをんー、。！　",
    "がぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽぁぃぅぇぉゃゅょっゔゎー、。！？　",
];

// Filter before egui updates its cursor and lays out the edit. Inserting a fourth
// line in the middle must never truncate the existing end of the child's story.
#[derive(Default)]
struct CaptionText(String);

impl TextBuffer for CaptionText {
    fn is_mutable(&self) -> bool {
        true
    }
    fn as_str(&self) -> &str {
        &self.0
    }
    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Self>()
    }
    fn delete_char_range(&mut self, range: std::ops::Range<CharIndex>) {
        self.0.delete_char_range(range);
    }
    fn insert_text(&mut self, text: &str, index: CharIndex) -> usize {
        let mut breaks = self.0.matches('\n').count();
        let space = 24usize.saturating_sub(self.0.chars().count());
        let mut bytes = 0;
        for c in text.chars().take(space) {
            if c == '\n' {
                if breaks >= 2 {
                    break;
                }
                breaks += 1;
            }
            bytes += c.len_utf8();
        }
        self.0.insert_text(&text[..bytes], index)
    }
}
impl CaptionText {
    fn push(&mut self, c: char) -> bool {
        self.insert_text(c.encode_utf8(&mut [0; 4]), CharIndex(self.0.chars().count())) > 0
    }
}

pub(super) struct Editor {
    image: art::Raster,
    texture: TextureHandle,
    onion: Option<TextureHandle>,
    back: bool,
    input: Option<CaptionText>,
    small: bool,
    bubble: bool,
    big: bool,
    color: usize,
    anchor: Vec2,
    stroke: Vec<Vec2>,
    caption: Option<Caption>,
    invalid: bool,
    focus: bool,
}

struct Caption {
    pixels: ColorImage,
    texture: TextureHandle,
    size: Vec2,
}

fn caption(ctx: &Context, text: &str, rgb: [u8; 3], big: bool, bubble: bool, image: &art::Raster) -> Option<Caption> {
    let normalized: String = text.nfc().collect();
    if normalized.trim().is_empty() || normalized.split('\n').count() > 3 {
        return None;
    }
    let font = FontId::proportional(46.);
    let (galley, atlas) = ctx.fonts_mut(|fonts| {
        if !normalized.split('\n').all(|line| fonts.has_glyphs(&font, line)) {
            return None;
        }
        let layout = fonts.layout_no_wrap(normalized, font, Color32::WHITE);
        Some((layout, fonts.image()))
    })?;
    let scale = ctx.pixels_per_point().clamp(0.5, 3.);
    let pad = (12. * scale).ceil() as usize;
    let w = (galley.size().x * scale).ceil() as usize + 2 * pad;
    let h = (galley.size().y * scale).ceil() as usize + 2 * pad;
    let mut pixels = ColorImage::filled([w, h + if bubble { pad } else { 0 }], Color32::TRANSPARENT);
    if bubble {
        for y in 0..h {
            let trim = pad.saturating_sub(y.min(h - y - 1));
            for x in trim..w - trim {
                pixels[(x, y)] = if y < 2 || y + 2 >= h || x < trim + 2 || x + 2 >= w - trim { INK } else { Color32::WHITE };
            }
        }
        for j in 0..pad {
            for i in 0..(pad - j) * 2 {
                pixels[(w / 3 + i, h + j)] = INK;
            }
        }
    }
    for row in &galley.rows {
        for glyph in &row.glyphs {
            let uv = glyph.uv_rect;
            if uv.is_nothing() {
                continue;
            }
            let start = (row.pos.to_vec2() + glyph.pos.to_vec2() + uv.offset) * scale + Vec2::splat(pad as f32);
            let rect = (uv.size * scale).round();
            let (gw, gh) = (rect.x as usize, rect.y as usize);
            for y in 0..gh {
                let dy = start.y.round() as i32 + y as i32;
                if dy < 0 || dy >= h as i32 {
                    continue;
                }
                for x in 0..gw {
                    let dx = start.x.round() as i32 + x as i32;
                    if dx < 0 || dx >= w as i32 {
                        continue;
                    }
                    let ax = uv.min[0] as usize + x * (uv.max[0] - uv.min[0]) as usize / gw;
                    let ay = uv.min[1] as usize + y * (uv.max[1] - uv.min[1]) as usize / gh;
                    if ax >= atlas.size[0] || ay >= atlas.size[1] {
                        continue;
                    }
                    let a = atlas[(ax, ay)].a();
                    if a == 0 {
                        continue;
                    }
                    let p = &mut pixels[(dx as usize, dy as usize)];
                    let color = Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a);
                    *p = p.gamma_multiply_u8(255 - a) + color;
                }
            }
        }
    }
    let factor = (if big { 0.115 } else { 0.066 }) * image.height as f32 / (scale * 46.);
    let ratio = factor.min(image.width as f32 * 0.96 / w as f32).min(image.height as f32 * 0.95 / pixels.size[1] as f32);
    let size = vec2(w as f32 / image.width as f32, pixels.size[1] as f32 / image.height as f32) * ratio;
    let texture = ctx.load_texture("tokapen-caption", pixels.clone(), egui::TextureOptions::LINEAR);
    Some(Caption { pixels, texture, size })
}

impl Caption {
    fn rect(&self, area: Rect, anchor: Vec2) -> Rect {
        let half = self.size * 0.5;
        let anchor = anchor.max(half).min(Vec2::splat(1.) - half);
        Rect::from_center_size(area.min + area.size() * anchor, self.size * area.size())
    }
    fn stamp(&self, image: &mut art::Raster, anchor: Vec2) {
        let rect = self.rect(Rect::from_min_size(Pos2::ZERO, vec2(image.width as f32, image.height as f32)), anchor);
        for y in rect.top().floor() as u32..(rect.bottom().ceil() as u32).min(image.height) {
            for x in rect.left().floor() as u32..(rect.right().ceil() as u32).min(image.width) {
                let uv = (egui::pos2(x as f32 + 0.5, y as f32 + 0.5) - rect.min) / rect.size();
                let [w, h] = self.pixels.size;
                let column = ((uv.x * w as f32) as usize).min(w - 1);
                let row = ((uv.y * h as f32) as usize).min(h - 1);
                let c = self.pixels[(column, row)];
                let at = ((y * image.width + x) * 3) as usize;
                for (dst, src) in image.data[at..at + 3].iter_mut().zip(c.to_array()) {
                    *dst = src.saturating_add((u16::from(*dst) * u16::from(255 - c.a()) / 255) as u8);
                }
            }
        }
    }
}

impl Editor {
    pub(super) fn typing(&self) -> bool {
        self.input.is_some()
    }
    pub(super) fn new(ctx: &Context, image: art::Raster, typing: bool, back: bool, onion: Option<TextureHandle>) -> Self {
        Self {
            texture: art::texture(ctx, &image),
            image,
            back,
            onion,
            input: typing.then(CaptionText::default),
            color: 0,
            big: false,
            bubble: false,
            small: false,
            anchor: Vec2::splat(0.5),
            stroke: Vec::new(),
            caption: None,
            invalid: false,
            focus: true,
        }
    }
    fn controls(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["くろ", "あか", "あお", "みどり", "むらさき", "しろ"].into_iter().enumerate() {
                let [r, g, b] = COLORS[i];
                let fill = Color32::from_rgb(r, g, b);
                if ui
                    .add(
                        egui::Button::new(RichText::new(label).size(15.).color(if i == 5 { INK } else { Color32::WHITE }))
                            .min_size(vec2(59., 38.))
                            .fill(fill)
                            .stroke(Stroke::new(if self.color == i { 4. } else { 1. }, if self.color == i { SUN } else { INK })),
                    )
                    .clicked()
                {
                    self.color = i;
                    changed = true;
                }
            }
            if button(ui, if self.typing() { "おおきく" } else { "ふとく" }, self.big) {
                self.big = !self.big;
                changed = true;
            }
            if self.typing() && button(ui, "ふきだし", self.bubble) {
                self.bubble = !self.bubble;
                changed = true;
            }
        });
        let Some(text) = self.input.as_mut() else {
            return false;
        };
        ui.horizontal_wrapped(|ui| {
            let edit =
                ui.add(egui::TextEdit::multiline(text).desired_rows(3).desired_width(320.).char_limit(24).text_color(INK).hint_text("24もじ・3ぎょうまで"));
            if self.focus {
                edit.request_focus();
                self.focus = false;
            }
            changed |= edit.changed();
            if button(ui, "が・ゃ・っ", self.small) {
                self.small = !self.small;
            }
            if button(ui, "けす", false) {
                text.0.pop();
                changed = true;
            }
            if button(ui, "かいぎょう", false) {
                changed |= text.push('\n');
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3., 3.);
            for c in KANA[self.small as usize].chars() {
                if ui.add_sized([37., 35.], egui::Button::new(RichText::new(c.to_string()).size(19.).color(INK)).fill(Color32::WHITE)).clicked() {
                    changed |= text.push(c);
                }
            }
        });
        changed
    }

    fn surface(&mut self, ui: &mut Ui) {
        if self.controls(ui)
            && let Some(text) = &self.input
        {
            self.caption = caption(ui.ctx(), text.as_str(), COLORS[self.color], self.big, self.bubble, &self.image);
            self.invalid = !text.as_str().trim().is_empty() && self.caption.is_none();
        }
        if self.invalid {
            ui.label("3ぎょうまで。つかえる もじを えらんでね");
        }
        let paper = paint(ui, &self.texture, ui.available_rect_before_wrap().shrink(9.), Color32::WHITE);
        if let Some(texture) = &self.onion {
            paint(ui, texture, paper, Color32::WHITE.gamma_multiply(0.22));
        }
        let hit = ui.interact(paper, ui.make_persistent_id("book-pen"), Sense::click_and_drag());
        if let Some(pos) = hit.interact_pointer_pos().filter(|p| paper.contains(*p)) {
            let at = (pos - paper.min) / paper.size();
            if self.typing() {
                self.anchor = at;
            } else if hit.is_pointer_button_down_on() || hit.clicked() || hit.drag_stopped() {
                self.stroke.push(at);
            }
        }
        if let Some(caption) = &self.caption {
            ui.painter().image(caption.texture.id(), caption.rect(paper, self.anchor), Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
        }
        let rgb = COLORS[self.color];
        let size = if self.big { 0.024 } else { 0.008 };
        for pair in self.stroke.windows(2) {
            ui.painter().line_segment(
                [paper.min + pair[0] * paper.size(), paper.min + pair[1] * paper.size()],
                Stroke::new(size * paper.height(), Color32::from_rgb(rgb[0], rgb[1], rgb[2])),
            );
        }
        if !self.stroke.is_empty() && !ui.input(|i| i.pointer.primary_down()) {
            let dim = vec2(self.image.width as f32, self.image.height as f32);
            let mut prev = self.stroke[0] * dim;
            let radius = ((dim.y * size * 0.5) as i32).max(1);
            for p in self.stroke.drain(..) {
                let end = p * dim;
                let steps = ((end - prev).length() / radius as f32 * 2.).ceil().max(1.) as usize;
                for index in 0..=steps {
                    let dot = prev + (end - prev) * (index as f32 / steps as f32);
                    art::dot(&mut self.image, dot.x as i32, dot.y as i32, radius, rgb);
                }
                prev = end;
            }
            self.texture = art::texture(ui.ctx(), &self.image);
        }
    }
}

impl Book {
    pub(super) fn edit_page(&mut self, ui: &mut Ui, paths: &Paths) -> ResultOf<()> {
        let mut page = self.current().ok_or(FAILED)?;
        let Some(editor) = &mut self.edit else {
            return Ok(());
        };
        let (cancel, ok) = ui
            .horizontal_wrapped(|ui| {
                let stop = button(ui, "やめる", false);
                let accept = button(ui, "これにする", true);
                ui.label(if editor.typing() { "もじを おく ところを おしてね" } else { "かみに かいてね" });
                (stop, accept)
            })
            .inner;
        if cancel {
            self.edit = None;
            return Ok(());
        }
        editor.surface(ui);
        if ok && !ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let mut image = editor.image.clone();
            if editor.typing() {
                let Some(caption) = &editor.caption else {
                    return Ok(());
                };
                caption.stamp(&mut image, editor.anchor);
            }
            let key = Some(files::store_image(&paths.root, &image)?);
            if editor.back {
                page.back = key;
            } else {
                page.copy = key;
            }
            self.change(paths, page)?;
            self.edit = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_limits_newlines_at_input_even_in_the_middle_and_keeps_existing_text() {
        let mut text = CaptionText::default();
        assert_eq!(text.insert_text("あ\nい\nう", CharIndex(0)), 5);
        assert_eq!(text.insert_text("\n", CharIndex(1)), 0);
        assert!(!text.push('\n'));
        assert_eq!(text.as_str(), "あ\nい\nう");
        text.delete_char_range(CharIndex(1)..CharIndex(2));
        assert!(text.push('\n'));
        assert!(!text.push('\n'));
        assert_eq!(text.insert_text("か\nき", CharIndex(1)), 1);
        assert_eq!(text.as_str(), "あかい\nう\n");
        assert_eq!(text.insert_text(&"お".repeat(25), CharIndex(0)), 18);
        assert!(!text.push('お'));
    }

    #[test]
    fn atlas_stamp_and_bubble_stay_on_the_sheet_and_preserve_untouched_pixels() {
        let ctx = Context::default();
        ctx.run_ui(Default::default(), |ui| {
            let mut img = art::white(800, 480);
            for bubble in [false, true] {
                let cap = caption(ui.ctx(), "A\nB", COLORS[0], true, bubble, &img).unwrap();
                assert!(cap.pixels.pixels.iter().any(|p| p.a() > 0));
                let area = Rect::from_min_size(Pos2::ZERO, vec2(800., 480.));
                let corner = cap.rect(area, Vec2::ZERO);
                assert!(area.expand(0.01).contains_rect(corner));
                cap.stamp(&mut img, Vec2::ZERO);
                assert!(img.data.iter().any(|&p| p < 150));
                assert_eq!(&img.data[img.data.len() - 3..], &[255; 3]);
            }
            assert!(caption(ui.ctx(), "a\nb\nc\nd", COLORS[0], false, false, &img).is_none());
            assert!(caption(ui.ctx(), "\u{10FFFF}", COLORS[0], false, false, &img).is_none());
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn caption_pixels_survive_restart_png_and_a4_without_saving_input_text() {
        use crate::tokapen::export::{Kind, image};
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        // Let the desktop's on-demand fonts settle before checking kana coverage.
        for _ in 0..12 {
            ctx.run_ui(Default::default(), |ui| {
                ui.label("がっこう きゃく");
            })
            .textures_delta
            .clear();
        }
        let kana = ctx.fonts_mut(|fonts| fonts.has_glyphs(&FontId::proportional(46.), "がっこうきゃく"));
        #[cfg(target_os = "macos")]
        assert!(kana, "Japanese UI fonts missing");
        // Headless systems without a Japanese font must still exercise raster output.
        let text = if kana { "か\u{3099}っこう\nきゃく" } else { "InkStory\nRedRuby" };
        let mut original = art::white(842, 595);
        let cap = caption(&ctx, text, COLORS[1], true, true, &original).unwrap();
        cap.stamp(&mut original, Vec2::splat(0.5));
        let root = tempfile::tempdir().unwrap();
        let paths = Paths { root: root.path().join("tokapenData/book"), art: root.path().join("art"), out: root.path().join("exports") };
        let mut page = Page::new("1-000");
        page.copy = Some(files::store_image(&paths.root, &original).unwrap());
        files::save(&paths.root, &Project { pages: vec![page], ..Default::default() }).unwrap();
        let saved = std::fs::read_to_string(paths.root.join("shelf.json")).unwrap();
        for line in text.nfc().collect::<String>().split('\n') {
            assert!(!saved.contains(line));
        }
        let reopened = files::load(&paths.root).unwrap();
        let restored = paths.render(&reopened.pages[0]).unwrap();
        assert!(original.data == restored.data);
        let red = |rgb: &[u8]| rgb[0] > 150 && rgb[1] < 120 && rgb[2] < 140;
        let expected = original.data.chunks_exact(3).filter(|p| red(p)).count();
        assert!(expected > 100);
        let png = image::encode(restored, Kind::Png).unwrap();
        let name = files::publish(&paths, &reopened.pages, &AtomicBool::new(false)).unwrap();
        let pdf = std::fs::read(paths.out.join(name)).unwrap();
        for (name, bytes) in [("page.png", png), ("page.pdf", pdf)] {
            let options = photocraft_io::ImportOptions { pdf_dpi: 72., ..Default::default() };
            let doc = photocraft_io::import_with_options(name, &bytes, &options).unwrap().document;
            let rendered = image::render(&doc).unwrap();
            assert!(rendered.width.abs_diff(842) <= 1 && rendered.height.abs_diff(595) <= 1);
            let count = rendered.data.chunks_exact(3).filter(|p| red(p)).count();
            assert!(count.abs_diff(expected) < expected / 4, "{name} lost caption ink: {count}/{expected}");
            for line in text.nfc().collect::<String>().split('\n') {
                assert!(!bytes.windows(line.len()).any(|w| w == line.as_bytes()));
            }
        }
    }

    #[test]
    fn palette_supports_dakuten_small_kana_and_nfc() {
        let labels = KANA.concat();
        for c in "がぴっゃゅょぁぃぅぇぉ".chars() {
            assert!(labels.contains(c));
        }
        assert_eq!("か\u{3099}".nfc().collect::<String>(), "が");
    }
}
