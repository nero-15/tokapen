use super::*;
use crate::tokapen::store::Store;
use serde_json::json;
fn sheet() -> (Box<PhotocraftApp>, Box<State>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    state.store = Store::at(dir.path().join("art"));
    app.run("file.new", json!({"width":160,"height":100,"background":"white"})).unwrap();
    app.run("layer.new.layer", json!({"name":"おえかき"})).unwrap();
    state.resume(&mut app).unwrap();
    (app, state, dir)
}
#[test]
fn layers_preserve_outline_background_and_recent_colors() {
    let (mut app, mut state, _dir) = sheet();
    app.run("paint.stroke", json!({"points":[[14,14,1],[28,28,1]],"size":8})).unwrap();
    let line = app.session.active().unwrap().active_layer.unwrap();
    state.switch_layer(&mut app, true).unwrap();
    app.run("paint.stroke", json!({"points":[[17,17,1],[29,28,1]],"size":14,"color":"#ff0000"})).unwrap();
    state.clear_paper(&mut app).unwrap();
    let st = app.session.active().unwrap();
    assert_eq!(st.doc.layers.len(), 3);
    assert_eq!(st.doc.layers[2].id, line);
    assert!(st.doc.layers[2].surface().unwrap().pixel(20, 20)[3] > 0.);
    assert_eq!(st.doc.layers[0].surface().unwrap().pixel(20, 20), [1.; 4]);
    state.store.flush(&mut app).unwrap();
    for x in 0..12 {
        state.kit.mixed = Some([x, 2, 3]);
        state.remember_color(&app);
    }
    state.remember_color(&app);
    state.studio.recent.clear();
    state.load_colors(&app);
    assert_eq!(state.studio.recent.len(), 8);
    assert_eq!(state.studio.recent[0], [11, 2, 3]);
    state.switch_layer(&mut app, false).unwrap();
    assert_eq!(app.session.active().unwrap().active_layer, Some(line));
}
#[test]
fn corners_stay_in_view_at_two_scales() {
    let (_app, mut state, _dir) = sheet();
    for factor in [2., 4.] {
        for dims in [vec2(800., 480.), vec2(500., 400.)] {
            let pane = Rect::from_min_size(egui::pos2(5., 50.), dims);
            for uv in [vec2(0., 0.), vec2(1., 1.), vec2(1., 0.), vec2(0., 1.)] {
                state.studio.zoom = Some((factor, uv));
                let (r, c, z) = state.paper_transform(pane, 1., 160., 100.);
                assert!(pane.expand(0.1).contains(r.min + uv * r.size()));
                assert!((pane.center() - (r.min + vec2(c[0], c[1]) * z)).length() < 0.01);
            }
        }
    }
}

#[test]
fn stock_is_undoable_and_white_print_uses_a_private_copy() {
    let (mut app, _, _dir) = sheet();
    super::sheets::replace(&mut app, 1).unwrap();
    let mut copy = app.session.active().unwrap().doc.clone();
    crate::tokapen::print::white_stock(&mut copy);
    assert_eq!(copy.layers[1].surface().unwrap().pixel(50, 50), [1.; 4]);
    assert!(app.session.active().unwrap().doc.layers[1].surface().unwrap().pixel(50, 50)[0] < 0.2);
    assert!(app.session.undo());
    assert_eq!(app.session.active().unwrap().doc.layers.len(), 2);
}

