use super::*;
use crate::tokapen::gallery::thumbnail;
use egui::{Sense, Stroke, StrokeKind};
use std::time::Duration;

pub(super) struct Player {
    frames: Vec<TextureHandle>,
    index: usize,
    next: f64,
}

impl Book {
    // Escape goes back one level. Only the book's root can release the project and its undo stack.
    pub(in crate::tokapen) fn cancel(&mut self) -> bool {
        if let Some(work) = &self.worker {
            work.cancel.store(true, Ordering::Release);
        } else if self.fullscreen {
            self.fullscreen = false;
        } else if let Some(player) = self.player.take() {
            self.select(player.index);
        } else if self.edit.is_some() {
            self.edit = None;
        } else if self.message.is_some() {
            self.message = None;
        } else if self.confirm {
            self.confirm = false;
        } else if self.picking {
            self.picking = false;
        } else if self.drag.is_some() {
            self.drag = None;
        } else if self.folded {
            self.folded = false;
        } else {
            return true;
        }
        false
    }

    pub(super) fn ui(&mut self, ui: &mut Ui, paths: &Paths, store: &mut Store, exporter: &mut Exporter, current: Option<&str>, still: bool) -> ResultOf<bool> {
        ui.visuals_mut().override_text_color = Some(INK);
        if self.busy() {
            self.progress(ui);
            return Ok(false);
        }
        if self.fullscreen {
            let r = ui.max_rect();
            ui.painter().rect_filled(r, 0., Color32::from_rgb(23, 43, 55));
            if let Some(texture) = &self.preview {
                paint(ui, texture, r.shrink(14.), Color32::WHITE);
            }
            if ui.interact(r, ui.make_persistent_id("book-full"), Sense::click()).clicked() {
                self.fullscreen = false;
            }
            return Ok(false);
        }
        if self.player.is_some() {
            self.play(ui, still);
            return Ok(false);
        }
        if let Some(msg) = self.message {
            ui.horizontal(|ui| {
                ui.label(RichText::new(msg).size(17.).color(INK));
                if button(ui, "とじる", false) {
                    self.message = None;
                }
            });
        }
        if self.edit.is_some() {
            self.edit_page(ui, paths)?;
            return Ok(false);
        }
        let mut done = false;
        ui.horizontal_wrapped(|ui| {
            done = button(ui, "もどる", false);
            for (tab, label) in [(Tab::Book, "えほん"), (Tab::Movie, "ぱらぱら"), (Tab::Shelf, "てんじだな")] {
                if button(ui, label, self.tab == tab) && self.tab != tab {
                    self.tab = tab;
                    self.undo.clear();
                    self.select(0);
                    self.picking = self.len() == 0;
                    self.gallery_start = 0;
                }
            }
            if button(ui, if self.tab == Tab::Shelf { "かざる" } else { "さくひんを えらぶ" }, self.picking) {
                self.picking = !self.picking;
                self.confirm = false;
            }
        });
        if done {
            return Ok(true);
        }
        ui.add_space(6.);
        if self.picking {
            self.pick(ui, paths, store, current)?;
            return Ok(false);
        }
        let Some(mut page) = self.current() else {
            ui.label("さくひんを えらんでね");
            if !self.undo.is_empty() && button(ui, "もとにもどす", false) {
                self.undo(paths)?;
            }
            return Ok(false);
        };
        if self.confirm {
            ui.label(format!("{} まいの えほんを PDF にする？　A4 よこ", self.len()));
            if button(ui, "やめる", false) {
                self.confirm = false;
            }
            if button(ui, "えほんを つくる", true) {
                let cancel = Arc::new(AtomicBool::new(false));
                let flag = cancel.clone();
                let paths = paths.clone();
                let pages = self.pages().to_vec();
                let worker =
                    std::thread::Builder::new().name("tokapen-book".into()).spawn(move || files::publish(&paths, &pages, &flag)).map_err(|_| FAILED)?;
                self.confirm = false;
                self.worker = Some(Work { cancel, worker });
            }
            return Ok(false);
        }
        if self.order_controls(ui, paths)? {
            return Ok(false);
        }
        if self.tab == Tab::Shelf && self.shelf_strip(ui, store) {
            return Ok(false);
        }
        if self.preview.is_none() && !self.missing {
            match paths.render(&page) {
                Ok(img) => self.preview = Some(art::texture(ui.ctx(), &img)),
                Err(_) => self.missing = true,
            }
        }
        if self.missing {
            ui.label("この えは ひらけないよ。ほかの えを えらんでね");
            return Ok(false);
        }
        ui.horizontal_wrapped(|ui| -> ResultOf<()> {
            match self.tab {
                Tab::Book => {
                    for (border, label) in [(Border::None, "わくなし"), (Border::White, "しろい がく"), (Border::Flowers, "おはな")] {
                        if button(ui, label, page.border == border) {
                            page.border = border;
                        }
                    }
                    if button(ui, "おりたたみカード", page.card) {
                        page.card = !page.card;
                    }
                    if page.card {
                        if button(ui, "おりせん", page.fold) {
                            page.fold = !page.fold;
                        }
                        if button(ui, "おったら", self.folded) {
                            self.folded = !self.folded;
                        }
                    }
                }
                Tab::Movie => {
                    if button(ui, "まえを うすく", self.onion) {
                        self.onion = !self.onion;
                    }
                    if button(ui, "こまを ふやす", false) {
                        if self.len() >= FRAMES {
                            return Err("12 まいまで だよ");
                        }
                        let mut next = self.project.clone();
                        next.slides.insert(self.index + 1, page.clone());
                        self.commit(paths, next, self.index + 1)?;
                        return Ok(());
                    }
                    if button(ui, "しろい こま", false) {
                        if self.len() >= FRAMES {
                            return Err("12 まいまで だよ");
                        }
                        let mut next = self.project.clone();
                        let mut blank = Page::new(&page.source);
                        blank.copy = Some(files::store_image(&paths.root, &art::white(1754, 1240))?);
                        next.slides.insert(self.index + 1, blank);
                        self.commit(paths, next, self.index + 1)?;
                        return Ok(());
                    }
                    if self.len() >= 2 && button(ui, if still { "こまおくり" } else { "さいせい" }, true) {
                        let mut frames = Vec::new();
                        for slide in self.pages() {
                            frames.push(art::texture(ui.ctx(), &paths.render(slide)?));
                        }
                        self.player = Some(Player { frames, index: 0, next: ui.input(|i| i.time) + 0.5 });
                    }
                }
                Tab::Shelf => {
                    if button(ui, "おおきく みる", true) {
                        self.fullscreen = true;
                    }
                }
            }
            Ok(())
        })
        .inner?;
        if self.current().as_ref() != Some(&page) {
            // Only book decoration controls mutate this local page.
            if self.tab == Tab::Book {
                self.change(paths, page)?;
            }
            return Ok(false);
        }
        ui.horizontal_wrapped(|ui| -> ResultOf<()> {
            if self.tab != Tab::Shelf {
                for (label, typing, back) in [("もじ", true, false), ("てがき", false, false), ("うらに かく", false, true)] {
                    if (!back || page.card) && button(ui, label, false) {
                        let source = if back { paths.back(&page)? } else { paths.front(&page)? };
                        let onion = self.onion_texture(ui.ctx(), paths)?;
                        self.edit = Some(edit::Editor::new(ui.ctx(), source, typing, back, onion));
                    }
                }
            }
            if button(ui, "かきだす", false) {
                let raster = paths.render(&page)?;
                let texture = art::texture(ui.ctx(), &raster);
                exporter.open_image(raster, texture, page.card);
            }
            if self.tab == Tab::Book && page.card {
                ui.label("A4 よこ　まんなかで やまおり");
            }
            if self.tab == Tab::Book && button(ui, "えほん PDF", true) {
                self.confirm = true;
            }
            Ok(())
        })
        .inner?;
        let onion = self.onion_texture(ui.ctx(), paths)?;
        let rect = ui.available_rect_before_wrap().shrink(10.);
        if let Some(texture) = &self.preview {
            if self.folded && page.card {
                // Show both upright faces as they are seen after the mountain fold.
                let center = rect.center().x;
                let left = Rect::from_min_max(rect.min, egui::pos2(center - 5., rect.bottom()));
                let right = left.translate(vec2(left.width() + 10., 0.));
                for (side, uv, label) in [
                    (left, Rect::from_min_max(egui::pos2(0., 0.5), egui::pos2(1., 1.)), "おもて"),
                    (right, Rect { min: egui::pos2(1., 0.5), max: egui::Pos2::ZERO }, "うら"),
                ] {
                    let box_rect = fit(vec2(3508., 1240.), side);
                    ui.painter().image(texture.id(), box_rect, uv, Color32::WHITE);
                    ui.painter().text(box_rect.center_top() - vec2(0., 14.), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(16.), INK);
                }
            } else {
                let paper = paint(ui, texture, rect, Color32::WHITE);
                if let Some(previous) = onion {
                    paint(ui, &previous, paper, Color32::WHITE.gamma_multiply(0.22));
                }
                if self.tab == Tab::Shelf && ui.interact(paper, ui.make_persistent_id("show-work"), Sense::click()).clicked() {
                    self.fullscreen = true;
                }
            }
        }
        Ok(false)
    }

