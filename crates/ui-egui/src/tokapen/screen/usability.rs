//! Synthetic button measurements only. No input logging in the application.
use super::{Action, Layout, controls, erase};
use crate::{
    PhotocraftApp,
    tokapen::{
        mix::Command,
        model::{Kit, Pen},
    },
};
use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, Ui, pos2, vec2};

const SCREENS: [(f32, f32); 4] = [(1366., 768.), (1024., 600.), (800., 600.), (500., 800.)];

fn click<T>(ctx: &Context, bounds: Rect, pos: Pos2, mut show: impl FnMut(&mut Ui) -> Option<T>) -> Option<T> {
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let mut result = None;
    for event in [Event::PointerMoved(pos), button(true), button(false)] {
        let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
        ctx.run_ui(input, |ui| {
            if let Some(action) = show(ui) {
                result = Some(action);
            }
        })
        .textures_delta
        .clear();
    }
    result
}

#[test]
fn measure_visible_controls_and_nearest_gaps() {
    for (w, h) in SCREENS {
        for left in [false, true] {
            let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let l = Layout::new(bounds).handed(left);
            let mut buttons =
                vec![l.focus(), l.replay(), l.picker(), l.mix(), l.tool_status(), l.library(), l.more(), l.sample(), l.home(), l.magic(), l.export()];
            buttons.extend((0..5).map(|i| l.category(i)));
            buttons.extend((0..4).map(|i| l.header(i)));
            buttons.extend((0..3).map(|i| l.width(i)));
            buttons.extend((0..l.slots()).map(|i| l.tool(i)));
            buttons.extend((0..super::COLORS.len()).map(|i| l.color(i)));
            assert_eq!(buttons.len(), 79 + l.slots());

            let mut nearest = f32::INFINITY;
            let mut shortest = f32::INFINITY;
            for (index, button) in buttons.iter().enumerate() {
                assert!(bounds.contains_rect(*button) && !l.paper.intersects(*button), "{w}x{h} {button:?}");
                shortest = shortest.min(button.width()).min(button.height());
                for other in &buttons[..index] {
                    let dx = (button.left() - other.right()).max(other.left() - button.right()).max(0.);
                    let dy = (button.top() - other.bottom()).max(other.top() - button.bottom()).max(0.);
                    nearest = nearest.min(dx.hypot(dy));
                }
            }
            // The closest neighbours are adjacent paint swatches. Preserve at least their designed gap.
            assert!(nearest + 0.001 >= l.scale, "{w}x{h} {nearest}");
            assert!(shortest + 0.001 >= 40. * l.scale, "{w}x{h} {shortest}");
            let dust_gap = l.tool(15).left() - l.tool(14).right();
            let print_gap = l.header(3).left() - l.focus().right();
            assert!(dust_gap + 0.001 >= 2. * l.scale && print_gap + 0.001 >= 6. * l.scale);
            println!("{w}x{h} left={left} points, smallest edge {shortest:.2}, nearest gap {nearest:.2}, brush gap {dust_gap:.2}, print gap {print_gap:.2}");
        }
    }
}

#[test]
fn edge_clicks_choose_the_intended_action_on_each_screen() {
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.run("file.new", serde_json::json!({"width":64,"height":64})).unwrap();
    for (w, h) in SCREENS {
        for left in [false, true] {
            let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let layout = Layout::new(bounds).handed(left);
            let ctx = Context::default();
            let kit = Kit::default();
            let press = |pos| click(&ctx, bounds, pos, |ui| controls::show(&app, ui, &kit, &layout));
            // Stay one logical point inside either edge. egui may resolve clicks in the empty gap to a nearby button.
            let inset = vec2(1., 0.);
            assert!(matches!(press(layout.tool(14).right_center() - inset), Some(Action::Tool(Pen::Confetti))));
            assert!(matches!(press(layout.tool(15).left_center() + inset), Some(Action::Tool(Pen::Stardust))));
            assert!(matches!(press(layout.focus().right_center() - inset), Some(Action::Focus)));
            assert!(matches!(press(layout.header(3).left_center() + inset), Some(Action::Print)));
            assert!(matches!(press(layout.color(54).center()), Some(Action::Color(54))));
            assert!(matches!(press(layout.color(55).center()), Some(Action::Color(55))));
            assert!(matches!(press(layout.mix().center_bottom() - vec2(0., 1.)), Some(Action::Mix(Command::Start))));
            assert!(matches!(press(layout.color(1).center_top() + vec2(0., 1.)), Some(Action::Color(1))));

            let mut mixing = Kit::default();
            for cmd in [Command::Start, Command::Pick(1), Command::Pick(2)] {
                mixing.mix(cmd);
            }
            let choose = |pos| click(&ctx, bounds, pos, |ui| controls::show(&app, ui, &mixing, &layout));
            assert!(matches!(choose(layout.mix_choice(false).right_center() - inset), Some(Action::Mix(Command::Cancel))));
            assert!(matches!(choose(layout.mix_choice(true).left_center() + inset), Some(Action::Mix(Command::Accept))));
            assert!(choose(layout.tool(15).center()).is_none());

            let confirm = |pos| click(&ctx, bounds, pos, |ui| erase(ui, "ぜんぶ けす？"));
            let center = bounds.center() + vec2(0., 44. * (w / 560.).min(1.));
            assert_eq!(confirm(layout.tool(15).center()), None, "second tap on stardust at {w}x{h}");
            assert_eq!(confirm(center), None);
            for (offset, expected) in [(-24., false), (24., true)] {
                assert_eq!(confirm(pos2(center.x + offset, center.y)), Some(expected));
            }
        }
    }
}

