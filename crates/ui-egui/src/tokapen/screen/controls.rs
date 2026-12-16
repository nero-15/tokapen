use super::super::mix::Command;
use super::super::model::{Kit, Pen, TOOLS};
use super::{
    Action, COLORS, INK, NAMES, PANEL, SELECTED, SUN, WHITE, check_color,
    icons::{clear_icon, focus_icon, glyph, mix_icon, replay_icon, tool_icon},
    layout::Layout,
    state_hit,
};
use crate::PhotocraftApp;
use egui::{Align2, Color32, FontId, Rect, Shape, Stroke, StrokeKind, Ui, vec2};

/// Press or navigate to read the complete name without shrinking the paper.
/// Paint on a non-interactive layer, clear of the finger and the next target.
pub(super) fn magnify(ui: &Ui, target: Rect, label: &str) {
    let bounds = ui.max_rect();
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("read-label")));
    let galley = p.layout_no_wrap(label.to_owned(), FontId::proportional(22.), INK);
    let size = galley.size() + vec2(26., 14.);
    let limit = bounds.shrink2(size * 0.5 + vec2(3., 3.));
    if !limit.is_positive() {
        return;
    }
    let above = target.top() - 36. - size.y * 0.5;
    let y = if above >= limit.top() { above } else { target.bottom() + 16. + size.y * 0.5 };
    let c = limit.clamp(egui::pos2(target.center().x, y));
    p.rect(Rect::from_center_size(c, size), 10., WHITE, (1.5, INK), StrokeKind::Inside);
    p.galley(c - galley.size() * 0.5, galley, INK);
}

