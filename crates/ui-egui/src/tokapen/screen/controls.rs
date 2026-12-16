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

/// Keep the whole control clickable, including the gap around its painted face.
fn control(ui: &Ui, r: Rect, label: &str, fill: Color32, selected: Option<bool>, s: f32) -> bool {
    let response = state_hit(ui, r, label, true, selected);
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
    for (r, label, action_id) in [(layout.home(), "トップ", Action::Home), (layout.export(), "かきだす", Action::Export)] {
        if control(ui, r, label, WHITE, None, s) {
            action = Some(action_id);
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(15. * s), INK);
    }
    let magic = layout.magic();
    if control(ui, magic, "まほう", Color32::from_rgb(238, 226, 253), Some(kit.pen.is_magic()), s) {
        action = Some(Action::Magic);
    }
    tool_icon(ui.painter(), magic.center() - vec2(22., 0.) * s, 0.28 * s, kit.magic_pen);
    ui.painter().text(magic.center() + vec2(10., 0.) * s, Align2::CENTER_CENTER, "まほう", FontId::proportional(13. * s), INK);
    for (i, (label, command)) in
        [("さくひん", Action::Gallery), ("もどす", Action::Undo), ("すすむ", Action::Redo), ("ぷりんと", Action::Print)].into_iter().enumerate()
    {
        let r = layout.header(i);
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
            state_hit(ui, r, label, false, None);
        } else if control(ui, r, label, fill, None, s) {
            action = Some(command);
        }
        let mut p = ui.painter().clone();
        if !enabled {
            p.set_opacity(0.53);
        }
        glyph(&p, r.center() - vec2(0.31 * r.width(), 0.), 0.46 * s, i);
        p.text(r.center() + vec2(11., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(13. * s), INK);
    }
    for (i, label) in ["ほそい", "ふつう", "ふとい"].into_iter().enumerate() {
        let r = layout.width(i);
        if control(ui, r, label, WHITE, Some(i == kit.width()), s) {
            action = Some(Action::Width(i));
        }
        ui.painter().circle_filled(r.center() - vec2(17., 0.) * s, [2.5, 4.5, 7.][i] * s, INK);
        ui.painter().text(r.center() + vec2(8., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(11. * s), INK);
    }
    let replay = layout.replay();
    if control(ui, replay, "もういっかい", WHITE, None, s) {
        action = Some(Action::Replay);
    }
    replay_icon(ui.painter(), replay.center() - vec2(43., 0.) * s, 0.8 * s);
    ui.painter().text(replay.center() + vec2(10., 0.) * s, Align2::CENTER_CENTER, "もういっかい", FontId::proportional(13. * s), INK);
    let r = layout.focus();
    let label = if kit.focused { "もどる" } else { "ひろく" };
    if control(ui, r, label, WHITE, Some(kit.focused), s) {
        action = Some(Action::Focus);
    }
    focus_icon(ui.painter(), r.center() - vec2(26., 0.) * s, 0.85 * s, kit.focused);
    ui.painter().text(r.center() + vec2(11., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(13. * s), INK);
    action
}

fn tools(ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    let s = layout.scale;
    let mut action = None;
    let names: [&str; TOOLS.len()] = [
        "ぺん",
        "くれよん",
        "ふで",
        "けしごむ",
        "ばけつ",
        "みずたま",
        "すぷれー",
        "まーかー",
        "にじ",
        "ほし",
        "かがみ",
        "はなび",
        "はな",
        "はーと",
        "かみふぶき",
    ];

    for (i, pen) in TOOLS.into_iter().enumerate() {
        let name = names[pen as usize];
        let r = layout.tool(i);
        if control(ui, r, name, WHITE, Some(kit.pen == pen), s) {
            action = Some(Action::Tool(pen));
        }
        tool_icon(ui.painter(), r.center() - vec2(0., 10.) * s, 0.54 * s, pen);
        let font = if name.chars().count() > 4 { 10. } else { 12. };
        ui.painter().text(r.center() + vec2(0., 19.) * s, Align2::CENTER_CENTER, name, FontId::proportional(font * s), INK);
    }
    let clear = layout.clear();
    if control(ui, clear, "ぜんぶけす", WHITE, None, s) {
        action = Some(Action::ConfirmErase);
    }
    clear_icon(ui.painter(), clear.center() - vec2(0., 10.) * s, s);
    ui.painter().text(clear.center() + vec2(0., 19.) * s, Align2::CENTER_CENTER, "ぜんぶけす", FontId::proportional(10. * s), INK);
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
        sample.center() + vec2(15., 0.) * s,
        Align2::CENTER_CENTER,
        if kit.mixed.is_some() { "まぜたいろ" } else { NAMES[kit.shade] },
        FontId::proportional(15. * s),
        INK,
    );

    let mut action = None;
    let mix = layout.mix();
    if kit.mixing() {
        p.text(mix.center(), Align2::CENTER_CENTER, "いろを えらぼう", FontId::proportional(15. * s), INK);
    } else {
        if control(ui, mix, "まぜまぜ", WHITE, None, s) {
            action = Some(Action::Mix(Command::Start));
        }
        mix_icon(p, mix.center() - vec2(45., 0.) * s, s);
        p.text(mix.center() + vec2(13., 0.) * s, Align2::CENTER_CENTER, "まぜまぜ", FontId::proportional(16. * s), INK);
    }
    for (i, [r, g, b]) in COLORS.into_iter().enumerate() {
        let rect = layout.color(i);
        let center = rect.center();
        let selected = if kit.mixing() { kit.mixer.picks().contains(&Some(i)) } else { kit.mixed.is_none() && i == kit.shade && kit.pen != Pen::Eraser };
        let response = state_hit(ui, rect, NAMES[i], true, Some(selected));
        if response.clicked() {
            action = Some(if kit.mixing() { Action::Mix(Command::Pick(i)) } else { Action::Color(i) });
        }
        let radius = if response.hovered() { 16.5 } else { 15.5 };
        p.circle(center, radius * s, Color32::from_rgb(r, g, b), edge);
        if selected {
            p.circle_stroke(center, 18.5 * s, Stroke::new(2.5 * s, INK));
            p.add(Shape::line(vec![center + vec2(-7., 0.) * s, center + vec2(-2., 5.) * s, center + vec2(8., -6.) * s], Stroke::new(3. * s, check_color(i))));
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
    let stop = control(ui, cancel, "やめる", PANEL, None, s);
    text(-110., 140., 24., "やめる");
    let apply = if result.is_some() {
        let clicked = control(ui, accept, "つかう", SELECTED, None, s);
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
