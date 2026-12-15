//! tokapen: low-saturation ink surfaces, with cyan reserved for focus and primary actions.
use super::Tokens;
use egui::Color32;

pub(super) fn ink() -> Tokens {
    let rgb = Color32::from_rgb;
    let sky = rgb(125, 205, 227);
    let outline = rgb(137, 163, 173);
    Tokens {
        dark: true,
        chrome: rgb(34, 45, 51),
        canvas: rgb(22, 30, 35),
        dock: rgb(26, 36, 41),
        card: rgb(39, 51, 58),
        card_border: outline,
        field: rgb(21, 32, 39),
        field_border: outline,
        hover: rgb(48, 66, 74),
        pressed: rgb(25, 46, 55),
        text: rgb(242, 247, 248),
        text_dim: rgb(209, 226, 230),
        text_faint: rgb(182, 203, 211),
        icon: rgb(216, 231, 234),
        accent: sky,
        accent_soft: rgb(40, 65, 76),
        accent_border: sky,
        accent_text: rgb(149, 222, 241),
        separator: rgb(81, 102, 111),
        shadow: Color32::TRANSPARENT,
        primary_bg: sky,
        primary_text: rgb(11, 47, 64),
        danger: rgb(255, 160, 155),
        warning: rgb(255, 213, 132),
        radius_sm: 3.0,
        radius: 6.0,
        radius_lg: 10.0,
        bevel: false,
        pro: true,
        tab_strip: rgb(30, 41, 47),
        row_selected: rgb(38, 67, 79),
        histogram_bg: rgb(18, 26, 30),
        histogram_level: 225,
        caption_close: rgb(170, 47, 59),
        caption_close_text: Color32::WHITE,
        scrim: Color32::from_black_alpha(120),
    }
}