/// Keep the whole control clickable, including the gap around its painted face.
fn control(ui: &Ui, r: Rect, id: &str, label: &str, fill: Color32, selected: Option<bool>, s: f32) -> bool {
    let response = state_hit(ui, r, id, label, true, selected);
    if response.is_pointer_button_down_on() {
        magnify(ui, r, label);
    } else if response.hovered() {
        response.clone().on_hover_ui(|ui| {
            ui.label(egui::RichText::new(label).size(20.));
        });
    }
    let face = if response.is_pointer_button_down_on() { SELECTED } else { fill };
    let outline = if selected == Some(true) {
        Stroke::new(2.4 * s, INK)
    } else if response.hovered() {
        Stroke::new(1.5 * s, INK)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(r.shrink(1.5 * s), (10. * s) as u8, face, outline, StrokeKind::Inside);
    response.clicked()
}

fn header(app: &PhotocraftApp, ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    let s = layout.scale;
    let mut action = None;
    for (r, id, label, action_id) in [
        (layout.more(), "draw.more", "もっと", Action::More),
        (layout.home(), "draw.home", "トップ", Action::Home),
        (layout.export(), "draw.export", "かきだす", Action::Export),
    ] {
        if control(ui, r, id, label, WHITE, None, s) {
            action = Some(action_id);
        }
        let paper = app.session.active().filter(|_| id == "draw.home");
        let offset = if paper.is_some() { 8. * s } else { 0. };
        ui.painter().text(r.center() - vec2(0., offset), Align2::CENTER_CENTER, label, FontId::proportional(15. * s), INK);
        if let Some(doc) = paper {
            let dirty = doc.is_dirty() || app.live_stroke.is_some();
            let at = r.center() + vec2(0., 10.) * s;
            ui.painter().circle_filled(at - vec2(21., 0.) * s, 3.5 * s, if dirty { SUN } else { INK });
            let status = if dirty {
                "まだ"
            } else if doc.path.is_some() {
                "ほぞん"
            } else {
                "さら"
            };
            ui.painter().text(at + vec2(5., 0.) * s, Align2::CENTER_CENTER, status, FontId::proportional((10. * s).max(9.)), INK);
        }
    }
    let magic = layout.magic();
    if control(ui, magic, "draw.magic", "まほう", Color32::from_rgb(238, 226, 253), Some(kit.pen.is_magic()), s) {
        action = Some(Action::Magic);
    }
    tool_icon(ui.painter(), magic.center() - vec2(22., 0.) * s, 0.28 * s, kit.magic_pen);
    ui.painter().text(magic.center() + vec2(10., 0.) * s, Align2::CENTER_CENTER, "まほう", FontId::proportional((13. * s).max(10.)), INK);
    for (i, (label, command)) in
        [("さくひん", Action::Gallery), ("もどす", Action::Undo), ("すすむ", Action::Redo), ("ぷりんと", Action::Print)].into_iter().enumerate()
    {
        let r = layout.header(i);
        let id = ["draw.gallery", "draw.undo", "draw.redo", "draw.print"][i];
        let enabled = app.session.active().is_some_and(|d| match command {
            Action::Undo => d.history.can_undo(),
            Action::Redo => d.history.can_redo(),
            _ => true,
        });
        let fill = if i == 3 {
            SUN
        } else if enabled {
            WHITE
        } else {
            PANEL
        };
        if !enabled {
            state_hit(ui, r, id, label, false, None);
        } else if control(ui, r, id, label, fill, None, s) {
            action = Some(command);
        }
        let mut p = ui.painter().clone();
        if !enabled {
            p.set_opacity(0.53);
        }
        if !layout.portrait {
            glyph(&p, r.center() - vec2(0.31 * r.width(), 0.), 0.46 * s, i);
        }
        p.text(r.center() + vec2(if layout.portrait { 0. } else { 11. }, 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional((13. * s).max(10.)), INK);
    }
    for (i, label) in ["ほそい", "ふつう", "ふとい"].into_iter().enumerate() {
        let r = layout.width(i);
        if control(ui, r, ["width.thin", "width.medium", "width.thick"][i], label, WHITE, Some(i == kit.width()), s) {
            action = Some(Action::Width(i));
        }
        ui.painter().circle_filled(r.center() - vec2(17., 0.) * s, [2.5, 4.5, 7.][i] * s, INK);
        ui.painter().text(r.center() + vec2(8., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional((11. * s).max(9.)), INK);
    }
    let replay = layout.replay();
    if control(ui, replay, "draw.replay", "もういっかい", WHITE, None, s) {
        action = Some(Action::Replay);
    }
    replay_icon(ui.painter(), replay.center() - vec2(43., 0.) * s, 0.8 * s);
    ui.painter().text(replay.center() + vec2(10., 0.) * s, Align2::CENTER_CENTER, "もういっかい", FontId::proportional((13. * s).max(10.)), INK);
    let r = layout.focus();
    let label = if kit.focused { "もどる" } else { "ひろく" };
    if control(ui, r, "draw.focus", label, WHITE, Some(kit.focused), s) {
        action = Some(Action::Focus);
    }
    focus_icon(ui.painter(), r.center() - vec2(26., 0.) * s, 0.85 * s, kit.focused);
    ui.painter().text(r.center() + vec2(11., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional((13. * s).max(10.)), INK);
    action
}

pub(super) const TOOL_NAMES: [&str; TOOLS.len()] =
    ["ぺん", "くれよん", "ふで", "けしごむ", "ばけつ", "みずたま", "すぷれー", "まーかー", "にじ", "ほし", "かがみ", "はなび", "はな", "はーと", "かみふぶき"];

fn tools(ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    let s = layout.scale;
    let mut action = None;
    for (i, pen) in TOOLS.into_iter().enumerate() {
        let name = TOOL_NAMES[pen as usize];
        let id = [
            "tool.ink",
            "tool.chalk",
            "tool.soft",
            "tool.eraser",
            "tool.bucket",
            "tool.dots",
            "tool.spray",
            "tool.marker",
            "tool.rainbow",
            "tool.star",
            "tool.mirror",
            "tool.firework",
            "tool.flower",
            "tool.heart",
            "tool.confetti",
        ][pen as usize];
        let r = layout.tool(i);
        if control(ui, r, id, name, WHITE, Some(kit.pen == pen), s) {
            action = Some(Action::Tool(pen));
        }
        tool_icon(ui.painter(), r.center() - vec2(0., 10.) * s, 0.54 * s, pen);
        let short = if r.width() < 55. && name == "かみふぶき" { "ふぶき" } else { name };
        let font = (12. * s).max(10.).min((r.width() - 2.) / short.chars().count() as f32);
        ui.painter().text(r.center() + vec2(0., 19.) * s, Align2::CENTER_CENTER, short, FontId::proportional(font), INK);
    }
    let clear = layout.clear();
    if control(ui, clear, "draw.clear", "ぜんぶけす", WHITE, None, s) {
        action = Some(Action::ConfirmErase);
    }
    clear_icon(ui.painter(), clear.center() - vec2(0., 10.) * s, s);
    ui.painter().text(
        clear.center() + vec2(0., 19.) * s,
        Align2::CENTER_CENTER,
        if clear.width() < 55. { "ぜんけし" } else { "ぜんぶけす" },
        FontId::proportional(10.),
        INK,
    );
    action
}

fn palette(ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    let s = layout.scale;
    let p = ui.painter();
    let sample = layout.sample();
    let [r, g, b] = kit.rgb();
    let edge = Stroke::new(s, INK.gamma_multiply(0.42));
    p.rect_filled(sample, (10. * s) as u8, WHITE);
    p.circle(sample.center() - vec2(55., 0.) * s, 14. * s, Color32::from_rgb(r, g, b), edge);
    p.text(
        sample.center() + vec2(12., -9.) * s,
        Align2::CENTER_CENTER,
        if kit.mixed.is_some() { "まぜたいろ" } else { NAMES[kit.shade] },
        FontId::proportional(15. * s),
        INK,
    );

    let light = (299 * r as u32 + 587 * g as u32 + 114 * b as u32) / 1000;
    let level = if light < 85 {
        "くらい"
    } else if light < 170 {
        "なか"
    } else {
        "あかるい"
    };
    p.text(sample.center() + vec2(12., 10.) * s, Align2::CENTER_CENTER, format!("{level} ・ ひろう"), FontId::proportional((12. * s).max(10.)), INK);
    let mut action = None;
    if !kit.mixing() && state_hit(ui, sample, "draw.picker", "いろをひろう", true, None).clicked() {
        action = Some(Action::Picker);
    }
    let mix = layout.mix();
    if kit.mixing() {
        p.text(mix.center(), Align2::CENTER_CENTER, "いろを えらぼう", FontId::proportional(15. * s), INK);
    } else {
        if control(ui, mix, "draw.mix", "まぜまぜ", WHITE, None, s) {
            action = Some(Action::Mix(Command::Start));
        }
        mix_icon(p, mix.center() - vec2(45., 0.) * s, s);
        p.text(mix.center() + vec2(13., 0.) * s, Align2::CENTER_CENTER, "まぜまぜ", FontId::proportional(16. * s), INK);
    }
    for (i, [r, g, b]) in COLORS.into_iter().enumerate() {
        let rect = layout.color(i);
        let center = rect.center();
        let selected = if kit.mixing() { kit.mixer.picks().contains(&Some(i)) } else { kit.mixed.is_none() && i == kit.shade && kit.pen != Pen::Eraser };
        let response = state_hit(ui, rect, &format!("color.{r:02x}{g:02x}{b:02x}"), NAMES[i], true, Some(selected));
        if response.clicked() {
            action = Some(if kit.mixing() { Action::Mix(Command::Pick(i)) } else { Action::Color(i) });
        }
        if response.is_pointer_button_down_on() {
            magnify(ui, rect, NAMES[i]);
        } else if response.hovered() {
            response.clone().on_hover_ui(|ui| {
                ui.label(egui::RichText::new(NAMES[i]).size(19.));
            });
        }
        let radius = if response.hovered() { 16.5 } else { 15.5 };
        p.circle(center, radius * s, Color32::from_rgb(r, g, b), edge);
        if selected {
            p.circle_stroke(center, 18.5 * s, Stroke::new(2.5 * s, INK));
            let mark = vec![center + vec2(-7., 0.) * s, center + vec2(-2., 5.) * s, center + vec2(8., -6.) * s];
            let fg = check_color(i);
            p.add(Shape::line(mark.clone(), Stroke::new(5. * s, if fg == INK { WHITE } else { INK })));
            p.add(Shape::line(mark, Stroke::new(3. * s, fg)));
        }
    }
    action
}

fn mixing(ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    let p = ui.painter();
    let s = layout.scale;
    let c = layout.paper.center();
    let at = |x, y| c + vec2(x, y) * s;
    let picks = kit.mixer.picks();
    let result = kit.mixer.preview();
    let message = match picks {
        [None, _] => "いろを ふたつ えらんでね",
        [Some(_), None] => "もう ひとつ えらんでね",
        _ => "この いろに する？",
    };
    let text = |x, y, size, label: &str| {
        p.text(at(x, y), Align2::CENTER_CENTER, label, FontId::proportional(size * s), INK);
    };
    p.rect_filled(Rect::from_center_size(c, vec2(620., 460.) * s), (32. * s) as u8, WHITE);
    text(0., -154., 32., message);
    let swatch = |x, radius, color: Option<[u8; 3]>, label: &str| {
        let fill = color.map_or(PANEL, |[r, g, b]| Color32::from_rgb(r, g, b));
        p.circle(at(x, -32.), radius * s, fill, Stroke::new(2. * s, INK));
        if color.is_none() {
            text(x, -32., 30., "？");
        }
        text(x, 56., 18., label);
    };
    for (i, pick) in picks.into_iter().enumerate() {
        swatch(-198. + 183. * i as f32, 55., pick.map(|i| COLORS[i]), pick.map_or("", |i| NAMES[i]));
    }
    text(-106., -32., 36., "＋");
    text(80., -32., 36., "＝");
    swatch(190., 70., result, "まぜたいろ");
    let cancel = layout.mix_choice(false);
    let accept = layout.mix_choice(true);
    let stop = control(ui, cancel, "mix.cancel", "やめる", PANEL, None, s);
    text(-110., 140., 24., "やめる");
    let apply = if result.is_some() {
        let clicked = control(ui, accept, "mix.accept", "つかう", SELECTED, None, s);
        text(110., 140., 24., "つかう");
        clicked
    } else {
        false
    };
    let selected = palette(ui, kit, layout);
    if stop {
        Some(Action::Mix(Command::Cancel))
    } else if apply {
        Some(Action::Mix(Command::Accept))
    } else {
        selected
    }
}

pub(super) fn show(app: &PhotocraftApp, ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    if kit.mixing() {
        return mixing(ui, kit, layout);
    }
    let top = header(app, ui, kit, layout);
    if kit.focused {
        return top;
    }
    top.or(tools(ui, kit, layout)).or(palette(ui, kit, layout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput};

    #[test]
    fn all_drawing_controls_are_one_click_away() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let state = app.tokapen.take().unwrap();
        app.run("file.new", serde_json::json!({"width":64,"height":64})).unwrap();
        for _ in 0..2 {
            app.run("layer.new.layer", serde_json::json!({})).unwrap();
        }
        assert!(app.session.undo());
        let ctx = app.ctx().clone();
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
        let layout = Layout::new(bounds);
        let click = |pos, kit: &Kit| {
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
            let mut selected = None;
            for event in [Event::PointerMoved(pos), button(true), button(false)] {
                let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
                ctx.run_ui(input, |ui| {
                    if let Some(action) = show(&app, ui, kit, &layout) {
                        selected = Some(action);
                    }
                })
                .textures_delta
                .clear();
            }
            selected
        };
        assert!(matches!(click(layout.home().center(), &state.kit), Some(Action::Home)));
        assert!(matches!(click(layout.export().center(), &state.kit), Some(Action::Export)));
        assert!(matches!(click(layout.magic().center(), &state.kit), Some(Action::Magic)));
        assert!(matches!(click(layout.header(0).center(), &state.kit), Some(Action::Gallery)));
        assert!(matches!(click(layout.header(1).center(), &state.kit), Some(Action::Undo)));
        assert!(matches!(click(layout.header(2).center(), &state.kit), Some(Action::Redo)));
        assert!(matches!(click(layout.header(3).center(), &state.kit), Some(Action::Print)));
        assert!(matches!(click(layout.clear().center(), &state.kit), Some(Action::ConfirmErase)));
        assert!(matches!(click(layout.focus().center(), &state.kit), Some(Action::Focus)));
        assert!(matches!(click(layout.replay().center(), &state.kit), Some(Action::Replay)));
        assert!(matches!(click(layout.mix().center(), &state.kit), Some(Action::Mix(Command::Start))));
        let mut mixing = Kit::default();
        mixing.mix(Command::Start);
        assert!(click(layout.replay().center(), &mixing).is_none());
        assert!(click(layout.clear().center(), &mixing).is_none());
        assert!(matches!(click(layout.color(55).center(), &mixing), Some(Action::Mix(Command::Pick(55)))));
        assert!(click(layout.mix_choice(true).center(), &mixing).is_none());
        assert!(matches!(click(layout.mix_choice(false).center(), &mixing), Some(Action::Mix(Command::Cancel))));
        mixing.mix(Command::Pick(0));
        mixing.mix(Command::Pick(55));
        assert!(matches!(click(layout.mix_choice(true).center(), &mixing), Some(Action::Mix(Command::Accept))));
        let mut focused = Kit::default();
        focused.focused = true;
        assert!(matches!(click(layout.focus().center(), &focused), Some(Action::Focus)));
        assert!(click(layout.tool(0).center(), &focused).is_none());
        assert!(click(layout.color(55).center(), &focused).is_none());
        assert!(click(layout.clear().center(), &focused).is_none());
        assert_eq!(TOOLS.len(), 15);
        assert_eq!(COLORS.len(), 56);
        for (slot, expected) in TOOLS.into_iter().enumerate() {
            assert!(matches!(click(layout.tool(slot).center(), &state.kit), Some(Action::Tool(pen)) if pen == expected));
        }
        for i in 0..56 {
            assert!(matches!(click(layout.color(i).center(), &state.kit), Some(Action::Color(index)) if index == i), "color {i}");
        }
        for i in 0..3 {
            assert!(matches!(click(layout.width(i).center(), &state.kit), Some(Action::Width(index)) if index == i));
        }
    }
}
