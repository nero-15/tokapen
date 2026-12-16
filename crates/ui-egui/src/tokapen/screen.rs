mod controls;
mod icons;
mod layout;
#[path = "magic.rs"]
pub(super) mod magic;
#[cfg(test)]
mod usability;
use layout::Layout;

use super::{
    Scene, State,
    model::{Answer, Gate, Pen},
};
use crate::{PhotocraftApp, canvas};
use egui::{Align2, Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};

pub(super) const PANEL: Color32 = Color32::from_rgb(239, 246, 247);
pub(super) const INK: Color32 = Color32::from_rgb(24, 59, 75);
pub(super) const EDGE: Color32 = Color32::from_rgb(71, 112, 128);
pub(super) const SELECTED: Color32 = Color32::from_rgb(205, 231, 235);
pub(super) const SUN: Color32 = Color32::from_rgb(255, 212, 106);
const WHITE: Color32 = Color32::WHITE;
// Each row keeps a colour family together, with lighter shades on the left.
const SWATCHES: [([u8; 3], &str); 56] = [
    ([255, 255, 255], "しろ"),
    ([184, 196, 206], "ぎんいろ"),
    ([100, 117, 132], "ねずみ"),
    ([26, 30, 34], "くろ"),
    ([255, 229, 208], "くりーむ"),
    ([255, 201, 154], "うすだいだい"),
    ([230, 153, 105], "こむぎ"),
    ([182, 101, 66], "しなもん"),
    ([230, 200, 169], "みるくてぃー"),
    ([199, 150, 110], "らくだ"),
    ([141, 80, 46], "ちゃいろ"),
    ([76, 42, 37], "ちょこ"),
    ([255, 204, 208], "さくら"),
    ([255, 133, 130], "さんご"),
    ([231, 51, 67], "あか"),
    ([157, 24, 56], "えんじ"),
    ([255, 222, 187], "あんず"),
    ([255, 175, 96], "みかん"),
    ([247, 139, 43], "だいだい"),
    ([204, 75, 24], "かき"),
    ([255, 246, 176], "れもん"),
    ([255, 224, 47], "きいろ"),
    ([255, 185, 16], "ひまわり"),
    ([183, 121, 18], "おうど"),
    ([227, 245, 175], "わかば"),
    ([188, 231, 96], "らいむ"),
    ([131, 195, 57], "きみどり"),
    ([80, 116, 9], "まっちゃ"),
    ([185, 240, 203], "わかくさ"),
    ([86, 216, 137], "くさ"),
    ([26, 155, 97], "みどり"),
    ([5, 87, 67], "もり"),
    ([172, 245, 235], "はっか"),
    ([84, 225, 201], "みんと"),
    ([10, 178, 174], "あおみどり"),
    ([0, 107, 117], "くじゃく"),
    ([200, 238, 255], "こおり"),
    ([92, 198, 238], "みずいろ"),
    ([31, 153, 218], "そら"),
    ([0, 102, 145], "うみ"),
    ([190, 208, 255], "わすれなぐさ"),
    ([116, 159, 255], "あじさい"),
    ([44, 93, 209], "あお"),
    ([21, 46, 128], "こんいろ"),
    ([220, 211, 255], "ふじ"),
    ([165, 138, 244], "すみれ"),
    ([113, 74, 212], "あおむらさき"),
    ([64, 40, 135], "よぞら"),
    ([237, 198, 250], "らいらっく"),
    ([213, 130, 233], "らん"),
    ([145, 56, 186], "むらさき"),
    ([80, 31, 129], "ぶどう"),
    ([255, 212, 231], "いちごみるく"),
    ([245, 138, 183], "ももいろ"),
    ([229, 61, 140], "ぴんく"),
    ([171, 29, 105], "きいちご"),
];
pub(super) const COLORS: [[u8; 3]; SWATCHES.len()] = {
    let mut colors = [[0; 3]; SWATCHES.len()];
    let mut i = 0;
    while i < SWATCHES.len() {
        colors[i] = SWATCHES[i].0;
        i += 1;
    }
    colors
};
const NAMES: [&str; SWATCHES.len()] = {
    let mut names = [""; SWATCHES.len()];
    let mut i = 0;
    while i < SWATCHES.len() {
        names[i] = SWATCHES[i].1;
        i += 1;
    }
    names
};

