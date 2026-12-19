//! Original backgrounds are stored with the drawing as pixels, never as a path.
use egui::{ColorImage, Context, TextureHandle};
use photocraft_doc::{Color, ColorMode, Document, SampleType, Size};

// The filename stem is a stable identifier. The index is only the display order.
const EDITION: u8 = 1;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Topic {
    #[default]
    All,
    Nature,
    Season,
    Town,
    Adventure,
    Train,
    Car,
}
impl Topic {
    pub(super) const LIST: [(Self, &'static str); 7] = [
        (Self::All, "すべて"),
        (Self::Nature, "海・自然"),
        (Self::Season, "季節"),
        (Self::Town, "街・くらし"),
        (Self::Adventure, "冒険・宇宙"),
        (Self::Train, "電車"),
        (Self::Car, "車"),
    ];
    pub(super) fn items(self) -> impl Iterator<Item = usize> {
        TOPICS.iter().enumerate().filter_map(move |(i, &t)| (self == Self::All || self == t).then_some(i))
    }
}
pub(super) fn recommended() -> impl Iterator<Item = usize> {
    ["coral", "keikyu-coast", "dinosaur", "orbit", "castle", "nissan-gtr", "flowers"].into_iter().filter_map(|id| IDS.iter().position(|&found| found == id))
}
const fn is_bitmap(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[0] == 137 && bytes[1] == 80 && bytes[2] == 78 && bytes[3] == 71
}

macro_rules! catalog {
    ($(($id:literal, $title:literal, $topic:ident, $source:expr)),+ $(,)?) => {
        pub(super) const NAMES:[&str;30]=[$($title),+];
        const IMAGES:[&[u8];NAMES.len()]=[$($source),+];
        const IDS:[&str;NAMES.len()]=[$($id),+];
        pub(super) const TOPICS: [Topic; NAMES.len()] = [$(Topic::$topic),+];
        const BITMAP: [bool; NAMES.len()] = [$(is_bitmap($source)),+];
    };
}
catalog!(
    ("coral", "海の中", Nature, include_bytes!("../../../../assets/tokapen/backgrounds/coral.svg")),
    ("kite", "たこあげ", Season, include_bytes!("../../../../assets/tokapen/backgrounds/kite.svg")),
    ("crescent", "三日月の夜", Adventure, include_bytes!("../../../../assets/tokapen/backgrounds/crescent.svg")),
    ("ice", "氷の国", Nature, include_bytes!("../../../../assets/tokapen/backgrounds/ice.svg")),
    ("sunset", "夕焼けの海", Nature, include_bytes!("../../../../assets/tokapen/backgrounds/sunset.svg")),
    ("mushrooms", "きのこの森", Nature, include_bytes!("../../../../assets/tokapen/backgrounds/mushrooms.svg")),
    ("flowers", "花ばたけ", Season, include_bytes!("../../../../assets/tokapen/backgrounds/flowers.svg")),
    ("sakura", "桜の公園", Season, include_bytes!("../../../../assets/tokapen/backgrounds/sakura.svg")),
    ("maple", "もみじの道", Season, include_bytes!("../../../../assets/tokapen/backgrounds/maple.svg")),
    ("pond", "すいれんの池", Nature, include_bytes!("../../../../assets/tokapen/backgrounds/pond.svg")),
    ("street", "お店の通り", Town, include_bytes!("../../../../assets/tokapen/backgrounds/street.svg")),
    ("railway", "高原の線路", Nature, include_bytes!("../../../../assets/tokapen/backgrounds/railway.svg")),
    ("harbor", "ヨットの港", Town, include_bytes!("../../../../assets/tokapen/backgrounds/harbor.svg")),
    ("balloon", "気球の丘", Town, include_bytes!("../../../../assets/tokapen/backgrounds/balloon.svg")),
    ("orbit", "宇宙旅行", Adventure, include_bytes!("../../../../assets/tokapen/backgrounds/orbit.svg")),
    ("bakery", "ケーキ屋さん", Town, include_bytes!("../../../../assets/tokapen/backgrounds/bakery.svg")),
    ("dinosaur", "恐竜の島", Adventure, include_bytes!("../../../../assets/tokapen/backgrounds/dinosaur.svg")),
    ("castle", "虹のお城", Adventure, include_bytes!("../../../../assets/tokapen/backgrounds/castle.svg")),
    ("treasure", "宝島", Adventure, include_bytes!("../../../../assets/tokapen/backgrounds/treasure.svg")),
    ("festival", "夏祭り", Season, include_bytes!("../../../../assets/tokapen/backgrounds/festival.svg")),
    ("keikyu-coast", "京急 2100形と海", Train, include_bytes!("../../../../assets/tokapen/backgrounds/keikyu-coast.png")),
    ("keikyu-bridge", "京急 ブルースカイの鉄橋", Train, include_bytes!("../../../../assets/tokapen/backgrounds/keikyu-bridge.png")),
    ("keikyu-station", "京急 イエローハッピーと駅", Train, include_bytes!("../../../../assets/tokapen/backgrounds/keikyu-station.png")),
    ("keikyu-night", "京急 1000形の夕焼け", Train, include_bytes!("../../../../assets/tokapen/backgrounds/keikyu-night.png")),
    ("nissan-gtr", "日産 GT-R とサーキット", Car, include_bytes!("../../../../assets/tokapen/backgrounds/nissan-gtr.png")),
    ("nissan-z", "日産 フェアレディZと海岸", Car, include_bytes!("../../../../assets/tokapen/backgrounds/nissan-z.png")),
    ("nissan-serena", "日産 セレナでキャンプ", Car, include_bytes!("../../../../assets/tokapen/backgrounds/nissan-serena.png")),
    ("toyota-supra", "トヨタ GRスープラと山道", Car, include_bytes!("../../../../assets/tokapen/backgrounds/toyota-supra.png")),
    ("toyota-land", "トヨタ ランドクルーザーの冒険", Car, include_bytes!("../../../../assets/tokapen/backgrounds/toyota-land.png")),
    ("toyota-prius", "トヨタ プリウスと未来の街", Car, include_bytes!("../../../../assets/tokapen/backgrounds/toyota-prius.png"))
);

pub(super) const WHALE: &[u8] = include_bytes!("../../../../assets/tokapen/whale.png");

fn png(data: &[u8], small: bool) -> Option<ColorImage> {
    let img = image::load_from_memory_with_format(data, image::ImageFormat::Png).ok()?;
    let img = if small { img.thumbnail(320, 240) } else { img };
    let rgba = img.into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba))
}

