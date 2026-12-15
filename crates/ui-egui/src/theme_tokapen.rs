//! tokapen: pale blue panels with a neutral canvas for judging photo colours.
use super::Tokens;
use egui::Color32;

pub(super) fn ink() -> Tokens {
    let rgb = Color32::from_rgb;
    let outline = rgb(82, 112, 129);
    let teal = rgb(12, 96, 122);
    Tokens {
        dark: false,
        chrome: rgb(228, 242, 249),
        canvas: rgb(194, 201, 205),
        dock: rgb(216, 235, 245),
        card: rgb(246, 251, 254),
        card_border: outline,
        field: Color32::WHITE,
        field_border: outline,
        hover: rgb(213, 238, 250),
        pressed: rgb(185, 224, 242),
        text: rgb(19, 44, 61),
        text_dim: rgb(35, 64, 83),
        text_faint: rgb(57, 83, 97),
        icon: rgb(28, 62, 80),
        accent: teal,
        accent_soft: rgb(198, 230, 245),
        accent_border: teal,
        accent_text: rgb(5, 75, 99),
        separator: rgb(156, 184, 199),
        shadow: Color32::from_black_alpha(32),
        primary_bg: teal,
        primary_text: Color32::WHITE,
        danger: rgb(156, 40, 51),
        warning: rgb(126, 68, 9),
        radius_sm: 4.0,
        radius: 7.0,
        radius_lg: 12.0,
        bevel: false,
        pro: true,
        tab_strip: rgb(215, 232, 242),
        row_selected: rgb(190, 226, 243),
        histogram_bg: rgb(241, 247, 250),
        histogram_level: 65,
        caption_close: rgb(170, 47, 59),
        caption_close_text: Color32::WHITE,
        scrim: Color32::from_black_alpha(90),
    }
}