#[test]
fn undo_color_layer_then_resume_keeps_a_writable_ink_layer() {
    let (mut app, mut state, _dir) = sheet();
    let old = app.session.active().unwrap().active_layer;
    state.switch_layer(&mut app, true).unwrap();
    state.step_history(&mut app, false).unwrap();
    state.go_home(&mut app).unwrap();
    state.resume(&mut app).unwrap();
    assert_eq!(app.session.active().unwrap().active_layer, old);
    state.step_history(&mut app, true).unwrap();
    assert!(state.color_layer(&app));
}
#[test]
fn opening_a_different_folder_with_repeated_ids_resets_recent_colors() {
    let (mut app, mut state, dir) = sheet();
    app.run("paint.stroke", json!({"points":[[14,14,1],[28,28,1]],"size":8})).unwrap();
    state.store.flush(&mut app).unwrap();
    state.store.refresh().unwrap();
    let original = state.store.entries[0].dir.clone();
    let other = dir.path().join("art/777-123");
    std::fs::create_dir(&other).unwrap();
    std::fs::copy(original.join("art.pcraft"), other.join("art.pcraft")).unwrap();
    state.studio.zoom = Some((2., vec2(0.3, 0.4)));
    state.remember_color(&app);
    state.open_sheet(&mut app, &other).unwrap();
    assert!(state.studio.recent.is_empty());
    assert!(state.studio.zoom.is_none());
    assert!(!other.join("colors.json").exists());
}

#[test]
fn printed_stocks_retain_the_same_pixels_in_saved_sheets_and_exports() {
    use crate::tokapen::export::{Kind, image};
    let (mut app, _, _dir) = sheet();
    for i in 1..=4 {
        super::sheets::replace(&mut app, i).unwrap();
        let doc = &app.session.active().unwrap().doc;
        let before = image::render(doc).unwrap();
        let bytes = photocraft_format::save_to_bytes(doc, &Default::default()).unwrap();
        let opened = photocraft_format::load_from_bytes(&bytes).unwrap();
        let after = image::render(&opened).unwrap();
        assert!(before.data == after.data);
        for kind in [Kind::Png, Kind::Pdf] {
            let encoded = image::encode(after.clone(), kind).unwrap();
            let options = photocraft_io::ImportOptions { pdf_dpi: 72., ..Default::default() };
            let name = if kind == Kind::Pdf { "paper.pdf" } else { "paper.png" };
            let page = photocraft_io::import_with_options(name, &encoded, &options).unwrap().document;
            let w = page.size.width;
            let x = (80.5 * w as f32 / 160.) as usize;
            let y = (page.size.height as f32 / 2. + 0.5 * w as f32 / 160.) as usize;
            let px = photocraft_compose::flatten(&page).px[y * w as usize + x];
            for c in 0..3 {
                assert!((px[c] * 255. - before.data[(50 * 160 + 80) * 3 + c] as f32).abs() < 8., "{i} {kind:?} {px:?}");
            }
        }
    }
}

mod zoom_and_layers;

#[test]
fn palette_previews_keep_the_same_zoom_and_cancel_without_mutating_paper_or_brush() {
    use crate::tokapen::mix::Command;
    use screen::Action;
    let (mut app, mut state, _dir) = sheet();
    let ctx = app.ctx().clone();
    state.kit.select(Pen::Foam);
    state.kit.set_width(2);
    state.kit.select(Pen::Eraser);
    let original = state.kit.rgb();
    let revision = app.session.active().unwrap().revision;
    let old = app.session.active().unwrap().doc.clone();
    for left in [false, true] {
        state.studio.settings.left = left;
        for size in [vec2(1366., 768.), vec2(500., 800.)] {
            let bounds = Rect::from_min_size(Pos2::ZERO, size);
            let layout = screen::Layout::new(bounds).handed(left);
            state.studio.zoom = Some((2., vec2(0.1, 0.9)));
            let mut pane = layout.workspace(&state.kit);
            pane.set_top(pane.top() + (46. * layout.scale).max(32.));
            let paper = state.paper_transform(pane, layout.scale, 160., 100.).0;
            for command in [Action::Mix(Command::Start), Action::Picker] {
                state.dispatch(&mut app, &ctx, command).unwrap();
                ctx.run_ui(egui::RawInput { screen_rect: Some(bounds), ..Default::default() }, |ui| {
                    assert_eq!(state.color_preview(&app, ui, &layout), Some((paper, pane)));
                })
                .textures_delta
                .clear();
                if state.kit.mixing() {
                    for color in [3, 4] {
                        state.dispatch(&mut app, &ctx, Action::Mix(Command::Pick(color))).unwrap();
                    }
                    assert!(state.kit.mixer.preview().is_some());
                } else {
                    assert!(state.studio.page == Page::Picker);
                    state.studio.sample = Some([15, 22, 33]);
                }
                state.cancel_child(&mut app, &ctx).unwrap();
                assert!(state.studio.preview.is_none() && state.studio.pixels.is_empty());
                assert_eq!((state.kit.pen, state.kit.rgb()), (Pen::Eraser, original));
            }
        }
    }
    state.dispatch(&mut app, &ctx, Action::Custom([15, 22, 33])).unwrap();
    assert_eq!((state.kit.pen, state.kit.width(), state.kit.rgb()), (Pen::Foam, 2, [15, 22, 33]));
    let current = app.session.active().unwrap();
    assert_eq!(current.revision, revision);
    assert!(std::sync::Arc::ptr_eq(&old, &current.doc));
}

