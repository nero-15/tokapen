//! The first sheet is always one click away. No document is opened by painting this screen.
use super::screen::{EDGE, INK, SELECTED, SUN};
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, vec2};

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};

    #[test]
    fn all_four_cards_fit_and_resume_never_opens_a_blank_paper() {
        for (w, h) in [(1366., 768.), (800., 600.), (500., 800.)] {
            let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let ctx = egui::Context::default();
            let (cards, scale) = layout(bounds);
            // Leave the top 12% free for fullscreen transition clipping.
            let title = title_bounds(bounds, scale);
            assert!(title.top() >= bounds.top() + 0.12 * h);
            assert!(title.bottom() < cards[0].top());
            for (i, rect) in cards.iter().enumerate() {
                assert!(bounds.contains_rect(*rect));
                assert!(cards[..i].iter().all(|r| !r.intersects(*rect)));
                let pos = rect.center();
                for can_resume in [false, true] {
                    let mut result = None;
                    let click = |pressed| Event::PointerButton { pos, pressed, button: PointerButton::Primary, modifiers: Default::default() };
                    for event in [Event::PointerMoved(pos), click(true), click(false)] {
                        let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
                        ctx.run_ui(input, |ui| {
                            result = show(ui, can_resume).or(result);
                        })
                        .textures_delta
                        .clear();
                    }
                    assert_eq!(result, if i == 1 && !can_resume { None } else { Some(ACTIONS[i].0) });
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    New,
    Resume,
    Album,
    Gallery,
}
const ACTIONS: [(Action, &str); 4] = [(Action::New, "かく"), (Action::Resume, "つづき"), (Action::Album, "しゃしん"), (Action::Gallery, "さくひん")];

fn layout(bounds: Rect) -> ([Rect; 4], f32) {
    let s = (bounds.width() / 850.).min(bounds.height() / 640.).min(1.35);
    let card = |x, y, w, h| Rect::from_center_size(bounds.center() + vec2(x, y) * s, vec2(w, h) * s);
    ([card(0., -36., 762., 244.), card(-260., 188., 242., 158.), card(0., 188., 242., 158.), card(260., 188., 242., 158.)], s)
}

fn title_bounds(bounds: Rect, s: f32) -> Rect {
    Rect::from_center_size(bounds.center() - vec2(0., 204.) * s, vec2(280., 68.) * s)
}

fn fish(p: &Painter, c: Pos2, s: f32) {
    let at = |x, y| c + vec2(x, y) * s;
    let line = Stroke::new(3.5 * s, INK);
    let sky = Color32::from_rgb(87, 197, 228);
    let coral = Color32::from_rgb(252, 135, 111);
    let fin = |points: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(points.iter().map(|&(x, y)| at(x, y)).collect(), coral, line));
    };
    fin(&[(-62., 0.), (-121., -42.), (-112., 40.)]);
    fin(&[(-38., -40.), (-10., -71.), (40., -41.)]);
    let outline = (0..48)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 48.;
            at(83. * a.cos(), 54. * a.sin())
        })
        .collect();
    p.add(Shape::convex_polygon(outline, sky, line));
    for x in [-43., -14., 15.] {
        for y in [-15., 13.] {
            p.add(Shape::line(
                (0..12)
                    .map(|i| {
                        let a = (i as f32 / 11. - 0.5) * 2.4;
                        at(x + 10. * a.cos(), y + 11. * a.sin())
                    })
                    .collect(),
                Stroke::new(5. * s, Color32::WHITE),
            ));
        }
    }
    fin(&[(-4., 38.), (-27., 69.), (30., 50.)]);
    p.circle(at(50., -10.), 12. * s, Color32::WHITE, line);
    p.circle_filled(at(54., -10.), 6. * s, INK);
    p.add(Shape::line(vec![at(54., 17.), at(61., 22.), at(70., 22.), at(77., 16.)], line));
    for (x, y, r) in [(106., -2., 6.), (124., -23., 10.), (109., -52., 14.)] {
        p.circle(at(x, y), r * s, SELECTED, Stroke::new(2. * s, EDGE));
    }
}

fn icon(p: &Painter, c: Pos2, s: f32, action: Action) {
    let at = |x, y| c + vec2(x, y) * s;
    let line = Stroke::new(3. * s, INK);
    let rect = |x, y, w, h, fill| {
        p.rect(Rect::from_center_size(at(x, y), vec2(w, h) * s), (6. * s) as u8, fill, line, StrokeKind::Middle);
    };
    match action {
        Action::New => fish(p, c, s),
        Action::Resume => {
            p.circle(at(0., 0.), 30. * s, SELECTED, line);
            p.add(Shape::line(vec![at(0., -17.), c, at(14., 8.)], Stroke::new(4. * s, INK)));
            p.circle_filled(c, 4. * s, INK);
        }
        Action::Album => {
            rect(0., -20., 32., 16., SUN);
            rect(0., 3., 72., 47., Color32::from_rgb(145, 221, 193));
            p.circle(at(0., 3.), 16. * s, Color32::WHITE, line);
            p.circle_filled(at(0., 3.), 9. * s, EDGE);
            p.circle_filled(at(22., -10.), 3. * s, INK);
        }
        Action::Gallery => {
            rect(-6., -5., 65., 48., SELECTED);
            rect(6., 5., 65., 48., Color32::WHITE);
            p.circle_filled(at(22., -6.), 7. * s, SUN);
            p.add(Shape::line(vec![at(-21., 20.), at(-4., -3.), at(9., 13.), at(16., 7.), at(32., 21.)], line));
        }
    }
}

pub(super) fn show(ui: &mut Ui, can_resume: bool) -> Option<Action> {
    let bounds = ui.max_rect();
    if !bounds.is_positive() {
        return None;
    }
    let (cards, s) = layout(bounds);
    let p = ui.painter();
    p.text(title_bounds(bounds, s).center(), Align2::CENTER_CENTER, "とかぺん", FontId::proportional(46. * s), INK);
    let mut chosen = None;
    for (r, (action, label)) in cards.into_iter().zip(ACTIONS) {
        let enabled = can_resume || action != Action::Resume;
        let id = match action {
            Action::New => "home.new",
            Action::Resume => "home.resume",
            Action::Album => "home.album",
            Action::Gallery => "home.gallery",
        };
        let response = ui.interact(r, ui.make_persistent_id(id), if enabled { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_author_id(id));
        let active = enabled && (response.hovered() || response.has_focus());
        let mut painter = p.clone();
        if !enabled {
            painter.set_opacity(0.48);
        }
        let fill = if response.is_pointer_button_down_on() { SELECTED } else { Color32::WHITE };
        painter.rect(r, (28. * s) as u8, fill, Stroke::new(if active { 4. * s } else { 1.6 * s }, if active { INK } else { EDGE }), StrokeKind::Inside);
        let main = action == Action::New;
        let text_center = if main { r.center() + vec2(158., 0.) * s } else { r.center() + vec2(0., 43.) * s };
        if main {
            painter.rect_filled(Rect::from_center_size(text_center, vec2(272., 112.) * s), (55. * s) as u8, SUN);
        }
        icon(&painter, r.center() + if main { vec2(-159., 0.) } else { vec2(0., -21.) } * s, s, action);
        painter.text(text_center, Align2::CENTER_CENTER, label, FontId::proportional(if main { 52. * s } else { 26. * s }), INK);
        if enabled && response.clicked() {
            chosen = Some(action);
        }
    }
    chosen
}
