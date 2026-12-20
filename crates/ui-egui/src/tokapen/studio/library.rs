//! Preview a pen without changing the foreground, the paper, or undo history.
use super::*;
use crate::tokapen::model::{EFFECTS, Kit, PenGroup, TOOLS};
use screen::{EDGE, INK, SELECTED, SUN, magic, pen_name};

impl Studio {
    pub(in crate::tokapen) fn shelf_items(&self, kit: &Kit) -> Vec<Item> {
        match self.category {
            PenGroup::Letters => self.alphabet.chars().chars().map(Item::Letter).collect(),
            PenGroup::Recent => self.recent_tools.iter().copied().filter(|item| !matches!(item, Item::Brush(pen) if !kit.studio.available(*pen))).collect(),
            PenGroup::Favorites => self.settings.favorite_letters.chars().map(Item::Letter).chain(self.pens(kit).into_iter().map(Item::Brush)).collect(),
            _ => self.pens(kit).into_iter().map(Item::Brush).collect(),
        }
    }

    pub(in crate::tokapen) fn pens(&self, kit: &Kit) -> Vec<Pen> {
        let mut pens = match self.category {
            PenGroup::Basic => TOOLS.to_vec(),
            PenGroup::Effects => {
                // Keep the glowing brushes together with stars and sparkles.
                let mut effects = EFFECTS.to_vec();
                effects.sort_by_key(|pen| matches!(pen, Pen::Neon | Pen::Stardust | Pen::Pearl));
                effects.extend([Pen::Star, Pen::Dots, Pen::Confetti, Pen::Rainbow]);
                effects
            }
            PenGroup::Recent => self
                .recent_tools
                .iter()
                .filter_map(|item| match item {
                    Item::Brush(pen) => Some(*pen),
                    Item::Letter(_) => None,
                })
                .collect(),
            PenGroup::Letters => vec![],
            PenGroup::Favorites => self.settings.favorites.clone(),
            PenGroup::All => TOOLS.iter().chain(&EFFECTS).copied().collect(),
        };
        pens.retain(|&pen| kit.studio.available(pen));
        // Show the matching scratch tool and its eraser first on black paper.
        if matches!(self.category, PenGroup::All | PenGroup::Effects) && kit.studio.available(Pen::Cover) {
            pens.sort_by_key(|pen| !matches!(pen, Pen::Spectrum | Pen::Sky | Pen::Cover));
        }
        pens
    }

    fn toggle_star(&mut self, pen: Pen) -> Result<(), String> {
        let mut settings = self.settings.clone();
        if settings.favorites.contains(&pen) {
            settings.favorites.retain(|&item| item != pen);
        } else {
            settings.favorites.push(pen);
        }
        settings.save()?;
        self.settings = settings;
        Ok(())
    }
}

impl State {
    pub(in crate::tokapen) fn set_pen_group(&mut self, group: PenGroup) {
        self.kit.shelf = Default::default();
        self.kit.scroll = 0.;
        self.studio.category = group;
        self.studio.focus = None;
    }

    pub(in crate::tokapen) fn begin_library(&mut self) {
        if self.studio.category == PenGroup::Letters {
            self.set_pen_group(PenGroup::All);
        }
        self.studio.page = Page::Library;
        let active = self.kit.studio.stencil.unwrap_or(self.kit.pen);
        self.studio.candidate = Some(active);
        self.prepare_trial(active);
    }

