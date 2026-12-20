use super::{Alphabet, Item};

#[test]
fn ordered_single_character_sets_only() {
    assert_eq!(Alphabet::Latin.chars(), "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz");
    assert_eq!(Alphabet::Digits.chars(), "0123456789");
    for alphabet in Alphabet::ALL {
        let mut seen = std::collections::HashSet::new();
        assert!(alphabet.chars().chars().all(|ch| seen.insert(ch)));
    }
    assert!("2100GT-Rありがとう！ペンギンきゃっ★。！？、・＋＝♡♪".chars().all(Alphabet::accepts));
    assert!(!"漢字 \n".chars().any(Alphabet::accepts));
}

use crate::PhotocraftApp;
use crate::tokapen::{
    filter,
    model::{Pen, PenGroup},
    render,
    screen::{Action, Layout},
    store::Store,
};
use egui::{Event, PointerButton, Pos2, RawInput, Rect, vec2};
use serde_json::json;

// Use the same input filter, header, shelf and canvas as the child window.
fn frame(app: &mut PhotocraftApp, bounds: Rect, event: Event) {
    let mut input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
    assert!(filter(app, &mut input));
    app.ctx().clone().run_ui(input, |ui| assert!(render(app, ui))).textures_delta.clear();
    let state = app.tokapen.as_ref().unwrap();
    assert!(state.error.is_none(), "{:?}", state.error);
    assert!(!state.kit.magic_open);
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
}

fn tap(app: &mut PhotocraftApp, bounds: Rect, pos: Pos2) {
    for event in [Event::PointerMoved(pos), press(pos, true), press(pos, false)] {
        frame(app, bounds, event);
    }
}

fn sheet(root: &std::path::Path) -> Box<PhotocraftApp> {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    crate::theme::install_fonts(app.ctx());
    let mut state = app.tokapen.take().unwrap();
    state.store = Store::at(root.join("art"));
    state.studio = Default::default();
    app.run("file.new", json!({"width":400,"height":300,"background":"white"})).unwrap();
    app.run("layer.new.layer", json!({"name":"おえかき"})).unwrap();
    app.session.active_mut().unwrap().history.clear();
    state.resume(&mut app).unwrap();
    app.tokapen = Some(state);
    app
}

fn ink(app: &PhotocraftApp) -> Vec<f32> {
    let st = app.session.active().unwrap();
    st.doc.layer(st.active_layer.unwrap()).unwrap().surface().unwrap().read_region(photocraft_doc::Rect::from_size(st.doc.size))
}