/// Small, silent status mark. The adjacent text carries the full message.
pub(super) fn result_mark(ui: &mut Ui, success: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(28., 28.), Sense::hover());
    let c = r.center();
    let p = ui.painter();
    p.circle(c, 13., if success { SELECTED } else { SUN }, (1.5, INK));
    if success {
        p.line_segment([c + vec2(-6., 0.), c + vec2(-2., 5.)], (2.5, INK));
        p.line_segment([c + vec2(-2., 5.), c + vec2(7., -5.)], (2.5, INK));
    } else {
        p.line_segment([c - vec2(0., 7.), c + vec2(0., 2.)], (3., INK));
        p.circle_filled(c + vec2(0., 7.), 1.8, INK);
    }
}

fn check_color(i: usize) -> Color32 {
    let [r, g, b] = COLORS[i].map(|v| v as f32 / 255.);
    let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    if 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) < 0.26 { WHITE } else { INK }
}

fn state_hit(ui: &Ui, r: Rect, id: &str, label: &str, enabled: bool, selected: Option<bool>) -> Response {
    let enabled = enabled && ui.is_enabled();
    let response =
        ui.interact(r, ui.make_persistent_id(("tokapen", if id.is_empty() { label } else { id })), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| match selected {
        Some(active) => egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, active, label),
        None => egui::WidgetInfo::labeled(egui::Role::Button, enabled, label),
    });
    if !id.is_empty() {
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_author_id(id));
    }
    response
}

fn named_button(ui: &Ui, r: Rect, label: &str, fill: Color32, selected: bool, id: &str) -> Response {
    let response = state_hit(ui, r, id, label, true, None);
    let s = (r.height() / 80.).min(1.);
    let face = if response.is_pointer_button_down_on() { SELECTED } else { fill };
    ui.painter().rect(
        r,
        (16. * s) as u8,
        face,
        Stroke::new(
            if selected {
                4.
            } else if response.hovered() || response.has_focus() {
                3.
            } else {
                1.6
            },
            if selected { INK } else { EDGE },
        ),
        StrokeKind::Inside,
    );
    let size = (r.height() * 0.41).min(r.width() / (label.chars().count() as f32 + 0.7)).min(26.);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(size), INK);
    response
}

pub(super) fn button(ui: &Ui, r: Rect, label: &str, fill: Color32, selected: bool) -> Response {
    named_button(ui, r, label, fill, selected, "")
}

enum Action {
    More,
    Picker,
    Home,
    Export,
    Magic,
    Mix(super::mix::Command),
    Replay,
    Gallery,
    Undo,
    Redo,
    Print,
    ConfirmErase,
    Focus,
    Tool(Pen),
    Color(usize),
    Width(usize),
}

impl State {
    pub(super) fn draw(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let bounds = ui.max_rect();
        if !bounds.is_positive() {
            return Ok(());
        }
        let layout = Layout::new(bounds).handed(self.studio.settings.left);
        if self.kit.magic_open {
            let pressure = magic::record_pressure(app, ui, self.kit.pressure);
            if let Some(accept) = magic::show(ui, &mut self.kit, pressure) {
                self.kit.magic_open = false;
                self.finish_magic(app, accept)?;
                ui.ctx().request_repaint();
            }
            return Ok(());
        }
        let mixing = self.kit.mixing();
        let action = controls::show(app, ui, &self.kit, &layout).or_else(|| self.keyboard(ui, &layout));
        if ui.input(|i| i.pointer.primary_pressed()) {
            self.studio.focus = None;
        }
        // Finish the current stroke before changing tools or leaving the drawing surface.
        if let Some(action) = action.filter(|_| app.live_stroke.is_none()) {
            self.dispatch(app, ui.ctx(), action)?;
            ui.ctx().request_repaint();
            if self.studio.page != super::studio::Page::Draw || !matches!(self.scene, Scene::Drawing) || self.printer.is_open() || self.exporter.is_open() {
                return Ok(());
            }
        }
        if !mixing && !self.kit.mixing() && !self.kit.magic_open {
            self.paper_view(app, ui, layout);
        }
        Ok(())
    }

