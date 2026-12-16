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
            if let Some(Action::Open(path)) = show(ui, &mut store, &mut super::Mode::Browse, false) {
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

const GATE: Pos2 = egui::pos2(1294., 720.);
const OUTSIDE: Pos2 = egui::pos2(1100., 720.);

fn gate_button(pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos: GATE, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
}

fn gallery_gate() -> impl FnMut(f64, bool, Vec<egui::Event>) -> bool {
    use super::{Action, Store, show};
    let ctx = egui::Context::default();
    let mut store = Store::default();
    move |time, focused, events| {
        let mut opened = false;
        let input =
            egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.))), time: Some(time), focused, events, ..Default::default() };
        ctx.run_ui(input, |ui| opened |= matches!(show(ui, &mut store, &mut super::Mode::Browse, false), Some(Action::Adult))).textures_delta.clear();
        opened
    }
}

#[test]
fn short_press_cannot_open_adult_gate_and_holding_for_two_seconds_can() {
    let mut frame = gallery_gate();
    assert!(!frame(0., true, vec![egui::Event::PointerMoved(GATE)]));
    assert!(!frame(0.1, true, vec![gate_button(true)]));
    assert!(!frame(0.5, true, vec![gate_button(false)]));
    assert!(!frame(1., true, vec![gate_button(true)]));
    assert!(!frame(2.9, true, vec![]));
    assert!(frame(3.1, true, vec![]));
    assert!(!frame(3.2, true, vec![gate_button(false)]));
}

#[test]
fn a_release_and_repress_in_one_frame_restarts_the_gate_timer() {
    let mut frame = gallery_gate();
    assert!(!frame(0., true, vec![egui::Event::PointerMoved(GATE)]));
    assert!(!frame(0.1, true, vec![gate_button(true)]));
    assert!(!frame(1.9, true, vec![gate_button(false), gate_button(true)]));
    assert!(!frame(2.2, true, vec![]));
    assert!(frame(4., true, vec![]));
}

#[test]
fn no_hover_or_intermediate_repaint_is_required_for_a_long_press() {
    let mut frame = gallery_gate();
    assert!(!frame(0., true, vec![gate_button(true)]));
    assert!(frame(2., true, vec![gate_button(false), egui::Event::PointerGone]));
    assert!(!frame(2.1, true, vec![]));
}

#[test]
fn leaving_even_within_one_frame_or_losing_focus_cancels_the_hold_until_a_new_press() {
    use egui::Event::*;
    for (focused, events) in [
        (true, vec![PointerMoved(OUTSIDE), PointerMoved(GATE)]),
        (true, vec![PointerGone, PointerMoved(GATE)]),
        (false, vec![]),
        (true, vec![WindowFocused(false), WindowFocused(true)]),
    ] {
        let mut frame = gallery_gate();
        assert!(!frame(0., true, vec![PointerMoved(GATE)]));
        assert!(!frame(0.1, true, vec![gate_button(true)]));
        assert!(!frame(1., focused, events));
        assert!(!frame(3.5, true, vec![PointerMoved(GATE)]));
        assert!(!frame(6., true, vec![gate_button(false)]));
        assert!(!frame(7., true, vec![gate_button(true)]));
        assert!(frame(9., true, vec![]));
    }
}

#[test]
fn dragging_into_the_button_or_releasing_outside_never_opens_the_gate() {
    let mut frame = gallery_gate();
    let button = |pressed| egui::Event::PointerButton { pos: OUTSIDE, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    assert!(!frame(0., true, vec![button(true), egui::Event::PointerMoved(GATE)]));
    assert!(!frame(3., true, vec![gate_button(false)]));
    assert!(!frame(4., true, vec![gate_button(true)]));
    assert!(!frame(7., true, vec![button(false)]));
}
