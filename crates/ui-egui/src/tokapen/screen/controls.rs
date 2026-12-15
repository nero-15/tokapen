use super::super::model::{Kit, Pen};
use super::{
    Action, COLORS, INK, NAMES, PANEL, SELECTED, SUN, WHITE, button, check_color, hit,
    icons::{glyph, tool_icon},
    layout::Layout,
    tile,
};
use crate::PhotocraftApp;
use egui::{Align2, Color32, FontId, Shape, Stroke, Ui, vec2};

pub(super) fn show(app: &PhotocraftApp, ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    let s = layout.scale;
    let mut action = None;
    for (i, (label, command)) in
        [("さくひん", Action::Gallery), ("もどす", Action::Undo), ("すすむ", Action::Redo), ("ぷりんと", Action::Print)].into_iter().enumerate()
    {
        let rect = layout.header(i);
        let enabled = app.session.active().is_some_and(|d| match command {
            Action::Undo => d.history.can_undo(),
            Action::Redo => d.history.can_redo(),
            _ => true,
        });
        let response = tile(
            ui,
            rect,
            label,
            if matches!(command, Action::Print) {
                SUN
            } else if enabled {
                WHITE
            } else {
                PANEL
            },
            false,
        );
        let c = rect.center();
        let mut p = ui.painter().clone();
        if !enabled {
            p.set_opacity(0.53);
        }
        glyph(&p, c - vec2(50., 0.) * s, s, i);
        p.text(c + vec2(25., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(23. * s), INK);
        if enabled && response.clicked() {
            action = Some(command);
        }
    }
    let names = ["ぺん", "くれよん", "ふで", "けしごむ", "ばけつ"];
    for (i, pen) in [Pen::Ink, Pen::Chalk, Pen::Soft, Pen::Eraser, Pen::Bucket].into_iter().enumerate() {
        let active = kit.pen == pen;
        let rect = layout.tool(i, active);
        if tile(ui, rect, names[i], if active { SELECTED } else { WHITE }, active).clicked() {
            action = Some(Action::Tool(pen));
        }
        tool_icon(ui.painter(), rect.center() - vec2(0., 14.) * s, s, pen);
        ui.painter().text(rect.center() + vec2(0., 26.) * s, Align2::CENTER_CENTER, names[i], FontId::proportional(20. * s), INK);
    }
    let clear = layout.clear();
    if button(ui, clear, "ぜんぶけす", WHITE, false).clicked() {
        action = Some(Action::ConfirmErase);
    }
    for (i, [a, b, c]) in COLORS.into_iter().enumerate() {
        let rect = layout.color(i);
        let center = rect.center();
        let response = hit(ui, rect, NAMES[i]);
        if response.clicked() {
            action = Some(Action::Color(i));
        }
        let radius = if response.hovered() { 31. } else { 28. };
        let p = ui.painter();
        p.circle(center, radius * s, Color32::from_rgb(a, b, c), Stroke::new(1.5 * s, INK));
        if i == kit.shade && kit.pen != Pen::Eraser {
            p.circle_stroke(center, 35. * s, Stroke::new(3. * s, INK));
            let check = check_color(i);
            p.add(Shape::line(vec![center + vec2(-11., 0.) * s, center + vec2(-3., 9.) * s, center + vec2(13., -10.) * s], Stroke::new(5. * s, check)));
        }
    }
    for (i, label) in ["ほそい", "ふつう", "ふとい"].into_iter().enumerate() {
        let rect = layout.width(i);
        let center = rect.center();
        let selected = i == kit.width();
        if tile(ui, rect, label, if selected { SELECTED } else { WHITE }, selected).clicked() {
            action = Some(Action::Width(i));
        }
        ui.painter().circle_filled(center, [4., 9., 15.][i] * s, INK);
    }

    action
}