    fn dispatch(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context, action: Action) -> Result<(), String> {
        match action {
            Action::More => {
                self.studio.page = super::studio::Page::Menu;
            }
            Action::Picker => {
                self.open_picker(app, ctx)?;
            }
            Action::Home => self.go_home(app)?,
            Action::Export => self.open_export(app, ctx)?,
            Action::Magic => self.kit.magic_open = true,
            Action::Mix(command) => {
                if self.kit.mix(command) {
                    self.kit.apply(app)?;
                    self.remember_color(app);
                }
            }
            Action::Replay => {
                self.replay.start(ctx)?;
                self.error = None;
            }
            Action::Gallery => self.go_gallery(app)?,
            Action::Undo => self.step_history(app, false)?,
            Action::Redo => self.step_history(app, true)?,
            Action::Print => {
                self.store.flush(app)?;
                self.printer.open(app, ctx);
            }
            Action::Focus => self.kit.focused = !self.kit.focused,
            Action::ConfirmErase => self.scene = Scene::Erase,
            Action::Tool(pen) => {
                self.kit.select(pen);
                self.kit.apply(app)?;
            }
            Action::Color(i) => {
                self.kit.color(i);
                self.remember_color(app);
                self.kit.apply(app)?;
            }
            Action::Width(i) => {
                self.kit.set_width(i);
                self.kit.apply(app)?;
            }
        }
        Ok(())
    }

    fn paper_view(&mut self, app: &mut PhotocraftApp, ui: &mut Ui, layout: Layout) {
        let mut pane = layout.paper;
        if self.kit.focused {
            pane.set_left(ui.max_rect().left());
            pane.set_right(ui.max_rect().right());
        }
        let s = layout.scale;
        if self.zoom_controls(app, ui, &mut pane, s) {
            return;
        }
        self.paint_pane(app, ui, pane, s);
    }
    pub(super) fn paint_pane(&mut self, app: &mut PhotocraftApp, ui: &mut Ui, pane: Rect, s: f32) {
        canvas::document_area::each_pass(app, ui.ctx());
        app.stylus.use_pressure = self.kit.pressure;
        let Some(idx) = app.session.active_index() else {
            self.scene = Scene::Gallery;
            return;
        };
        let size = app.session.documents()[idx].doc.size;
        let (w, h) = (size.width as f32, size.height as f32);
        let mut view = app.ui.views[idx].clone();
        view.clear_pending();
        view.rotation = 0.;
        let (rect, center, zoom) = self.paper_transform(pane, s, w, h);
        view.center = center;
        view.zoom = zoom * ui.ctx().pixels_per_point();
        let host = canvas::CanvasHost::main_front(app, idx);
        app.last_canvas_rect = pane;
        app.last_canvas_layer = ui.layer_id();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pane));
        ui.ctx().accesskit_node_builder(child.unique_id(), |node| {
            node.set_author_id("tokapen.paper");
            node.set_bounds(egui::accesskit::Rect { x0: pane.left().into(), y0: pane.top().into(), x1: pane.right().into(), y1: pane.bottom().into() });
        });
        child.set_clip_rect(pane);
        // Scope the guide to this pass. No path, history step or change to adult tool settings.
        let symmetry = child_symmetry(self.kit.pen, size);
        let Some(st) = app.session.active_mut() else { return };
        let id = st.doc.id;
        let previous = std::mem::replace(&mut st.symmetry, symmetry);
        // Adult ruler strips would consume presses at the edges of the paper.
        // Keep the engine canvas aligned with the child grid, magic brushes and fill preview.
        let adult_extras = app.ui.extras;
        app.ui.extras = crate::state::Extras { rulers: false, grid: false, guides: false, ..adult_extras };
        canvas::canvas_view(app, &mut child, host, pane, view, true);
        app.ui.extras = adult_extras;
        if let Some(st) = app.session.active_mut().filter(|st| st.doc.id == id) {
            st.symmetry = previous;
        }
        let mut surface = ui.new_child(egui::UiBuilder::new().max_rect(pane));
        surface.set_clip_rect(pane);
        if self.studio.grid {
            super::studio::sheets::grid(&surface, rect, (zoom * 96.).max(6.));
        }
        if self.kit.custom_stroke() {
            magic::record_pressure(app, ui, self.kit.pressure);
            if self.error.is_none()
                && let Err(error) = self.magic_canvas(app, &surface, rect)
            {
                self.error = Some(error);
            }
            self.fill = None;
            return;
        }
        // Dismissing the message over the paper must never commit a fill.
        if self.kit.pen == Pen::Bucket && self.error.is_none() {
            if let Err(error) = super::bucket::update(&mut self.fill, app, &surface, rect, self.kit.rgb()) {
                self.error = Some(error);
            }
        } else {
            self.fill = None;
        }
    }
}

