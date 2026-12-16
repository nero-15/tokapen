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
    pub(in crate::tokapen) fn open_picker(&mut self, app: &PhotocraftApp, ctx: &egui::Context) -> Result<(), String> {
        let doc = &app.session.active().ok_or("かみを えらんでね")?.doc;
        if u64::from(doc.size.width) * u64::from(doc.size.height) > 16_000_000 {
            return Err("おおきすぎるよ".into());
        }
        let (_, pixels) = photocraft_engine::selection_cmds::sample_rgba8(&app.session, true).map_err(|_| "いろを よめなかったよ")?;
        self.studio.preview = Some(texture(ctx, doc));
        self.studio.pixels = pixels;
        self.studio.page = Page::Picker;
        Ok(())
    }
    pub(super) fn pick_color(&mut self, app: &mut PhotocraftApp, ui: &Ui) -> Result<(), String> {
        if top(ui, "いろを ひろおう") {
            self.studio.reset();
            return Ok(());
        }
        let area = ui.max_rect();
        let mut picked = None;
        if let Some(tex) = &self.studio.preview {
            let r = preview(ui, tex, area.shrink2(vec2(10., 108.)));
            let response = ui.interact(r, ui.scope_id().with("eyedropper"), egui::Sense::click_and_drag());
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()).filter(|&p| r.contains(p)) {
                let uv = (pos - r.min) / r.size();
                let size = app.session.active().ok_or("かみを えらんでね")?.doc.size;
                let (w, h) = (size.width as usize, size.height as usize);
                let (x, y) = ((uv.x * w as f32) as usize, (uv.y * h as f32) as usize);
                let pixel = |x: usize, y: usize| self.studio.pixels.get(y.min(h - 1) * w + x.min(w - 1)).copied().unwrap_or([255; 4]);
                let [r, g, b, _] = pixel(x, y);
                let at = area.shrink(52.).clamp(pos - vec2(0., 78.));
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
        if !self.studio.recent.is_empty() {
            ui.painter().text(area.center_bottom() - vec2(0., 85.), Align2::CENTER_CENTER, "つかった いろ", FontId::proportional(17.), screen::INK);
        }
        let step = (area.width() / 8.).min(72.);
        for (i, &[r, g, b]) in self.studio.recent.iter().enumerate() {
            let c = area.center_bottom() + vec2((i as f32 - 3.5) * step, -40.);
            let btn = Rect::from_center_size(c, vec2(step - 4., 55.));
            let response = ui.interact(btn, ui.scope_id().with(("recent", i)), egui::Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("つかった いろ {}", i + 1)));
            ui.painter().circle(c, (step * 0.39).min(26.), Color32::from_rgb(r, g, b), (2., screen::INK));
            if response.clicked() {
                picked = Some([r, g, b]);
            }
        }
        if let Some(rgb) = picked {
            self.kit.color(self.kit.shade);
            self.kit.mixed = Some(rgb);
            self.kit.apply(app)?;
            self.remember_color(app);
            self.studio.reset();
        }
        Ok(())
    }
}