#[test]
fn all_pinned_pens_survive_a_profile_restart_without_reordering_the_shelf() {
    use crate::tokapen::model::{PEN_COUNT, shelf};
    let tmp = tempfile::tempdir().unwrap();
    let favorites: Vec<_> = (0..PEN_COUNT).rev().filter_map(shelf).collect();
    Settings { favorites: favorites.clone(), ..Default::default() }.save_at(tmp.path()).unwrap();
    assert_eq!(Settings::load_at(tmp.path()).favorites, favorites);
    assert_eq!(shelf(0), Some(Pen::Ink));
    assert_eq!(shelf(15), Some(Pen::Stardust));
}

#[test]
fn favorite_letters_round_trip_only_permitted_unique_characters() {
    let dir = tempfile::tempdir().unwrap();
    let all: String = Alphabet::ALL.iter().map(|a| a.chars()).collect();
    let settings = Settings { favorite_letters: format!("G漢Gあ\n{all}"), ..Default::default() };
    settings.save_at(dir.path()).unwrap();
    let loaded = Settings::load_at(dir.path());
    assert!(loaded.favorite_letters.starts_with("Gあ"));
    assert_eq!(loaded.favorite_letters.matches('G').count(), 1);
    assert!(!loaded.favorite_letters.contains(['漢', '\n']));
    assert!(all.chars().all(|ch| loaded.favorite_letters.contains(ch)));
    let mut studio = Studio { settings: loaded, ..Default::default() };
    studio.category = crate::tokapen::model::PenGroup::Favorites;
    assert_eq!(studio.shelf_items(&crate::tokapen::model::Kit::default())[0], Item::Letter('G'));
}

#[test]
fn width_keys_after_return_from_the_adult_editor_do_not_change_tool_presets() {
    use crate::state::Tool;
    for tool in [Tool::MixerBrush, Tool::Gradient] {
        let (mut app, mut state, _dir) = sheet();
        let ctx = app.ctx().clone();
        app.child_canvas = false;
        state.scene = Scene::Adult;
        app.ui.tool = tool;
        app.ui.tool_options.mixer_combination = 3;
        app.ui.tool_options.gradient_style = "diamond".into();
        state.back_to_child(&mut app, &ctx);
        assert!(app.child_canvas);
        state.resume(&mut app).unwrap();
        app.tokapen = Some(state);
        for (key, width) in [(Key::Num1, 0), (Key::Num2, 1), (Key::Num3, 2), (Key::Enter, 2)] {
            let mut raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 768.))),
                events: vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
                ..Default::default()
            };
            assert!(crate::tokapen::filter(&mut app, &mut raw));
            assert!(raw.events.is_empty());
            let mut state = app.tokapen.take().unwrap();
            ctx.run_ui(raw, |ui| state.draw(&mut app, ui).unwrap()).textures_delta.clear();
            assert_eq!(state.kit.width(), width);
            assert!(matches!(state.scene, Scene::Drawing));
            assert_eq!(app.ui.tool_options.mixer_combination, 3);
            assert_eq!(app.ui.tool_options.gradient_style, "diamond");
            app.tokapen = Some(state);
        }
    }
}
