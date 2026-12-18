use super::{Density, Entry, Layout, Shelf, Sort};
use egui::{Pos2, Rect, vec2};

fn entry(i: usize) -> Entry {
    Entry { dir: i.to_string().into(), preview: None, tried: true, modified_ms: None, star: i % 2 == 1, title: format!("絵 {i:03}"), created_ms: i as i64 }
}
#[test]
fn densities_fit_without_overlap() {
    for (w, h) in [(1366., 768.), (960., 540.), (720., 432.), (500., 800.)] {
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        for (d, count) in [(Density::Small, 60), (Density::Medium, 32), (Density::Large, 18), (Density::List, 7)] {
            let l = Layout::new(bounds, d);
            if w == 1366. {
                assert_eq!(l.count(), count);
            }
            for i in 0..l.count() {
                let card = l.card(i);
                assert!(bounds.contains_rect(card) && card.is_positive());
                assert!(card.top() > l.row(62., 0, 8).bottom());
                for j in 0..i {
                    assert!(!l.card(j).intersects(card));
                }
            }
        }
    }
}
#[test]
fn stable_selection_and_page_follow_the_work_not_the_slot() {
    let entries: Vec<_> = (1..=100).map(entry).collect();
    let mut shelf = Shelf { anchor: Some("83".into()), selecting: true, ..Default::default() };
    assert_eq!(shelf.page(&entries, &shelf.order(&entries), 32), 2);
    for i in [5, 70, 83, 5] {
        shelf.toggle(&entry(i).dir);
    }
    shelf.sort = Sort::Created;
    shelf.stars = true;
    let order = shelf.order(&entries);
    assert_eq!(order.len(), 50);
    assert_eq!(order[0], 98);
    assert_eq!(shelf.page(&entries, &order, 32), 0);
    assert_eq!(shelf.selected, vec![entry(70).dir, entry(83).dir]);
    shelf.sort = Sort::Title;
    assert_eq!(shelf.order(&entries)[0], 0);
    assert!(shelf.cancel());
    assert!(shelf.selected.is_empty());
}
#[test]
fn next_page_opens_the_thirty_third_drawing() {
    use super::{Action, Store, show};
    use egui::{Event, PointerButton, RawInput, pos2};
    let ctx = egui::Context::default();
    let mut store = Store::default();
    store.entries = (1..=33).map(entry).collect();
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
    assert!(click(pos2(790., 735.)).is_none());
    assert_eq!(click(Layout::new(area, Density::Medium).card(0).center()), Some("33".into()));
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

#[test]
fn thousand_works_reach_last_page_with_bounded_previews() {
    let ctx = egui::Context::default();
    let mut store = super::Store::default();
    let area = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
    for n in [0, 1, 7, 31, 32, 33, 60, 61, 1000] {
        store.entries = (1..=n).map(|i| Entry { tried: false, ..entry(i) }).collect();
        store.shelf.anchor = Some(entry(n).dir);
        ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| {
            super::show(ui, &mut store, &mut super::Mode::Browse, false);
        })
        .textures_delta
        .clear();
        assert_eq!(store.page, n.saturating_sub(1) / 32);
        assert!(store.entries.iter().filter(|e| e.tried).count() <= 48);
        assert!(store.entries.last().is_none_or(|e| e.tried));
    }
}
#[test]
fn selection_survives_hidden_favorites_and_requires_confirmation() {
    use super::{Action, Mode, Store, show};
    use egui::{Event, PointerButton};
    let ctx = egui::Context::default();
    let mut store = Store::default();
    store.entries = (1..=5).map(entry).collect();
    store.shelf.selecting = true;
    for i in [4, 1, 2] {
        store.shelf.toggle(&entry(i).dir);
    }
    store.shelf.stars = true;
    let area = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
    let point = Layout::new(area, Density::Medium).row(9., 4, 6).center();
    let mut frame = |events| {
        let mut action = None;
        let input = egui::RawInput { screen_rect: Some(area), events, ..Default::default() };
        ctx.run_ui(input, |ui| action = show(ui, &mut store, &mut Mode::Browse, false)).textures_delta.clear();
        action
    };
    frame(vec![Event::PointerMoved(point)]);
    let mut click = || {
        let event = |pressed| Event::PointerButton { pos: point, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(vec![event(true)]);
        frame(vec![event(false)])
    };
    assert!(click().is_none());
    let Some(Action::Batch(paths)) = click() else { panic!("selection not confirmed") };
    assert_eq!(paths, vec![entry(4).dir, entry(1).dir, entry(2).dir]);
}
