//! Separate the rounded title face from control labels and tabular numerals.
//! Only installed OS faces are used; no font file is copied into a drawing or package.
use egui::{FontData, FontFamily, FontId, Ui};

pub(crate) const DISPLAY: &str = "tokapen-display";

#[cfg(target_os = "macos")]
pub(crate) fn installed_body() -> Option<FontData> {
    let data = std::fs::read("/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc").ok()?;
    data.starts_with(b"ttcf").then(|| FontData::from_owned(data))
}

pub(crate) fn installed_heading() -> Option<FontData> {
    #[cfg(target_os = "macos")]
    let path = std::path::PathBuf::from("/System/Library/Fonts/ヒラギノ丸ゴ ProN W4.ttc");
    #[cfg(target_os = "windows")]
    let path = std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts").join("meiryob.ttc");
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let data = std::fs::read(path).ok()?;
        if data.starts_with(b"ttcf") {
            return Some(FontData::from_owned(data));
        }
    }
    None
}

pub(super) fn heading(ui: &Ui, size: f32) -> FontId {
    let family = FontFamily::Name(DISPLAY.into());
    if ui.fonts(|fonts| fonts.definitions().families.contains_key(&family)) { FontId::new(size, family) } else { FontId::proportional(size) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_on_child_surfaces_meet_contrast_targets() {
        use crate::tokapen::screen::{EDGE, INK, PANEL, SELECTED, SUN};
        let luminance = |color: egui::Color32| {
            let lin = |v: u8| {
                let c = f32::from(v) / 255.;
                if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * lin(color.r()) + 0.7152 * lin(color.g()) + 0.0722 * lin(color.b())
        };
        for bg in [PANEL, SELECTED, egui::Color32::WHITE, SUN] {
            assert!((luminance(bg) + 0.05) / (luminance(INK) + 0.05) >= 4.5);
            assert!((luminance(bg) + 0.05) / (luminance(EDGE) + 0.05) >= 3.);
        }
    }
    #[test]
    fn headings_labels_and_digits_render_on_fractional_displays() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let has_local_heading = installed_heading().is_some();
        for scale in [1., 1.25, 2.] {
            let mut input = egui::RawInput::default();
            input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
            for _ in 0..3 {
                ctx.run_ui(input.clone(), |ui| {
                    let title = heading(ui, 24.);
                    let digits = FontId::monospace(16.);
                    assert_eq!(title.family, FontFamily::Name(DISPLAY.into()));
                    let measure = |s: &str, f: &FontId| ui.fonts_mut(|fonts| fonts.layout_no_wrap(s.into(), f.clone(), egui::Color32::BLACK).size());
                    if has_local_heading {
                        assert!(ui.fonts_mut(|fonts| fonts.has_glyphs(&title, "ぺべばぱシツ17写真と背景")));
                        #[cfg(target_os = "macos")]
                        assert!(ui.fonts_mut(|fonts| fonts.has_glyphs(&FontId::proportional(14.), "キャンバスの色")));
                        for face in [crate::theme::medium(14.), crate::theme::semibold(16.)] {
                            assert!(ui.fonts_mut(|fonts| fonts.has_glyphs(&face, "環境設定保存済み")));
                        }
                    }
                    for text in ["ぺ／べ", "ば／ぱ", "シ／ツ", "1／7"] {
                        for face in [&title, &FontId::proportional(17.)] {
                            let size = measure(text, face);
                            assert!(size.x > 0. && size.x < 108. && size.y > 0. && size.y < 44.);
                        }
                    }
                    assert!((measure("111", &digits).x - measure("777", &digits).x).abs() < 0.1);
                })
                .textures_delta
                .clear();
            }
        }
    }
}