    fn onion_texture(&mut self, ctx: &Context, paths: &Paths) -> ResultOf<Option<TextureHandle>> {
        if self.tab != Tab::Movie || !self.onion || self.index == 0 {
            return Ok(None);
        }
        if self.previous.is_none() {
            let prev = self.pages().get(self.index - 1).ok_or(FAILED)?;
            self.previous = Some(art::texture(ctx, &paths.render(prev)?));
        }
        Ok(self.previous.clone())
    }

    fn shelf_strip(&mut self, ui: &mut Ui, store: &mut Store) -> bool {
        let count = ((ui.available_width() / 102.) as usize).clamp(1, 10);
        let start = self.index / count * count;
        let mut chosen = None;
        ui.horizontal(|ui| {
            for (i, id) in self.project.shelf.iter().enumerate().skip(start).take(count) {
                let (box_rect, response) = ui.allocate_exact_size(vec2(90., 64.), Sense::click());
                let label = format!("てんじ {}", i + 1);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
                ui.painter().rect(
                    box_rect,
                    5.,
                    Color32::WHITE,
                    Stroke::new(if i == self.index { 4. } else { 1. }, if i == self.index { SUN } else { INK }),
                    StrokeKind::Inside,
                );
                if let Some(entry) = store.entries.iter_mut().find(|entry| entry.dir.file_name().and_then(|name| name.to_str()) == Some(id.as_str())) {
                    if !entry.tried {
                        entry.preview = thumbnail(ui.ctx(), &entry.dir.join("thumb.png"));
                        entry.tried = true;
                    }
                    if let Some(texture) = &entry.preview {
                        paint(ui, texture, box_rect.shrink(5.), Color32::WHITE);
                    }
                }
                if response.clicked() {
                    chosen = Some(i);
                }
            }
        });
        if let Some(i) = chosen {
            self.select(i);
            true
        } else {
            false
        }
    }