fn pixels(index: usize, small: bool) -> Option<ColorImage> {
    let data = *IMAGES.get(index)?;
    if !BITMAP[index] {
        return egui_extras::image::load_svg_bytes_with_size(data, egui::SizeHint::Width(if small { 320 } else { 3508 }), &Default::default()).ok();
    }
    png(data, small)
}

// Keep only bounded display-size textures in the egui context.
pub(super) fn cached(ctx: &Context, key: impl std::hash::Hash + std::fmt::Debug, load: impl FnOnce() -> Option<ColorImage>) -> Option<TextureHandle> {
    let id = egui::Id::unique(("tokapen-samples-v1", key));
    if let Some(texture) = ctx.data_mut(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(texture);
    }
    let texture = ctx.load_texture("tokapen-preview", load()?, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

pub(super) fn thumbnail(ctx: &Context, index: usize) -> Option<TextureHandle> {
    cached(ctx, (EDITION, *IDS.get(index)?), || pixels(index, true))
}

pub(super) fn whale(ctx: &Context) -> Option<TextureHandle> {
    cached(ctx, "whale", || png(WHALE, true))
}

fn paper(name: &str, img: ColorImage) -> Document {
    let size = Size::new(img.size[0] as u32, img.size[1] as u32);
    let mut doc = Document::with_background(name, size, ColorMode::Rgb, SampleType::U8, Color::WHITE);
    let rect = doc.bounds();
    let pixels: Vec<_> = img.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    doc.layers[0].surface_mut().unwrap().write_interleaved(rect, &pixels);
    doc
}

pub(super) fn reference() -> Option<Document> {
    Some(paper("クジラ", png(WHALE, false)?))
}

pub(super) fn preview(index: usize) -> Option<Document> {
    if index >= 20 {
        return document(index);
    }
    let image = egui_extras::image::load_svg_bytes_with_size(*IMAGES.get(index)?, egui::SizeHint::Width(1240), &Default::default()).ok()?;
    Some(paper(NAMES.get(index)?, image))
}

pub(super) fn document(index: usize) -> Option<Document> {
    Some(paper(NAMES.get(index)?, pixels(index, false)?))
}

#[test]
fn topics_cover_every_image_once_and_home_starts_with_three_different_subjects() {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    for (topic, _) in &Topic::LIST[1..] {
        assert!(topic.items().count() > 0);
        for i in topic.items() {
            assert!(seen.insert(i));
        }
    }
    assert_eq!(seen.len(), Topic::All.items().count());
    assert_eq!(Topic::Train.items().count(), 4);
    assert_eq!(Topic::Car.items().count(), 6);
    assert_eq!(recommended().collect::<HashSet<_>>().len(), 7);
    assert_eq!(recommended().take(3).map(|i| TOPICS[i]).collect::<HashSet<_>>().len(), 3);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check_saved_copy(source: &Document, mode: crate::tokapen::photo::Mode) {
        use crate::tokapen::{export, photo};
        let doc = photo::make_copy(source, Size::new(160, 113), mode).unwrap();
        let original = doc.layers[0].surface().unwrap().try_to_interleaved(doc.bounds()).unwrap();
        let mut app = crate::PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.session.add_document(doc, None);
        for erase in [false, true] {
            app.run("paint.stroke", serde_json::json!({"points":[[50,44,1],[58,44,1]],"color":"#0000ff","size":12,"hardness":1.0,"erase":erase})).unwrap();
            let doc = &app.session.active().unwrap().doc;
            let alpha = doc.layers[1].surface().unwrap().pixel(54, 44)[3];
            assert_eq!(alpha < 0.01, erase);
            assert_eq!(doc.layers[0].surface().unwrap().try_to_interleaved(doc.bounds()).unwrap(), original);
        }
        assert!(app.session.undo());
        let saved = photocraft_format::save_to_bytes(&app.session.active().unwrap().doc, &Default::default()).unwrap();
        let reopened = photocraft_format::load_from_bytes(&saved).unwrap();
        assert!(reopened.layers[1].surface().unwrap().pixel(54, 44)[3] > 0.5);
        let pdf = export::image::encode(export::image::render(&reopened).unwrap(), export::Kind::Pdf).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        assert_eq!(reopened.layers[0].surface().unwrap().try_to_interleaved(reopened.bounds()).unwrap(), original);
    }

    #[test]
    fn all_thirty_backgrounds_are_local_distinct_landscapes() {
        let ctx = egui::Context::default();
        let mut seen = std::collections::HashSet::new();
        for (i, name) in NAMES.iter().enumerate() {
            assert!(seen.insert(*name));
            assert!(seen.insert(IDS[i]));
            let a = thumbnail(&ctx, i).unwrap();
            assert_eq!(a.id(), thumbnail(&ctx, i).unwrap().id());
            assert!(a.size()[0] <= 360);
            let doc = document(i).unwrap();
            assert!((doc.size.width as f32 / doc.size.height as f32 - 1.414).abs() < 0.01);
            assert!(doc.size.width >= 1400);
            for mode in [crate::tokapen::photo::Mode::Photo, crate::tokapen::photo::Mode::Coloring] {
                check_saved_copy(&doc, mode);
            }
            let view = photocraft_compose::thumbnail(&doc, 80);
            assert!(view.pixels.chunks_exact(4).all(|p| p[3] == 255));
            assert!(view.pixels.chunks_exact(4).any(|p| p[0].abs_diff(p[2]) > 30));
        }
        assert!(document(30).is_none());
        assert!(thumbnail(&ctx, usize::MAX).is_none());
    }
}
