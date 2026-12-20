mod controls;
pub(super) use controls::pen_name;
pub(super) mod icons;
mod layout;
mod shelf;
pub(super) use shelf::Shelf;
#[path = "magic.rs"]
pub(super) mod magic;
#[cfg(test)]
mod usability;
pub(super) use layout::Layout;

use super::{
    Scene, State,
    letters::{self, Alphabet, Item},
    model::{Pen, PenGroup},
};
use crate::{PhotocraftApp, canvas};
use egui::{Align2, Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};

pub(super) const PANEL: Color32 = Color32::from_rgb(242, 249, 253);
pub(super) const INK: Color32 = Color32::from_rgb(28, 61, 96);
pub(super) const EDGE: Color32 = Color32::from_rgb(71, 112, 128);
pub(super) const SELECTED: Color32 = Color32::from_rgb(221, 242, 255);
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

pub(super) fn state_hit(ui: &Ui, r: Rect, id: &str, label: &str, enabled: bool, selected: Option<bool>) -> Response {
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

pub(super) fn named_button(ui: &Ui, r: Rect, label: &str, fill: Color32, selected: bool, id: &str) -> Response {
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

pub(super) enum Action {
    More,
    Search,
    Shortcuts,
    Library,
    Group(PenGroup),
    Alphabet(Alphabet),
    Letter(char),
    StarLetter,
    Unmask,
    Recent,
    Custom([u8; 3]),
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
        let layout = Layout::new(bounds).handed(self.studio.settings.left).letters(self.studio.category == PenGroup::Letters);
        if self.kit.magic_open {
            let pressure = magic::record_pressure(app, ui, self.kit.pressure);
            if let Some(accept) = magic::show(ui, &mut self.kit, pressure) {
                self.kit.magic_open = false;
                self.finish_magic(app, accept)?;
                ui.ctx().request_repaint();
            }
            return Ok(());
        }
        if self.kit.sync_scratch(app) {
            self.kit.apply(app)?;
        }
        let mixing = self.kit.mixing();
        if !mixing && !self.kit.focused && !self.kit.hide_tools {
            self.kit.rail = Some(layout.tools());
            let count = self.studio.shelf_items(&self.kit).len();
            if self.kit.shelf.scroll(ui, &layout, count, &mut self.kit.scroll) {
                self.studio.focus = None;
            }
        } else {
            self.kit.rail = None;
            self.kit.scroll = 0.;
            self.kit.shelf.cancel();
        }
        let action = controls::show_recent(app, ui, &self.kit, &layout, &self.studio).or_else(|| self.keyboard(ui, &layout));
        if ui.input(|i| i.pointer.primary_pressed()) {
            self.studio.focus = None;
        }
        // Finish the current stroke before changing tools or leaving the drawing surface.
        if let Some(action) = action.filter(|_| app.live_stroke.is_none() && self.fill.is_none() && !self.kit.studio.active()) {
            self.studio.queued.clear();
            self.dispatch(app, ui.ctx(), action)?;
            ui.ctx().request_repaint();
            if self.studio.page != super::studio::Page::Draw || !matches!(self.scene, Scene::Drawing) || self.printer.is_open() || self.exporter.is_open() {
                return Ok(());
            }
        }
        if self.kit.mixing() {
            self.color_preview(app, ui, &layout);
        } else if !mixing && !self.kit.magic_open {
            self.paper_view(app, ui, layout);
        }
        Ok(())
    }

    fn choose_letter(&mut self, app: &mut PhotocraftApp, ch: char) -> Result<(), String> {
        self.kit.select_letter(ch);
        self.kit.apply(app)
    }

    pub(super) fn dispatch(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context, action: Action) -> Result<(), String> {
        if !matches!(self.scene, Scene::Drawing)
            || self.studio.page != super::studio::Page::Draw
            || self.kit.magic_open
            || self.printer.is_open()
            || self.exporter.is_open()
            || self.replay.active()
            || app.live_stroke.is_some()
            || self.fill.is_some()
            || self.kit.studio.active()
            || self.kit.mixing() && !matches!(action, Action::Mix(_))
        {
            return Ok(());
        }
        if match action {
            Action::Undo => !app.session.active().is_some_and(|doc| doc.history.can_undo()),
            Action::Redo => !app.session.active().is_some_and(|doc| doc.history.can_redo()),
            Action::Tool(pen) => !self.kit.studio.available(pen),
            Action::Letter(ch) => !Alphabet::accepts(ch),
            _ => false,
        } {
            return Ok(());
        }
        if !matches!(action, Action::Recent) {
            self.kit.showing_color = false;
        }
        match action {
            Action::More | Action::Search => {
                self.studio.search_requested = matches!(action, Action::Search);
                self.studio.page = super::studio::Page::Menu;
            }
            Action::Shortcuts => self.studio.page = super::studio::Page::Keys,
            Action::Library => self.begin_library(),
            Action::Group(PenGroup::Letters) | Action::Alphabet(_) => {
                if let Action::Alphabet(alphabet) = action {
                    self.studio.alphabet = alphabet;
                }
                self.set_pen_group(PenGroup::Letters);
                // A tap on the paper after switching tabs must never run the old tool.
                let set = self.studio.alphabet.chars();
                if !self.kit.letter.is_some_and(|ch| set.contains(ch))
                    && let Some(first) = set.chars().next()
                {
                    self.choose_letter(app, first)?;
                }
            }
            Action::Group(group) => self.set_pen_group(group),
            Action::Letter(ch) => {
                self.choose_letter(app, ch)?;
                self.studio.remember_tool(Item::Letter(ch));
            }
            Action::StarLetter => {
                if let Some(ch) = self.kit.letter {
                    self.studio.toggle_letter(ch)?;
                }
            }
            Action::Unmask => {
                self.kit.studio.stencil = None;
                self.kit.apply(app)?;
            }
            Action::Recent => self.kit.showing_color = !self.kit.showing_color,
            Action::Custom(rgb) => {
                self.kit.color(COLORS.iter().position(|&c| c == rgb).unwrap_or(self.kit.shade));
                if COLORS[self.kit.shade] != rgb {
                    self.kit.mixed = Some(rgb);
                }
                self.kit.apply(app)?;
                self.remember_color(app);
            }
            Action::Picker => {
                self.open_picker(app, ctx)?;
            }
            Action::Home => self.go_home(app)?,
            Action::Export => self.open_export(app, ctx)?,
            Action::Magic => self.kit.magic_open = true,
            Action::Mix(command) => {
                if command == super::mix::Command::Start {
                    self.begin_color_preview(app, ctx)?;
                }
                let applied = self.kit.mix(command);
                if !self.kit.mixing() {
                    self.end_color_preview();
                }
                if applied {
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
                self.select_brush(app, pen)?;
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
        let mut pane = layout.workspace(&self.kit);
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
        // Fill and effect brushes read raw input, outside egui's click capture.
        if self.kit.shelf.dragging {
            return;
        }
        if let Some(ch) = self.kit.letter {
            // A stylus flipped to the eraser has already been handled by canvas_view.
            if self.error.is_none() && app.ui.tool == crate::state::Tool::PaintBucket && app.live_stroke.is_none() {
                let before = app.session.active().map(|st| st.revision);
                if let Err(error) = letters::paint(app, &surface, rect, ch, self.kit.rgb(), self.kit.width()) {
                    self.error = Some(error);
                } else if before != app.session.active().map(|st| st.revision) {
                    self.studio.remember_tool(Item::Letter(ch));
                }
            }
            return;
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
        if i == 0 && ui.ctx().memory(|m| m.focused().is_none()) {
            choice.request_focus();
        }
        if choice.clicked() {
            return Some(i == 1);
        }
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
        if self.kit.mixing() {
            self.studio.queued.clear();
            return None;
        }
        let mut selected = None;
        if self.studio.queued.is_empty() {
            let key = self.studio.key.take();
            return self.navigate(ui, l, key, false, true);
        }
        while let Some((key, reverse)) = self.studio.queued.pop_front() {
            let last = self.studio.queued.is_empty();
            selected = self.navigate(ui, l, Some(key), reverse, last);
            if selected.is_some() {
                break;
            }
        }
        selected
    }
    fn navigate(&mut self, ui: &Ui, l: &Layout, key: Option<egui::Key>, reverse: bool, paint: bool) -> Option<Action> {
        use egui::Key::*;
        match key {
            Some(K) => return Some(Action::Search),
            Some(Questionmark) => return Some(Action::Shortcuts),
            Some(Num1) => return Some(Action::Width(0)),
            Some(Num2) => return Some(Action::Width(1)),
            Some(Num3) => return Some(Action::Width(2)),
            _ => {}
        }
        if key == Some(Tab) {
            let group = if reverse { self.studio.focus.map_or(3, |(g, _)| (g + 3) % 4) } else { self.studio.focus.map_or(0, |(g, _)| (g + 1) % 4) };
            // On first Tab an empty shelf leads to its category controls.
            // Subsequent Tab presses must still reach colours and widths.
            let group = if group == 0 && !reverse && self.studio.focus.is_some() && self.studio.shelf_items(&self.kit).is_empty() { 1 } else { group };
            self.studio.focus = Some((group, if group == 0 { self.kit.shelf.first } else { 0 }));
        }
        let (mut group, mut index) = self.studio.focus?;
        let items = self.studio.shelf_items(&self.kit);
        // If a category is empty, focus its filter so the next arrow can
        // immediately reach another group instead of landing on a missing pen.
        if group == 0 && items.is_empty() {
            group = 3;
            index = 12 + self.studio.category as usize;
        }
        let tabs = if self.studio.category == PenGroup::Letters { Alphabet::ALL.len() } else { 0 };
        let alphabet_start = 12 + PenGroup::ALL.len();
        let status = alphabet_start + tabs;
        let commands = status + usize::from(self.kit.studio.stencil.is_some()) + 2;
        let (count, columns) = [(items.len() as isize, l.columns()), (56, 4), (3, 3), (commands as isize, commands)][group];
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
        if group == 0 {
            self.kit.shelf.first = l.clamp_start(self.kit.shelf.first, items.len());
            if index < self.kit.shelf.first {
                self.kit.shelf.first = l.clamp_start(index, items.len());
            } else if index >= self.kit.shelf.first + l.slots() {
                self.kit.shelf.first = l.clamp_start(index + l.columns() - l.slots(), items.len());
            }
        }
        let (r, action) = match group {
            0 => {
                let action = match *items.get(index)? {
                    Item::Brush(pen) => Action::Tool(pen),
                    Item::Letter(ch) => Action::Letter(ch),
                };
                (l.tool(index - self.kit.shelf.first), action)
            }
            1 => (l.color(index), Action::Color(index)),
            2 => (l.width(index), Action::Width(index)),
            _ => match index {
                0 => (l.home(), Action::Home),
                1 => (l.header(0), Action::Gallery),
                2 => (l.header(1), Action::Undo),
                3 => (l.header(2), Action::Redo),
                4 => (l.focus(), Action::Focus),
                5 => (l.magic(), if self.kit.letter.is_some() { Action::StarLetter } else { Action::Magic }),
                6 => (l.more(), Action::More),
                7 => (l.picker(), Action::Picker),
                8 => (l.mix(), Action::Mix(super::mix::Command::Start)),
                9 => (l.replay(), Action::Replay),
                10 => (l.export(), Action::Export),
                11 => (l.library(), Action::Library),
                i if i < alphabet_start => (l.category(i - 12), Action::Group(PenGroup::ALL[i - 12])),
                i if i < status => (l.alphabet(i - alphabet_start), Action::Alphabet(Alphabet::ALL[i - alphabet_start])),
                i if i == status && self.kit.studio.stencil.is_some() => (l.tool_status(), Action::Unmask),
                i if i == count as usize - 2 => (l.sample(), Action::Recent),
                _ => (l.header(3), Action::Print),
            },
        };
        let needs_tools = group == 0 || group == 3 && (index == 5 || (11..commands - 2).contains(&index));
        let needs_palette = group == 1 || group == 3 && (matches!(index, 7 | 8) || index == count as usize - 2);
        if key.is_none() && ((needs_tools && (self.kit.focused || self.kit.hide_tools)) || (needs_palette && (self.kit.focused || self.kit.hide_palette))) {
            self.studio.focus = None;
            return None;
        }
        if needs_tools {
            self.kit.focused = false;
            self.kit.hide_tools = false;
        }
        if needs_palette {
            self.kit.focused = false;
            self.kit.hide_palette = false;
            if group == 1 {
                self.kit.showing_color = false;
            }
        }
        let accepting = matches!(key, Some(Enter | Space));
        if !paint {
            return accepting.then_some(action);
        }
        ui.painter().rect_stroke(r, 5., (4., INK), StrokeKind::Inside);
        ui.painter().rect_stroke(r.shrink(1.), 5., (2., SUN), StrokeKind::Inside);
        if let Action::Letter(ch) = action {
            controls::magnify(ui, r, &ch.to_string());
        } else {
            controls::magnify(ui, r, action.label(&self.kit));
        }
        accepting.then_some(action)
    }
}
