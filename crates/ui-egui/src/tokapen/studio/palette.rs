use super::*;
impl State {
    fn colors_path(&self, app: &PhotocraftApp) -> Option<PathBuf> {
        let name = app.session.active()?.path.as_deref()?;
        if !self.store.contains_art(name) {
            return None;
        }
        Some(std::path::Path::new(name).parent()?.join("colors.json"))
    }
    pub(super) fn load_colors(&mut self, app: &PhotocraftApp) {
        self.studio.recent = self
            .colors_path(app)
            .filter(|p| p.symlink_metadata().is_ok_and(|m| m.is_file()))
            .and_then(|p| photocraft_format::read_file_limited(&p, 512).ok())
            .and_then(|v| serde_json::from_slice::<Vec<[u8; 3]>>(&v).ok())
            .unwrap_or_default();
        self.studio.recent.truncate(8);
    }
    pub(in crate::tokapen) fn remember_color(&mut self, app: &PhotocraftApp) {
        let color = self.kit.rgb();
        self.studio.recent.retain(|&c| c != color);
        self.studio.recent.insert(0, color);
        self.studio.recent.truncate(8);
        self.persist_colors(app);
    }
    pub(in crate::tokapen) fn persist_colors(&self, app: &PhotocraftApp) {
        if !self.studio.recent.is_empty()
            && let Some(p) = self.colors_path(app)
            && let Ok(bytes) = serde_json::to_vec(&self.studio.recent)
        {
            let _ = photocraft_format::atomic_write_no_follow(&p, &bytes);
        }
    }
    pub(in crate::tokapen) fn begin_color_preview(&mut self, app: &PhotocraftApp, ctx: &egui::Context) -> Result<(), String> {
        let doc = &app.session.active().ok_or("かみを えらんでね")?.doc;
        self.studio.preview = Some(texture(ctx, doc));
        self.studio.color_rails = Some((self.kit.focused, self.kit.hide_tools, self.kit.hide_palette));
        if self.kit.focused {
            self.kit.hide_tools = true;
            self.kit.focused = false;
        }
        self.kit.hide_palette = false;
        self.kit.showing_color = false;
        Ok(())
    }
    pub(in crate::tokapen) fn end_color_preview(&mut self) {
        self.studio.preview = None;
        if let Some((focused, tools, palette)) = self.studio.color_rails.take() {
            self.kit.focused = focused;
            self.kit.hide_tools = tools;
            self.kit.hide_palette = palette;
        }
    }
    // The canvas is inert during a color choice. Draw its snapshot with the
    // same fit and zoom anchor, including any row above a zoomed sheet.
    pub(in crate::tokapen) fn color_preview(&self, app: &PhotocraftApp, ui: &Ui, layout: &screen::Layout) -> Option<(Rect, Rect)> {
        let tex = self.studio.preview.as_ref()?;
        let size = app.session.active()?.doc.size;
        let mut pane = layout.workspace(&self.kit);
        if self.studio.zoom.is_some() || self.color_layer(app) || self.studio.grid {
            pane.set_top(pane.top() + (46. * layout.scale).max(32.));
        }
        let (paper, _, _) = self.paper_transform(pane, layout.scale, size.width as f32, size.height as f32);
        let painter = ui.painter().with_clip_rect(pane);
        painter.rect_filled(paper, 0., Color32::WHITE);
        painter.image(tex.id(), paper, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
        Some((paper, pane))
    }
    pub(in crate::tokapen) fn open_picker(&mut self, app: &PhotocraftApp, ctx: &egui::Context) -> Result<(), String> {
        let doc = &app.session.active().ok_or("かみを えらんでね")?.doc;
        if u64::from(doc.size.width) * u64::from(doc.size.height) > 16_000_000 {
            return Err("おおきすぎるよ".into());
        }
        let (_, pixels) = photocraft_engine::selection_cmds::sample_rgba8(&app.session, true).map_err(|_| "いろを よめなかったよ")?;
        self.begin_color_preview(app, ctx)?;
        self.studio.pixels = pixels;
        self.studio.sample = None;
        self.studio.page = Page::Picker;
        Ok(())
    }
    pub(super) fn pick_color(&mut self, app: &mut PhotocraftApp, ui: &Ui) -> Result<(), String> {
        let layout = screen::Layout::new(ui.max_rect()).handed(self.studio.settings.left);
        let s = layout.scale;
        if screen::named_button(ui, layout.mix(), "もどる", Color32::WHITE, false, "picker.cancel").clicked() {
            self.end_color_preview();
            self.studio.reset();
            return Ok(());
        }
        let mut picked = None;
        if let Some((r, pane)) = self.color_preview(app, ui, &layout) {
            let visible = r.intersect(pane);
            let response = ui.interact(visible, ui.scope_id().with("eyedropper"), egui::Sense::click_and_drag());
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()).filter(|&p| visible.contains(p)) {
                let uv = (pos - r.min) / r.size();
                let size = app.session.active().ok_or("かみを えらんでね")?.doc.size;
                let (w, h) = (size.width as usize, size.height as usize);
                let (x, y) = ((uv.x * w as f32) as usize, (uv.y * h as f32) as usize);
                let pixel = |x: usize, y: usize| self.studio.pixels.get(y.min(h - 1) * w + x.min(w - 1)).copied().unwrap_or([255; 4]);
                let [r, g, b, _] = pixel(x, y);
                let at = pane.shrink(62_f32.min(pane.width().min(pane.height()) * 0.4)).clamp(pos - vec2(0., 78.));
                for dy in 0..9 {
                    for dx in 0..9 {
                        let [a, b, c, _] = pixel((x + dx).saturating_sub(4), (y + dy).saturating_sub(4));
                        ui.painter().rect_filled(
                            Rect::from_center_size(at + vec2(dx as f32 - 4., dy as f32 - 4.) * 9., vec2(9., 9.)),
                            0.,
                            Color32::from_rgb(a, b, c),
                        );
                    }
                }
                ui.painter().rect_stroke(Rect::from_center_size(at, vec2(10., 10.)), 0., (2., screen::SUN), egui::StrokeKind::Outside);
                ui.painter().circle(at + vec2(0., 45.), 13., Color32::from_rgb(r, g, b), (2., screen::INK));
                if response.clicked() || response.drag_stopped() {
                    picked = Some([r, g, b]);
                }
            }
        }
        if let Some(rgb) = picked {
            self.studio.sample = Some(rgb);
        }
        let sample = layout.sample();
        ui.painter().rect_filled(sample, 8, Color32::WHITE);
        if let Some(color) = self.studio.sample {
            for (i, [r, g, b]) in [self.kit.rgb(), color].into_iter().enumerate() {
                ui.painter().circle(sample.center() + vec2(-37. + i as f32 * 74., 0.) * s, 17. * s, Color32::from_rgb(r, g, b), (1.5, screen::INK));
            }
            ui.painter().text(sample.center(), Align2::CENTER_CENTER, "→", FontId::proportional(18. * s), screen::INK);
            if screen::named_button(ui, layout.picker(), "この色にする", screen::SUN, true, "picker.accept").clicked() {
                self.end_color_preview();
                self.studio.reset();
                return self.dispatch(app, ui.ctx(), screen::Action::Custom(color));
            }
        } else {
            ui.painter().text(
                sample.center(),
                Align2::CENTER_CENTER,
                if self.kit.kana { "えから いろをひろう" } else { "絵から色を拾う" },
                FontId::proportional(14. * s),
                screen::INK,
            );
        }
        for (i, &[r, g, b]) in self.studio.recent.iter().enumerate() {
            let btn = layout.recent(i);
            let c = btn.center();
            let chosen = self.studio.sample == Some([r, g, b]);
            let response = screen::state_hit(ui, btn, &format!("picker.recent.{i}"), &format!("つかった いろ {}", i + 1), true, Some(chosen));
            ui.painter().rect_filled(btn, 6, if chosen || response.has_focus() { screen::SELECTED } else { Color32::WHITE });
            ui.painter().circle(c, (btn.width().min(btn.height()) * 0.34).min(21. * s), Color32::from_rgb(r, g, b), (2., screen::INK));
            if response.clicked() {
                self.studio.sample = Some([r, g, b]);
            }
        }
        Ok(())
    }
}