fn child_symmetry(pen: Pen, size: photocraft_doc::Size) -> Option<photocraft_engine::symmetry_cmds::PaintingSymmetry> {
    use photocraft_engine::symmetry_cmds::PaintingSymmetry;
    use photocraft_paint::symmetry::{PresetSymmetry, SymmetryMode};
    let center = [f64::from(size.width) / 2., f64::from(size.height) / 2.];
    let guide = match pen {
        Pen::Mirror => PresetSymmetry::new(SymmetryMode::Vertical, center, 0.)?,
        Pen::Firework => PresetSymmetry::new(SymmetryMode::Radial, center, 0.)?.with_axes(6)?,
        _ => return None,
    };
    Some(PaintingSymmetry::Preset(guide, None))
}

pub(super) fn erase(ui: &Ui, question: &str) -> Option<bool> {
    let c = ui.max_rect().center();
    let s = (ui.max_rect().width() / 560.).min(ui.max_rect().height() / 220.).min(1.);
    ui.painter().text(c - vec2(0., 72.) * s, Align2::CENTER_CENTER, question, FontId::proportional(36. * s), INK);
    for (i, label) in ["やめる", "けす"].into_iter().enumerate() {
        let rect = Rect::from_center_size(c + vec2(-120. + 240. * i as f32, 44.) * s, vec2(200., 86.) * s);
        let choice = named_button(ui, rect, label, WHITE, i == 0, ["erase.cancel", "erase.accept"][i]);
        ui.ctx().accesskit_node_builder(choice.id, |node| node.set_description(question));
        if choice.clicked() {
            return Some(i == 1);
        }
    }
    None
}