    fn pick(&mut self, ui: &mut Ui, paths: &Paths, store: &mut Store, current: Option<&str>) -> ResultOf<()> {
        let columns = ((ui.available_width() / 180.) as usize).clamp(1, 4);
        let count = columns * 2;
        let total = store.entries.len();
        ui.horizontal_wrapped(|ui| -> ResultOf<()> {
            if let Some(id) = current
                && button(ui, if self.tab == Tab::Movie && self.len() == 0 { "いまの えから 2こま" } else { "いまの え" }, true)
            {
                self.add(paths, id)?;
            }
            if self.len() > 0 && button(ui, "えらび おわり", true) {
                self.picking = false;
            }
            if self.tab == Tab::Book {
                ui.label(format!("{} まい　ならべたい じゅんに おしてね", self.len()));
            }
            if self.gallery_start > 0 && button(ui, "まえ", false) {
                self.gallery_start = self.gallery_start.saturating_sub(count);
            }
            if self.gallery_start + count < total && button(ui, "つぎ", false) {
                self.gallery_start += count;
            }
            Ok(())
        })
        .inner?;
        if total == 0 {
            ui.label("えを かいてから またきてね");
        }
        let w = (ui.available_width() / columns as f32 - 14.).clamp(60., 260.);
        let h = (ui.available_height() / 2. - 12.).clamp(52., 210.).min(w * 0.82);
        let mut picked = None;
        for row in 0..2 {
            ui.horizontal(|ui| {
                let start = self.gallery_start + columns * row;
                for (i, entry) in store.entries.iter_mut().enumerate().skip(start).take(columns) {
                    if !entry.tried {
                        entry.tried = true;
                        entry.preview = thumbnail(ui.ctx(), &entry.dir.join("thumb.png"));
                    }
                    let (r, hit) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                    let label = format!("さくひん {}", i + 1);
                    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
                    ui.painter().rect(r, 8., Color32::WHITE, Stroke::new(if hit.hovered() { 3. } else { 1. }, INK), StrokeKind::Inside);
                    if let Some(texture) = &entry.preview {
                        let mut box_rect = r.shrink(6.);
                        box_rect.max.y -= 22.;
                        paint(ui, texture, box_rect, Color32::WHITE);
                    }
                    ui.painter().text(r.center_bottom() - vec2(0., 15.), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(16.), INK);
                    if self.tab == Tab::Book
                        && let Some(id) = entry.dir.file_name().and_then(|n| n.to_str())
                        && let Some(pos) = self.project.pages.iter().position(|p| p.source == id)
                    {
                        let badge = r.min + vec2(20., 20.);
                        ui.painter().circle_filled(badge, 16., SUN);
                        ui.painter().text(badge, egui::Align2::CENTER_CENTER, (pos + 1).to_string(), egui::FontId::proportional(16.), INK);
                    }
                    if hit.clicked() {
                        picked = entry.dir.file_name().and_then(|n| n.to_str()).map(str::to_owned);
                    }
                }
            });
        }
        if let Some(id) = picked {
            self.add(paths, &id)?;
            // Keep the chooser open so several pictures can be selected in sequence.
            self.picking = self.tab == Tab::Book;
        }
        Ok(())
    }

