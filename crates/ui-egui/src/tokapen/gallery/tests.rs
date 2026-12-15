use super::{Layout, PAGE};
use egui::{Pos2, Rect, vec2};

#[test]
fn pages_keep_new_paper_and_all_seven_drawings_above_navigation() {
    for (w, h) in [(1366., 768.), (960., 540.), (720., 432.), (500., 800.)] {
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        let layout = Layout::new(bounds);
        for i in 0..=PAGE {
            let card = layout.paper(i);
            assert!(bounds.contains_rect(card));
            assert!(card.bottom() + 26. * layout.scale < layout.footer());
            assert!(card.top() > layout.header());
            for j in 0..i {
                assert!(!layout.paper(j).intersects(card));
            }
        }
    }
}

#[test]
fn more_than_seven_entries_get_another_page() {
    assert_eq!(super::pages(0), 1);
    assert_eq!(super::pages(7), 1);
    assert_eq!(super::pages(8), 2);
    assert_eq!(super::pages(14), 2);
    assert_eq!(super::pages(15), 3);
}

#[test]
fn short_press_cannot_open_adult_gate_and_holding_for_two_seconds_can() {
    use super::{Action, Store, show};
    use egui::{Event, PointerButton, RawInput, pos2};
    let ctx = egui::Context::default();
    let mut store = Store::default();
    let pos = pos2(1294., 720.);
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let mut frame = |time, events| {
        let mut opened = false;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.))), time: Some(time), events, ..Default::default() };
        ctx.run_ui(input, |ui| opened |= matches!(show(ui, &mut store), Some(Action::Adult))).textures_delta.clear();
        opened
    };
    assert!(!frame(0., vec![Event::PointerMoved(pos)]));
    assert!(!frame(0.1, vec![button(true)]));
    assert!(!frame(0.5, vec![button(false)]));
    assert!(!frame(1., vec![button(true)]));
    assert!(!frame(2.9, vec![]));
    assert!(frame(3.1, vec![]));
}

#[test]
fn page_arrow_opens_eighth_drawing_in_second_slot() {
    use super::{Action, Entry, Store, show};
    use egui::{Event, PointerButton, RawInput, pos2};
    let ctx = egui::Context::default();
    let mut store = Store::default();
    store.entries = (1..=8).map(|i| Entry { dir: i.to_string().into(), preview: None, tried: true, modified_ms: None }).collect();
    let area = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
    let mut frame = |events| {
        let mut chosen = None;
        let input = RawInput { screen_rect: Some(area), events, ..Default::default() };
        ctx.run_ui(input, |ui| {
            if let Some(Action::Open(path)) = show(ui, &mut store) {
                chosen = Some(path);
            }
        })
        .textures_delta
        .clear();
        chosen
    };
    let mut click = |pos| {
        let event = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(vec![Event::PointerMoved(pos)]);
        frame(vec![event(true)]);
        frame(vec![event(false)])
    };
    assert!(click(pos2(802., 720.)).is_none());
    assert_eq!(click(Layout::new(area).paper(1).center()), Some("8".into()));
}

#[test]
fn a_release_and_repress_in_one_frame_restarts_the_gate_timer() {
    use super::{Action, Store, show};
    use egui::{Event, PointerButton, RawInput, pos2};
    let ctx = egui::Context::default();
    let mut store = Store::default();
    let pos = pos2(1294., 720.);
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let mut frame = |time, events| {
        let mut opened = false;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.))), time: Some(time), events, ..Default::default() };
        ctx.run_ui(input, |ui| opened |= matches!(show(ui, &mut store), Some(Action::Adult))).textures_delta.clear();
        opened
    };
    assert!(!frame(0., vec![Event::PointerMoved(pos)]));
    assert!(!frame(0.1, vec![button(true)]));
    assert!(!frame(1.9, vec![button(false), button(true)]));
    assert!(!frame(2.2, vec![]));
    assert!(frame(4., vec![]));
}