#[test]
fn child_can_choose_digits_scroll_stamp_2100_and_erase_without_a_keyboard() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = sheet(dir.path());
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
    let l = Layout::new(bounds).letters(true);
    let click = |app: &mut PhotocraftApp, r: Rect| tap(app, bounds, r.center());
    click(&mut app, Layout::new(bounds).tool(3));
    assert_eq!(app.tokapen.as_ref().unwrap().kit.pen, Pen::Eraser);
    click(&mut app, l.category(5));
    assert_eq!(app.tokapen.as_ref().unwrap().kit.letter, Some('あ'));
    assert_eq!(app.tokapen.as_ref().unwrap().studio.category, PenGroup::Letters);
    click(&mut app, l.alphabet(3));
    click(&mut app, l.tool(2));
    click(&mut app, l.width(2));
    click(&mut app, l.color(13));
    {
        let kit = &app.tokapen.as_ref().unwrap().kit;
        assert_eq!((kit.letter, kit.width(), kit.shade), (Some('2'), 2, 13));
    }
    // Move a card onto the canvas and scroll to the end without committing a stamp.
    click(&mut app, l.alphabet(0));
    let from = l.tool(8).center();
    let to = l.paper.center();
    for event in [Event::PointerMoved(from), press(from, true), Event::PointerMoved(to), press(to, false)] {
        frame(&mut app, bounds, event);
    }
    tap(&mut app, bounds, l.track().center_bottom() - vec2(0., 2.));
    click(&mut app, l.tool(0));
    assert_ne!(app.tokapen.as_ref().unwrap().kit.letter, Some('あ'));
    click(&mut app, l.alphabet(3));
    assert!(!app.session.active().unwrap().history.can_undo());
    let blank = ink(&app);
    let mut frames = vec![blank.clone()];
    for (i, n) in [2, 1, 0, 0].into_iter().enumerate() {
        if i != 3 {
            click(&mut app, l.tool(n));
        }
        assert_eq!(app.tokapen.as_ref().unwrap().kit.letter, Some((b'0' + n as u8) as char));
        tap(&mut app, bounds, l.paper.center() + vec2((i as f32 - 1.5) * 108., 0.));
        let after = ink(&app);
        assert!(frames.last().unwrap() != &after);
        frames.push(after);
    }
    click(&mut app, l.header(1));
    assert!(ink(&app) == frames[3]);
    click(&mut app, l.header(2));
    assert!(ink(&app) == frames[4]);
    let brush = Layout::new(bounds);
    click(&mut app, brush.category(1));
    click(&mut app, brush.tool(3));
    let kit = &app.tokapen.as_ref().unwrap().kit;
    assert_eq!((kit.pen, kit.letter), (Pen::Eraser, None));
    let (rect, _, zoom) = app.tokapen.as_ref().unwrap().paper_transform(l.paper, l.scale, 400., 300.);
    let i = frames[4].chunks_exact(4).position(|p| p[3] > 0.5).unwrap();
    tap(&mut app, bounds, rect.min + vec2((i % 400) as f32 + 0.5, (i / 400) as f32 + 0.5) * zoom);
    assert!(ink(&app)[i * 4 + 3] < frames[4][i * 4 + 3]);
    click(&mut app, brush.category(3));
    click(&mut app, brush.tool(1));
    assert_eq!(app.tokapen.as_ref().unwrap().kit.letter, Some('0'));
    assert_eq!(app.tokapen.as_ref().unwrap().kit.width(), 2);
}

#[test]
fn stamp_size_is_independent_and_stencils_cannot_leak_across_tools() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = sheet(dir.path());
    let mut state = app.tokapen.take().unwrap();
    let ctx = app.ctx().clone();
    for action in [Action::Tool(Pen::Round), Action::Letter('G'), Action::Width(2), Action::Letter('漢')] {
        state.dispatch(&mut app, &ctx, action).unwrap();
    }
    assert_eq!((state.kit.letter, state.kit.studio.stencil), (Some('G'), None));
    state.dispatch(&mut app, &ctx, Action::Tool(Pen::Leaf)).unwrap();
    assert_eq!(state.kit.letter, None);
    assert_eq!(state.kit.studio.stencil, Some(Pen::Leaf));
    state.dispatch(&mut app, &ctx, Action::Tool(Pen::Ink)).unwrap();
    assert_eq!(state.kit.width(), 1);
    state.dispatch(&mut app, &ctx, Action::Letter('R')).unwrap();
    assert_eq!(state.kit.width(), 2);
    state.dispatch(&mut app, &ctx, Action::Tool(Pen::Eraser)).unwrap();
    state.dispatch(&mut app, &ctx, Action::Color(10)).unwrap();
    assert_eq!((state.kit.letter, state.kit.width()), (Some('R'), 2));
    state.set_pen_group(PenGroup::Recent);
    assert_eq!(state.studio.shelf_items(&state.kit)[1], Item::Letter('R'));
    assert!(!app.session.active().unwrap().history.can_undo());
}

#[test]
fn eraser_end_never_stamps_and_tip_returns_to_the_selected_letter() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = sheet(dir.path());
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
    let l = Layout::new(bounds).letters(true);
    tap(&mut app, bounds, l.category(5).center());
    tap(&mut app, bounds, l.alphabet(3).center());
    let blank = ink(&app);
    for eraser in [true, false] {
        app.stylus.feed.set(Some(crate::stylus::PenSample { eraser, ..Default::default() }));
        tap(&mut app, bounds, l.paper.center());
        assert_eq!(blank == ink(&app), eraser);
    }
    assert_eq!(app.tokapen.as_ref().unwrap().kit.letter, Some('0'));
}