#[test]
fn tab_arrows_and_accept_follow_visible_palette_rows() {
    use egui::Key::*;
    for (w, h, expect) in [(1366., 768., 1), (500., 800., 4)] {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let mut state = app.tokapen.take().unwrap();
        let ctx = app.ctx().clone();
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
        let initial = state.kit.rgb();
        ctx.run_ui(Default::default(), |ui| {
            state.studio.focus = None;
            for key in [Tab, Tab, ArrowRight] {
                state.studio.key = Some(key);
                assert!(state.keyboard(ui, &layout).is_none());
            }
            assert_eq!(state.kit.rgb(), initial);
            state.studio.key = Some(Enter);
            assert!(matches!(state.keyboard(ui,&layout),Some(Action::Color(index)) if index==expect));
            state.studio.key = Some(ArrowDown);
            assert!(state.keyboard(ui, &layout).is_none());
            state.studio.key = Some(Space);
            assert!(matches!(state.keyboard(ui, &layout), Some(Action::Color(5))));
            for key in [Tab, Tab, ArrowLeft] {
                state.studio.key = Some(key);
                assert!(state.keyboard(ui, &layout).is_none());
            }
            state.studio.key = Some(Enter);
            assert!(matches!(state.keyboard(ui, &layout), Some(Action::Print)));
            state.studio.key = Some(ArrowLeft);
            assert!(state.keyboard(ui, &layout).is_none());
            state.studio.key = Some(Space);
            assert!(matches!(state.keyboard(ui, &layout), Some(Action::Recent)));
            assert!(state.keyboard(ui, &layout).is_none());
        })
        .textures_delta
        .clear();
    }
}

mod text;

#[test]
fn same_frame_navigation_accepts_the_visible_pen_and_never_bypasses_erase_confirmation() {
    use egui::Key::*;
    let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
    app.enable_tokapen();
    let mut state = app.tokapen.take().unwrap();
    let ctx = app.ctx().clone();
    let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.)));
    ctx.run_ui(Default::default(), |ui| {
        state.studio.focus = None;
        state.studio.queued.extend([Tab, ArrowRight, ArrowDown, Enter].map(|key| (key, false)));
        assert!(matches!(state.keyboard(ui, &layout), Some(Action::Tool(Pen::Eraser))));
        assert!(state.studio.queued.is_empty());
        state.studio.queued.extend([(Tab, true), (ArrowLeft, false), (Space, false)]);
        assert!(matches!(state.keyboard(ui, &layout), Some(Action::Print)));
        for index in 0..16 {
            state.studio.focus = Some((3, index));
            state.studio.queued.push_back((Enter, false));
            assert!(!matches!(state.keyboard(ui, &layout), Some(Action::ConfirmErase)));
        }
    })
    .textures_delta
    .clear();
}

#[test]
fn hidden_shelves_reclaim_only_their_own_space_and_all_recent_colors_remain_reachable() {
    for (w, h) in SCREENS {
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        for left in [false, true] {
            let layout = Layout::new(bounds).handed(left);
            let end = layout.clamp_start(usize::MAX, crate::tokapen::model::PEN_COUNT);
            assert!(end + layout.slots() >= crate::tokapen::model::PEN_COUNT);
            assert_eq!(end % layout.columns(), 0);
            let mut kit = Kit::default();
            let paper = layout.workspace(&kit);
            kit.hide_tools = true;
            let no_tools = layout.workspace(&kit);
            assert!(no_tools.contains_rect(paper));
            kit.hide_tools = false;
            kit.hide_palette = true;
            let no_palette = layout.workspace(&kit);
            assert!(no_palette.contains_rect(paper));
            assert!(!no_palette.intersects(layout.tool(0)));
            kit.focused = true;
            assert_eq!(layout.workspace(&kit), no_palette.union(no_tools));
            for index in 0..8 {
                assert!(bounds.contains_rect(layout.recent(index)));
                assert!(!no_tools.intersects(layout.recent(index)));
                for previous in 0..index {
                    assert!(!layout.recent(index).intersects(layout.recent(previous)));
                }
            }
        }
    }
}
