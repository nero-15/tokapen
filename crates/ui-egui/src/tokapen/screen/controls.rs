use super::super::model::{Kit, Pen, TOOLS};
use super::{
    Action, COLORS, INK, NAMES, PANEL, SELECTED, SUN, WHITE, check_color, hit,
    icons::{clear_icon, focus_icon, glyph, tool_icon},
    layout::Layout,
};
use crate::PhotocraftApp;
use egui::{Align2, Color32, FontId, Rect, Shape, Stroke, StrokeKind, Ui, vec2};

/// Keep the whole control clickable, including the gap around its painted face.
fn control(ui: &Ui, r: Rect, label: &str, fill: Color32, selected: bool, s: f32) -> bool {
    let response = hit(ui, r, label);
    let face = if response.is_pointer_button_down_on() { SELECTED } else { fill };
    let outline = if selected {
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
        if control(ui, r, label, fill, false, s) && enabled {
            action = Some(command);
        }
        let mut p = ui.painter().clone();
        if !enabled {
            p.set_opacity(0.53);
        }
        glyph(&p, r.center() - vec2(33., 0.) * s, 0.55 * s, i);
        p.text(r.center() + vec2(14., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(15. * s), INK);
    }
    for (i, label) in ["ほそい", "ふつう", "ふとい"].into_iter().enumerate() {
        let r = layout.width(i);
        if control(ui, r, label, WHITE, i == kit.width(), s) {
            action = Some(Action::Width(i));
        }
        ui.painter().circle_filled(r.center() - vec2(20., 0.) * s, [2.5, 5., 8.5][i] * s, INK);
        ui.painter().text(r.center() + vec2(11., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(12. * s), INK);
    }
    let r = layout.focus();
    let label = if kit.focused { "もどる" } else { "ひろく" };
    if control(ui, r, label, WHITE, kit.focused, s) {
        action = Some(Action::Focus);
    }
    focus_icon(ui.painter(), r.center() - vec2(29., 0.) * s, s, kit.focused);
    ui.painter().text(r.center() + vec2(14., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(15. * s), INK);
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
        if control(ui, r, name, WHITE, kit.pen == pen, s) {
            action = Some(Action::Tool(pen));
        }
        tool_icon(ui.painter(), r.center() - vec2(0., 10.) * s, 0.54 * s, pen);
        let font = if name.chars().count() > 4 { 10. } else { 12. };
        ui.painter().text(r.center() + vec2(0., 19.) * s, Align2::CENTER_CENTER, name, FontId::proportional(font * s), INK);
    }
    let clear = layout.clear();
    if control(ui, clear, "ぜんぶけす", WHITE, false, s) {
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
    let [r, g, b] = COLORS[kit.shade];
    let edge = Stroke::new(s, INK.gamma_multiply(0.42));
    p.rect_filled(sample, (10. * s) as u8, WHITE);
    p.circle(sample.center() - vec2(55., 0.) * s, 14. * s, Color32::from_rgb(r, g, b), edge);
    p.text(sample.center() + vec2(15., 0.) * s, Align2::CENTER_CENTER, NAMES[kit.shade], FontId::proportional(15. * s), INK);

    let mut action = None;
    for (i, [r, g, b]) in COLORS.into_iter().enumerate() {
        let rect = layout.color(i);
        let center = rect.center();
        let response = hit(ui, rect, NAMES[i]);
        if response.clicked() {
            action = Some(Action::Color(i));
        }
        let radius = if response.hovered() { 16.5 } else { 15.5 };
        p.circle(center, radius * s, Color32::from_rgb(r, g, b), edge);
        if i == kit.shade && kit.pen != Pen::Eraser {
            p.circle_stroke(center, 18.5 * s, Stroke::new(2.5 * s, INK));
            p.add(Shape::line(vec![center + vec2(-7., 0.) * s, center + vec2(-2., 5.) * s, center + vec2(8., -6.) * s], Stroke::new(3. * s, check_color(i))));
        }
    }
    action
}

pub(super) fn show(app: &PhotocraftApp, ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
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
        assert!(matches!(click(layout.header(0).center(), &state.kit), Some(Action::Gallery)));
        assert!(matches!(click(layout.header(1).center(), &state.kit), Some(Action::Undo)));
        assert!(matches!(click(layout.header(2).center(), &state.kit), Some(Action::Redo)));
        assert!(matches!(click(layout.header(3).center(), &state.kit), Some(Action::Print)));
        assert!(matches!(click(layout.clear().center(), &state.kit), Some(Action::ConfirmErase)));
        assert!(matches!(click(layout.focus().center(), &state.kit), Some(Action::Focus)));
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
