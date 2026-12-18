//! Original backgrounds are stored with the drawing as pixels, never as a path.
use egui::{ColorImage, Context, TextureHandle};
use photocraft_doc::{Color, ColorMode, Document, SampleType, Size};

// The filename stem is a stable identifier. The index is only the display order.
const EDITION: u8 = 1;
macro_rules! catalog {
    ($(($id:literal, $title:literal, $source:expr)),+ $(,)?) => {
        pub(super) const NAMES:[&str;30]=[$($title),+];
        const IMAGES:[&[u8];NAMES.len()]=[$($source),+];
        const IDS:[&str;NAMES.len()]=[$($id),+];
    };
}
catalog!(
    ("coral", "海の中", include_bytes!("../../../../assets/tokapen/backgrounds/coral.svg")),
    ("kite", "たこあげ", include_bytes!("../../../../assets/tokapen/backgrounds/kite.svg")),
    ("crescent", "三日月の夜", include_bytes!("../../../../assets/tokapen/backgrounds/crescent.svg")),
    ("ice", "氷の国", include_bytes!("../../../../assets/tokapen/backgrounds/ice.svg")),
    ("sunset", "夕焼けの海", include_bytes!("../../../../assets/tokapen/backgrounds/sunset.svg")),
    ("mushrooms", "きのこの森", include_bytes!("../../../../assets/tokapen/backgrounds/mushrooms.svg")),
    ("flowers", "花ばたけ", include_bytes!("../../../../assets/tokapen/backgrounds/flowers.svg")),
    ("sakura", "桜の公園", include_bytes!("../../../../assets/tokapen/backgrounds/sakura.svg")),
    ("maple", "もみじの道", include_bytes!("../../../../assets/tokapen/backgrounds/maple.svg")),
    ("pond", "すいれんの池", include_bytes!("../../../../assets/tokapen/backgrounds/pond.svg")),
    ("street", "お店の通り", include_bytes!("../../../../assets/tokapen/backgrounds/street.svg")),
    ("railway", "高原の線路", include_bytes!("../../../../assets/tokapen/backgrounds/railway.svg")),
    ("harbor", "ヨットの港", include_bytes!("../../../../assets/tokapen/backgrounds/harbor.svg")),
    ("balloon", "気球の丘", include_bytes!("../../../../assets/tokapen/backgrounds/balloon.svg")),
    ("orbit", "宇宙旅行", include_bytes!("../../../../assets/tokapen/backgrounds/orbit.svg")),
    ("bakery", "ケーキ屋さん", include_bytes!("../../../../assets/tokapen/backgrounds/bakery.svg")),
    ("dinosaur", "恐竜の島", include_bytes!("../../../../assets/tokapen/backgrounds/dinosaur.svg")),
    ("castle", "虹のお城", include_bytes!("../../../../assets/tokapen/backgrounds/castle.svg")),
    ("treasure", "宝島", include_bytes!("../../../../assets/tokapen/backgrounds/treasure.svg")),
    ("festival", "夏祭り", include_bytes!("../../../../assets/tokapen/backgrounds/festival.svg")),
    ("keikyu-coast", "京急 2100形と海", include_bytes!("../../../../assets/tokapen/backgrounds/keikyu-coast.png")),
    ("keikyu-bridge", "京急 ブルースカイの鉄橋", include_bytes!("../../../../assets/tokapen/backgrounds/keikyu-bridge.png")),
    ("keikyu-station", "京急 イエローハッピーと駅", include_bytes!("../../../../assets/tokapen/backgrounds/keikyu-station.png")),
    ("keikyu-night", "京急 1000形の夕焼け", include_bytes!("../../../../assets/tokapen/backgrounds/keikyu-night.png")),
    ("nissan-gtr", "日産 GT-R とサーキット", include_bytes!("../../../../assets/tokapen/backgrounds/nissan-gtr.png")),
    ("nissan-z", "日産 フェアレディZと海岸", include_bytes!("../../../../assets/tokapen/backgrounds/nissan-z.png")),
    ("nissan-serena", "日産 セレナでキャンプ", include_bytes!("../../../../assets/tokapen/backgrounds/nissan-serena.png")),
    ("toyota-supra", "トヨタ GRスープラと山道", include_bytes!("../../../../assets/tokapen/backgrounds/toyota-supra.png")),
    ("toyota-land", "トヨタ ランドクルーザーの冒険", include_bytes!("../../../../assets/tokapen/backgrounds/toyota-land.png")),
    ("toyota-prius", "トヨタ プリウスと未来の街", include_bytes!("../../../../assets/tokapen/backgrounds/toyota-prius.png"))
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
    if index < 20 {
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