pub(super) fn gate(ui: &Ui, gate: &mut Gate) -> Option<Answer> {
    let r = ui.max_rect();
    let s = (r.height() / 590.).min(r.width() / 480.).min(1.);
    let c = r.center();
    if gate.missed() {
        ui.painter().text(c + vec2(0., 253.) * s, Align2::CENTER_CENTER, "もういちど", FontId::proportional(22. * s), INK);
    }
    let number = if gate.number == 0 { "？".into() } else { gate.number.to_string() };
    ui.painter().text(
        c - vec2(0., 215.) * s,
        Align2::CENTER_CENTER,
        format!("{} × {} = {}", gate.left, gate.right, number),
        FontId::proportional(42. * s),
        INK,
    );
    for (i, label) in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "けす", "0", "OK"].into_iter().enumerate() {
        let center = c + vec2((i % 3) as f32 * 108. - 108., (i / 3) as f32 * 96. - 110.) * s;
        if button(ui, Rect::from_center_size(center, vec2(96., 82.) * s), label, if i == 11 { SELECTED } else { WHITE }, false).clicked() {
            match i {
                9 => gate.number /= 10,
                11 => return Some(gate.enter(gate.number)),
                _ => gate.number = (gate.number % 10) * 10 + ((i + 1) % 11) as u8,
            }
        }
    }
    let back = Rect::from_min_size(r.min + vec2(16., 16.) * s, vec2(134., 68.) * s);
    if button(ui, back, "もどる", WHITE, false).clicked() {
        return Some(Answer::Exit);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clear_button_only_opens_confirmation_and_preserves_the_drawing() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let mut state = app.tokapen.take().unwrap();
        state.scene = Scene::Drawing;
        app.run("file.new", serde_json::json!({"width":64,"height":64})).unwrap();
        app.run("layer.new.layer", serde_json::json!({})).unwrap();
        app.run("paint.stroke", serde_json::json!({"points":[[10,10,1],[30,30,1]],"size":5})).unwrap();
        let revision = app.session.active().unwrap().revision;
        let ctx = app.ctx().clone();
        state.dispatch(&mut app, &ctx, Action::ConfirmErase).unwrap();
        assert!(matches!(state.scene, Scene::Erase));
        assert_eq!(app.session.active().unwrap().revision, revision);
    }

    #[test]
    fn each_palette_slot_has_a_unique_color_and_button_id() {
        assert_eq!(COLORS.len(), 56);
        assert_eq!(COLORS.len(), NAMES.len());
        for (i, color) in COLORS.iter().enumerate() {
            assert!(!COLORS[..i].contains(color));
            assert!(!NAMES[..i].contains(&NAMES[i]));
        }
    }

    fn luminance(c: Color32) -> f32 {
        let linear = |v: u8| {
            let v = v as f32 / 255.;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }

    #[test]
    fn text_outlines_and_selection_marks_have_contrast() {
        let ratio = |a, b| {
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for panel in [WHITE, PANEL, SELECTED, SUN] {
            assert!(ratio(INK, panel) >= 4.5);
            assert!(ratio(EDGE, panel) >= 3.);
        }
        for (i, [r, g, b]) in COLORS.into_iter().enumerate() {
            assert!(ratio(check_color(i), Color32::from_rgb(r, g, b)) >= 3.);
        }
    }
}

impl State {
    fn keyboard(&mut self, ui: &Ui, l: &Layout) -> Option<Action> {
        use egui::Key::*;
        let key = self.studio.key.take();
        if self.kit.mixing() {
            return None;
        }
        if key == Some(Tab) {
            self.studio.focus = Some((self.studio.focus.map_or(0, |(g, _)| (g + 1) % 4), 0));
        }
        let (group, mut index) = self.studio.focus?;
        let (count, columns) = [(15, if l.portrait { 8 } else { 2 }), (56, 4), (3, 3), (13, 13)][group];
        let delta = match key {
            Some(ArrowUp) if group == 1 && l.portrait => -1,
            Some(ArrowDown) if group == 1 && l.portrait => 1,
            Some(ArrowLeft) if group == 1 && l.portrait => -4,
            Some(ArrowRight) if group == 1 && l.portrait => 4,
            Some(ArrowUp) => -(columns as isize),
            Some(ArrowDown) => columns as isize,
            Some(ArrowLeft) => -1,
            Some(ArrowRight) => 1,
            _ => 0,
        };
        index = (index as isize + delta).rem_euclid(count) as usize;
        self.studio.focus = Some((group, index));
        let (r, action) = match group {
            0 => (l.tool(index), Action::Tool(super::model::TOOLS[index])),
            1 => (l.color(index), Action::Color(index)),
            2 => (l.width(index), Action::Width(index)),
            _ => match index {
                0 => (l.home(), Action::Home),
                1 => (l.header(0), Action::Gallery),
                2 => (l.header(1), Action::Undo),
                3 => (l.header(2), Action::Redo),
                4 => (l.focus(), Action::Focus),
                5 => (l.magic(), Action::Magic),
                6 => (l.more(), Action::More),
                7 => (l.sample(), Action::Picker),
                8 => (l.mix(), Action::Mix(super::mix::Command::Start)),
                9 => (l.replay(), Action::Replay),
                10 => (l.export(), Action::Export),
                11 => (l.header(3), Action::Print),
                _ => (l.clear(), Action::ConfirmErase),
            },
        };
        if self.kit.focused && (group < 2 || group == 3 && matches!(index, 7 | 8 | 12)) {
            self.kit.focused = false;
        }
        ui.painter().rect_stroke(r, 5., (4., INK), StrokeKind::Inside);
        ui.painter().rect_stroke(r.shrink(1.), 5., (2., SUN), StrokeKind::Inside);
        let label = match group {
            0 => controls::TOOL_NAMES[super::model::TOOLS[index] as usize],
            1 => NAMES[index],
            2 => ["ほそい", "ふつう", "ふとい"][index],
            _ => [
                "トップ",
                "さくひん",
                "もどす",
                "すすむ",
                if self.kit.focused { "もどる" } else { "ひろく" },
                "まほう",
                "もっと",
                "いろをひろう",
                "まぜまぜ",
                "もういっかい",
                "かきだす",
                "ぷりんと",
                "ぜんぶけす",
            ][index],
        };
        controls::magnify(ui, r, label);
        matches!(key, Some(Enter | Space)).then_some(action)
    }
}
