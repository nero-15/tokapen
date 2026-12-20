//! Logical positions stay fixed while the renderer switches physical display scale.
use super::*;
use egui::{FullOutput, Shape, ViewportId};

fn frame(ctx: &Context, bounds: Rect, ppp: f32, events: Vec<Event>, mut draw: impl FnMut(&mut Ui)) -> FullOutput {
    let mut input = RawInput { screen_rect: Some(bounds), events, ..Default::default() };
    input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
    let mut output = ctx.run_ui(input, |ui| {
        assert!((ui.ctx().pixels_per_point() - ppp).abs() < 0.001);
        draw(ui);
    });
    output.textures_delta.clear();
    output
}

fn label(output: &FullOutput, text: &str, min_size: f32) -> Rect {
    let mut labels = output.shapes.iter().filter_map(|s| {
        let Shape::Text(shape) = &s.shape else { return None };
        let galley = &shape.galley;
        if galley.text() != text || galley.job.sections[0].format.font_id.size < min_size {
            return None;
        }
        assert!(!galley.elided && galley.rows.len() == 1, "truncated {text}");
        let ink = shape.visual_bounding_rect();
        assert!(ink.is_positive() && s.clip_rect.contains_rect(ink), "clipped {text} {ink:?} in {:?}", s.clip_rect);
        Some(ink)
    });
    let r = labels.next().unwrap_or_else(|| panic!("missing {text} at {min_size}pt"));
    assert!(labels.next().is_none(), "duplicate {text}");
    r
}

#[test]
fn clear_print_and_cancel_remain_distinct_at_native_and_fractional_display_scales() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.run("file.new", serde_json::json!({"width":64,"height":64})).unwrap();
    let kit = Kit::default();
    let kana = "ぜんぶけすぷりんとやめる？ぺべばぱシツ17";
    for _ in 0..12 {
        ctx.run_ui(Default::default(), |ui| {
            ui.label(kana);
        })
        .textures_delta
        .clear();
    }
    let supported = ctx.fonts_mut(|fonts| fonts.has_glyphs(&egui::FontId::proportional(10.), kana));
    #[cfg(target_os = "macos")]
    assert!(supported, "Japanese UI glyphs are required on the desktop");
    if !supported {
        eprintln!("No Japanese font on this host. Measuring fallback bounds only.");
    }
    for (w, h) in SCREENS {
        for ppp in [1., 1.25, 1.5, 2.] {
            let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            for left in [false, true] {
                let layout = Layout::new(bounds).handed(left);
                let draw = |ui: &mut Ui| {
                    controls::show(&app, ui, &kit, &layout);
                };
                let regular = frame(&ctx, bounds, ppp, vec![], draw);
                for (index, name) in [(0, "すべて"), (4, "★"), (5, "あA")] {
                    let target = layout.category(index);
                    let ink = label(&regular, name, 0.);
                    assert!(target.expand(1. / ppp).contains_rect(ink), "{w}x{h}@{ppp} {name} {ink:?} outside {target:?}");
                }
                let dust = layout.tool(15);
                let print = layout.header(3);
                for (target, name, full) in [(dust, "星くず", "星くず"), (print, "プリント", "プリント")] {
                    let ink = label(&regular, name, 10.);
                    // A raster edge can round outward by one physical pixel.
                    assert!(target.expand(1. / ppp).contains_rect(ink), "{w}x{h}@{ppp} {name} {ink:?} outside {target:?}");
                    let pos = target.center();
                    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
                    frame(&ctx, bounds, ppp, vec![Event::PointerMoved(pos)], draw);
                    let enlarged = frame(&ctx, bounds, ppp, vec![button(true)], draw);
                    let large = label(&enlarged, full, 22.);
                    assert!(bounds.contains_rect(large) && !target.intersects(large) && large.height() > ink.height());
                    frame(&ctx, bounds, ppp, vec![button(false), Event::PointerGone], draw);
                }
            }
            let dialog = frame(&ctx, bounds, ppp, vec![], |ui| {
                erase(ui, "ぜんぶ けす？");
            });
            let title = label(&dialog, "ぜんぶ けす？", 30.);
            let cancel = label(&dialog, "やめる", 20.);
            let accept = label(&dialog, "けす", 20.);
            assert!(cancel.right() < accept.left() && title.bottom() < cancel.top().min(accept.top()));
        }
    }
}