    fn order_controls(&mut self, ui: &mut Ui, paths: &Paths) -> ResultOf<bool> {
        let n = self.len();
        let i = self.index;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| -> ResultOf<()> {
            if button(ui, "まえ", false) {
                self.select((i + n - 1) % n);
                changed = true;
            }
            ui.label(format!("{} / {}", i + 1, n));
            if button(ui, "つぎ", false) {
                self.select((i + 1) % n);
                changed = true;
            }
            for (label, to) in [("← いどう", i.saturating_sub(1)), ("いどう →", i + 1)] {
                if button(ui, label, false) {
                    self.move_to(paths, i, to)?;
                    changed = true;
                }
            }
            if self.tab == Tab::Book && button(ui, "ひょうしにする", i == 0) {
                self.move_to(paths, i, 0)?;
                changed = true;
            }
            if button(ui, if self.tab == Tab::Shelf { "おろす" } else { "はずす" }, false) {
                self.remove(paths)?;
                changed = true;
            }
            if !self.undo.is_empty() && button(ui, "もとにもどす", false) {
                self.undo(paths)?;
                changed = true;
            }
            Ok(())
        })
        .inner?;
        if changed {
            return Ok(true);
        }
        let max = ((ui.available_width() / 47.) as usize).max(1);
        let start = i / max * max;
        ui.horizontal(|ui| -> ResultOf<()> {
            for index in start..(start + max).min(n) {
                let hit = ui.add(
                    egui::Button::new(RichText::new((index + 1).to_string()).color(INK).strong())
                        .fill(if i == index { SUN } else { Color32::WHITE })
                        .min_size(vec2(35., 32.))
                        .sense(Sense::click_and_drag()),
                );
                if hit.clicked() {
                    self.select(index);
                    changed = true;
                }
                if hit.drag_started() {
                    self.drag = Some(index);
                }
                if hit.contains_pointer()
                    && ui.input(|v| v.pointer.primary_released())
                    && let Some(src) = self.drag.take()
                {
                    self.move_to(paths, src, index)?;
                    changed = true;
                }
            }
            Ok(())
        })
        .inner?;
        if !ui.input(|v| v.pointer.primary_down()) {
            self.drag = None;
        }
        Ok(changed)
    }

    fn play(&mut self, ui: &mut Ui, still: bool) {
        let Some(player) = &mut self.player else { return };
        let now = ui.input(|i| i.time);
        let mut stop = false;
        ui.horizontal_wrapped(|ui| {
            stop = button(ui, "とめる", true);
            if button(ui, "まえ", false) {
                player.index = (player.index + player.frames.len() - 1) % player.frames.len();
            }
            if button(ui, "つぎ", false) {
                player.index = (player.index + 1) % player.frames.len();
            }
            if !still {
                for (index, name) in ["ゆっくり", "ふつう", "はやい"].into_iter().enumerate() {
                    if button(ui, name, self.speed == index) {
                        self.speed = index;
                    }
                }
            }
            ui.label(format!("{} / {}", player.index + 1, player.frames.len()));
        });
        if !still {
            if now >= player.next {
                player.index = (player.index + 1) % player.frames.len();
                player.next = now + [0.7, 0.35, 0.15][self.speed];
            }
            ui.ctx().request_repaint_after(Duration::from_secs_f64((player.next - now).max(0.01)));
        }
        paint(ui, &player.frames[player.index], ui.available_rect_before_wrap().shrink(8.), Color32::WHITE);
        if stop {
            let index = player.index;
            self.player = None;
            self.select(index);
        }
    }

    fn progress(&mut self, ui: &mut Ui) {
        let Some(work) = &self.worker else { return };
        ui.label("えほんを つくっているよ");
        ui.spinner();
        if button(ui, "やめる", false) {
            work.cancel.store(true, Ordering::Release);
        }
        if work.worker.is_finished() {
            if let Some(work) = self.worker.take() {
                self.message = Some(match work.worker.join() {
                    Ok(Ok(_)) => "できたよ。exports に あるよ",
                    Ok(Err(_)) if work.cancel.load(Ordering::Acquire) => "やめたよ",
                    Ok(Err(msg)) => msg,
                    Err(_) => "おとなと たしかめてね",
                });
            }
        }
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
}