    pub(super) fn library(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let mut area = ui.max_rect().shrink(12.);
        let kana = self.studio.settings.kana;
        if screen::named_button(
            ui,
            Rect::from_min_size(area.min, vec2(122., 44.)),
            if kana { "えにもどる" } else { "絵に戻る" },
            Color32::WHITE,
            false,
            "library.back",
        )
        .clicked()
        {
            self.kit.pad = Default::default();
            self.studio.reset();
            return Ok(());
        }
        ui.painter().text(
            area.center_top() + vec2(0., 21.),
            Align2::CENTER_CENTER,
            if kana { "ふでいちらん" } else { "筆一覧" },
            FontId::proportional(24.),
            INK,
        );
        let tab_w = (area.width() / PenGroup::BRUSHES.len() as f32).min(156.);
        for (i, group) in PenGroup::BRUSHES.into_iter().enumerate() {
            let r = Rect::from_min_size(area.min + vec2(tab_w * i as f32, 55.), vec2(tab_w - 5., 43.));
            if action(ui, r, group.label(kana), self.studio.category == group) {
                self.set_pen_group(group);
            }
        }
        area.set_top(area.top() + 108.);
        let mut list = area;
        let mut pad = area;
        if area.width() < 710. {
            pad.set_top(area.bottom() - (area.height() * 0.46).min(258.));
            list.set_bottom(pad.top() - 8.);
        } else {
            pad.set_left(area.right() - (area.width() * 0.39).min(460.));
            list.set_right(pad.left() - 10.);
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
        let mut next = None;
        let mut direct = None;
        let mut star = None;
        let pens = self.studio.pens(&self.kit);
        egui::ScrollArea::vertical().id_salt(("pen-list", self.studio.category as usize)).auto_shrink([false, false]).show(&mut child, |ui| {
            let cols = ((ui.available_width() / 208.) as usize).clamp(1, 4);
            if pens.is_empty() {
                let help = if self.studio.category == PenGroup::Recent {
                    "選んだ筆がここに並びます"
                } else {
                    "筆の横の星を押すと、ここに並びます"
                };
                ui.label(egui::RichText::new(help).size(16.).color(INK));
            }
            for row in pens.chunks(cols) {
                let (_, line) = ui.allocate_space(vec2(ui.available_width(), 92.));
                let step = line.width() / cols as f32;
                for (i, &pen) in row.iter().enumerate() {
                    let r = Rect::from_min_size(line.min + vec2(step * i as f32, 0.), vec2(step - 6., line.height()));
                    let favorite = self.studio.settings.favorites.contains(&pen);
                    let chosen = self.studio.candidate == Some(pen);
                    let name = pen_name(pen, kana);
                    let card = Rect::from_min_max(r.min, r.max - vec2(45., 0.));
                    let mark = Rect::from_center_size(r.right_top() + vec2(-22., 22.), vec2(42., 42.));
                    let trial = Rect::from_center_size(r.right_bottom() - vec2(22., 22.), vec2(42., 42.));
                    let select = screen::state_hit(ui, card, &format!("library.pen.{pen:?}"), name, true, Some(chosen));
                    if select.clicked() {
                        direct = Some(pen);
                    }
                    let try_it = screen::state_hit(ui, trial, &format!("library.trial.{pen:?}"), &format!("{name} 試し描き"), true, None);
                    if try_it.clicked() {
                        next = Some(pen);
                    }
                    let fav = screen::state_hit(ui, mark, &format!("library.star.{pen:?}"), &format!("{name} お気に入り"), true, Some(favorite));
                    if fav.clicked() {
                        star = Some(pen);
                    }
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let outline = if chosen || select.has_focus() || select.hovered() { (2., INK) } else { (0., EDGE) };
                    ui.painter().rect(r, 12, if chosen { SELECTED } else { Color32::WHITE }, outline, egui::StrokeKind::Inside);
                    let w = (card.width() - 14.).min(148.);
                    let image = Rect::from_center_size(card.center() - vec2(0., 11.), vec2(w, w / 3.));
                    magic::thumbnail(ui, pen, image);
                    ui.painter().text(card.center_bottom() - vec2(0., 16.), Align2::CENTER_CENTER, name, FontId::proportional(15.), INK);
                    ui.painter().rect(trial, 9, SELECTED, (if try_it.has_focus() || try_it.hovered() { 2. } else { 0. }, INK), egui::StrokeKind::Inside);
                    ui.painter().text(trial.center(), Align2::CENTER_CENTER, if kana { "ためす" } else { "試す" }, FontId::proportional(13.), INK);
                    if favorite {
                        ui.painter().circle_filled(mark.center(), 18., SUN);
                    }
                    if fav.has_focus() || fav.hovered() {
                        ui.painter().rect_stroke(mark, 9, (1.5, INK), egui::StrokeKind::Inside);
                    }
                    ui.painter().text(mark.center(), Align2::CENTER_CENTER, if favorite { "★" } else { "☆" }, FontId::proportional(24.), INK);
                }
            }
        });
        if let Some(pen) = direct {
            self.studio.reset();
            return self.select_brush(app, pen);
        }
        if let Some(pen) = star {
            self.studio.toggle_star(pen)?;
        }
        if let Some(pen) = next {
            self.studio.candidate = Some(pen);
            self.prepare_trial(pen);
        }
        let pen = self.studio.candidate.unwrap_or(self.kit.pen);
        ui.painter().rect_filled(pad, 14, SELECTED);
        let at = pad.center_top();
        let heading = format!("{}  ・  {}", pen_name(pen, kana), if kana { "ためしがき" } else { "試し描き" });
        ui.painter().text(at + vec2(0., 24.), Align2::CENTER_CENTER, heading, FontId::proportional(18.), INK);
        let w = (pad.width() - 18.).min(3. * (pad.height() - 113.).max(16.));
        let trial = Rect::from_center_size(pad.center() - vec2(0., 7.), vec2(w, w / 3.));
        let pressure = magic::record_pressure(app, ui, self.kit.pressure);
        magic::trial(ui, trial, &mut self.kit, pen, pressure);
        let mut apply = Rect::from_center_size(pad.center_bottom() - vec2(0., 33.), vec2((pad.width() - 24.).min(340.), 48.));
        if pen.is_magic() {
            let mut adjust = apply;
            adjust.set_right(apply.left() + apply.width() * 0.35);
            apply.set_left(adjust.right() + 5.);
            let label = if kana {
                "ちょうせい"
            } else if matches!(pen, Pen::Pull | Pen::Swirl | Pen::Wave) {
                "強さを調整"
            } else {
                "調整"
            };
            if screen::named_button(ui, adjust, label, Color32::WHITE, false, "library.adjust").clicked() {
                self.studio.reset();
                self.kit.magic_open = true;
                return Ok(());
            }
        }
        let label = if kana { "このふでで かく" } else { "この筆で描く" };
        if screen::named_button(ui, apply, label, SUN, false, "library.apply").clicked() {
            self.studio.reset();
            self.select_brush(app, pen)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gallery_groups_do_not_reorder_basic_pens() {
        let mut studio = Studio::default();
        let kit = Kit::default();
        let order = studio.pens(&kit);
        studio.category = PenGroup::Effects;
        let effects = studio.pens(&kit);
        for (i, pen) in effects.iter().enumerate() {
            assert!(!effects[..i].contains(pen));
        }
        assert_eq!(effects.len(), 29);
        assert_eq!(order.len(), 40);
        assert!(!order.iter().any(|p| matches!(p, Pen::Sky | Pen::Spectrum | Pen::Cover)));
        studio.category = PenGroup::Recent;
        for p in [Pen::Ink, Pen::Feet, Pen::Ink] {
            studio.remember_pen(p);
        }
        assert_eq!(studio.pens(&kit), [Pen::Ink, Pen::Feet]);
        studio.category = PenGroup::All;
        assert_eq!(studio.pens(&kit), order);
    }
}
