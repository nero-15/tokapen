use super::super::letters::{Alphabet, Item};
use super::super::mix::Command;
use super::super::model::{Kit, PEN_COUNT, Pen, PenGroup, TOOLS};
use super::super::studio::Studio;
use super::{
    Action, COLORS, INK, NAMES, PANEL, SELECTED, SUN, WHITE, check_color,
    icons::{focus_icon, glyph, mix_icon, replay_icon, tool_icon},
    layout::Layout,
    state_hit,
};
use crate::PhotocraftApp;
use egui::{Align2, Color32, FontId, Rect, Shape, Stroke, StrokeKind, Ui, vec2};

/// Press or navigate to read the complete name without shrinking the paper.
/// Paint on a non-interactive layer, clear of the finger and the next target.
pub(super) fn magnify(ui: &Ui, target: Rect, label: &str) {
    let bounds = ui.max_rect();
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("read-label")));
    let galley = p.layout_no_wrap(label.to_owned(), FontId::proportional(22.), INK);
    let size = galley.size() + vec2(26., 14.);
    let limit = bounds.shrink2(size * 0.5 + vec2(3., 3.));
    if !limit.is_positive() {
        return;
    }
    let above = target.top() - 36. - size.y * 0.5;
    let y = if above >= limit.top() { above } else { target.bottom() + 16. + size.y * 0.5 };
    let c = limit.clamp(egui::pos2(target.center().x, y));
    p.rect(Rect::from_center_size(c, size), 10., WHITE, (1.5, INK), StrokeKind::Inside);
    p.galley(c - galley.size() * 0.5, galley, INK);
}

/// Keep the whole control clickable, including the gap around its painted face.
fn control(ui: &Ui, r: Rect, id: &str, label: &str, fill: Color32, selected: Option<bool>, s: f32) -> bool {
    control_response(ui, r, id, label, fill, selected, s).clicked()
}

fn control_response(ui: &Ui, r: Rect, id: &str, label: &str, fill: Color32, selected: Option<bool>, s: f32) -> egui::Response {
    let response = state_hit(ui, r, id, label, true, selected);
    if response.is_pointer_button_down_on() {
        magnify(ui, r, label);
    } else if response.hovered() {
        response.clone().on_hover_ui(|ui| {
            ui.label(egui::RichText::new(label).size(20.));
        });
    }
    let face = if response.is_pointer_button_down_on() { SELECTED } else { fill };
    let outline = if selected == Some(true) {
        Stroke::new(2.4 * s, INK)
    } else if response.hovered() {
        Stroke::new(1.5 * s, INK)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(r.shrink(1.5 * s), (10. * s) as u8, face, outline, StrokeKind::Inside);
    response
}

// Pointer, keyboard magnifier and assistive names follow the same setting.
impl Action {
    pub(super) fn label(&self, kit: &Kit) -> &'static str {
        let (name, reading) = match *self {
            Action::Home => ("ホーム", "トップ"),
            Action::Gallery => ("作品", "さくひん"),
            Action::Undo => ("戻す", "もどす"),
            Action::Redo => ("やり直す", "すすむ"),
            Action::Focus if kit.focused => ("道具を戻す", "もどる"),
            Action::Focus => ("広く描く", "ひろく"),
            Action::Magic => ("調整", "まほう"),
            Action::More => ("操作一覧", "できること"),
            Action::Search => ("操作を検索", "さがす"),
            Action::Shortcuts => ("ショートカット", "キーいちらん"),
            Action::Picker => ("色を拾う", "ひろう"),
            Action::Mix(Command::Accept) => return "つかう",
            Action::Mix(Command::Cancel) => return "やめる",
            Action::Mix(_) => ("混ぜる", "まぜる"),
            Action::Replay => ("再生", "みる"),
            Action::Export => ("書き出し", "かきだす"),
            Action::Library => ("筆一覧", "ふでいちらん"),
            Action::Group(group) => return group.label(kit.kana),
            Action::Alphabet(alphabet) => return alphabet.name(kit.kana),
            Action::Letter(_) => ("文字スタンプ", "もじスタンプ"),
            Action::StarLetter => ("文字のお気に入り", "もじのおきにいり"),
            Action::Unmask => ("型を外す", "かたをはずす"),
            Action::Recent if kit.showing_color => ("色一覧に戻る", "いろにもどる"),
            Action::Recent => ("最近の色", "さいきんのいろ"),
            Action::Custom(_) => ("作った色", "つくったいろ"),
            Action::Print => ("プリント", "ぷりんと"),
            Action::ConfirmErase => ("すべて消す…", "ぜんぶけす"),
            Action::Tool(pen) if !kit.studio.available(pen) => ("黒紙専用", "くろいかみで"),
            Action::Tool(pen) => return pen_name(pen, kit.kana),
            Action::Color(i) => return NAMES[i],
            Action::Width(i) if kit.letter.is_some() => return if kit.kana { ["ミニ", "ふつう", "ビッグ"][i] } else { ["小", "中", "大"][i] },
            Action::Width(i) => return ["ほそい", "ふつう", "ふとい"][i],
        };
        if kit.kana { reading } else { name }
    }
}

fn header(app: &PhotocraftApp, ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    let s = layout.scale;
    let mut action = None;
    for (r, id, action_id) in
        [(layout.more(), "draw.more", Action::More), (layout.home(), "draw.home", Action::Home), (layout.export(), "draw.export", Action::Export)]
    {
        let label = action_id.label(kit);
        let response = control_response(ui, r, id, label, WHITE, None, s);
        if response.clicked() {
            action = Some(action_id);
        }
        let paper = app.session.active().filter(|_| id == "draw.home");
        let offset = if paper.is_some() { 9. * s } else { 0. };
        ui.painter().text(
            r.center() - vec2(0., offset),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional((16. * s).min((r.width() - 4.) / label.chars().count() as f32)),
            INK,
        );
        if let Some(doc) = paper {
            let dirty = doc.is_dirty() || app.live_stroke.is_some();
            let at = r.center() + vec2(0., 10.) * s;
            let status = if dirty {
                "まだ"
            } else if doc.path.is_some() {
                if kit.kana { "ほぞん" } else { "保存済み" }
            } else {
                "さら"
            };
            ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(status));
            // Keep the longer saved label centered. A dot only marks pending changes.
            let size = (14. * s).max(10.).min((r.width() - 6. * s) / status.chars().count() as f32);
            let shift = if dirty { 5. * s } else { 0. };
            if dirty {
                ui.painter().circle_filled(at - vec2(size + s, 0.), 3.5 * s, SUN);
            }
            ui.painter().text(at + vec2(shift, 0.), Align2::CENTER_CENTER, status, FontId::proportional(size), INK);
        }
    }
    for (i, command) in [Action::Gallery, Action::Undo, Action::Redo, Action::Print].into_iter().enumerate() {
        let label = command.label(kit);
        let r = layout.header(i);
        let id = ["draw.gallery", "draw.undo", "draw.redo", "draw.print"][i];
        let enabled = app.session.active().is_some_and(|d| match command {
            Action::Undo => d.history.can_undo(),
            Action::Redo => d.history.can_redo(),
            _ => true,
        });
        let fill = if i == 3 {
            SUN
        } else if enabled {
            WHITE
        } else {
            PANEL
        };
        if !enabled {
            state_hit(ui, r, id, label, false, None);
        } else if control(ui, r, id, label, fill, None, s) {
            action = Some(command);
        }
        let mut p = ui.painter().clone();
        if !enabled {
            p.set_opacity(0.53);
        }
        let icon = !layout.portrait && (i != 2 || kit.kana);
        if icon {
            glyph(&p, r.center() - vec2(0.34 * r.width(), 0.), 0.38 * s, i);
        }
        let size = (15. * s).max(10.).min((r.width() - if icon { 28. * s } else { 5. * s }) / label.chars().count() as f32);
        p.text(r.center() + vec2(if icon { 10. } else { 0. }, 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional(size), INK);
    }
    for i in 0..3 {
        let label = Action::Width(i).label(kit);
        let r = layout.width(i);
        if control(ui, r, ["width.thin", "width.medium", "width.thick"][i], label, WHITE, Some(i == kit.width()), s) {
            action = Some(Action::Width(i));
        }
        ui.painter().circle_filled(r.center() - vec2(17., 0.) * s, [2.5, 4.5, 7.][i] * s, INK);
        ui.painter().text(r.center() + vec2(8., 0.) * s, Align2::CENTER_CENTER, label, FontId::proportional((11. * s).max(9.)), INK);
    }
    let replay = layout.replay();
    if control(ui, replay, "draw.replay", Action::Replay.label(kit), WHITE, None, s) {
        action = Some(Action::Replay);
    }
    replay_icon(ui.painter(), replay.center() - vec2(20., 0.) * s, 0.72 * s);
    ui.painter().text(replay.center() + vec2(11., 0.) * s, Align2::CENTER_CENTER, Action::Replay.label(kit), FontId::proportional((15. * s).max(10.)), INK);
    let r = layout.focus();
    let label = Action::Focus.label(kit);
    if control(ui, r, "draw.focus", label, WHITE, Some(kit.focused), s) {
        action = Some(Action::Focus);
    }
    if !layout.portrait {
        focus_icon(ui.painter(), r.center() - vec2(36., 0.) * s, 0.73 * s, kit.focused);
    }
    ui.painter().text(
        r.center() + vec2(if layout.portrait { 0. } else { 11. }, 0.) * s,
        Align2::CENTER_CENTER,
        label,
        FontId::proportional((14. * s).max(10.)),
        INK,
    );
    action
}

pub(super) const TOOL_NAMES: [&str; TOOLS.len()] =
    ["ぺん", "くれよん", "ふで", "けしごむ", "ばけつ", "みずたま", "すぷれー", "まーかー", "にじ", "ほし", "かがみ", "はなび", "はな", "はーと", "かみふぶき"];

pub(in crate::tokapen) fn pen_name(pen: Pen, kana: bool) -> &'static str {
    const LABELS: [&str; PEN_COUNT] = [
        "ペン",
        "クレヨン",
        "筆",
        "消しゴム",
        "バケツ",
        "水玉",
        "スプレー",
        "マーカー",
        "虹",
        "星",
        "鏡",
        "花火",
        "花",
        "ハート",
        "紙ふぶき",
        "ネオン",
        "星くず",
        "真珠",
        "道路",
        "線路",
        "足あと",
        "帯",
        "ひらひら",
        "リボン",
        "草",
        "毛並み",
        "あわ",
        "万華鏡4",
        "万華鏡6",
        "万華鏡8",
        "虹を削る",
        "星空",
        "塗り直し",
        "水を足す",
        "水彩",
        "乾かす",
        "丸の型",
        "星の型",
        "葉の型",
        "ぴたっ",
        "伸ばす",
        "うずまき",
        "波",
    ];
    if kana {
        if !pen.is_magic() {
            return TOOL_NAMES[pen as usize];
        }
        return super::magic::reading(pen);
    }
    LABELS[pen as usize]
}
fn tools(ui: &Ui, kit: &Kit, layout: &Layout, color_layer: bool, studio: &Studio) -> Option<Action> {
    let s = layout.scale;
    let mut action = None;
    for (i, group) in PenGroup::ALL.into_iter().enumerate() {
        let r = layout.category(i);
        let name = group.label(kit.kana);
        let id = ["shelf.all", "shelf.basic", "shelf.effects", "shelf.recent", "shelf.favorites", "shelf.letters"][i];
        let active = studio.category == group;
        if control(ui, r, id, name, if active { SELECTED } else { WHITE }, Some(active), s) {
            action = Some(Action::Group(group));
        }
        let face = match group {
            PenGroup::Letters => "あA",
            PenGroup::Favorites => "★",
            _ => name,
        };
        let font = (15. * s).max(10.).min((r.width() - 5. * s) / face.chars().count() as f32);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, face, FontId::proportional(font), INK);
    }
    if studio.category == PenGroup::Letters {
        for (index, alphabet) in Alphabet::ALL.into_iter().enumerate() {
            let r = layout.alphabet(index);
            let active = studio.alphabet == alphabet;
            if control(ui, r, &format!("letters.{alphabet:?}"), alphabet.name(kit.kana), if active { SUN } else { WHITE }, Some(active), s) {
                action = Some(Action::Alphabet(alphabet));
            }
            let size = if matches!(alphabet, Alphabet::Latin | Alphabet::Digits) { 14. } else { 16. };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, alphabet.tab(), FontId::proportional(size * s), INK);
        }
    }
    let adjust = if kit.letter.is_some() { ("letters.favorite", Action::StarLetter) } else { ("draw.magic", Action::Magic) };
    for (r, id, command) in [(layout.library(), "draw.library", Action::Library), (layout.magic(), adjust.0, adjust.1)] {
        let label = command.label(kit);
        let star = kit.letter.filter(|_| matches!(command, Action::StarLetter)).map(|ch| studio.starred(ch));
        if control(ui, r, id, label, if star == Some(true) { SUN } else { WHITE }, star, s) {
            action = Some(command);
        }
        let label = match (star, kit.kana) {
            (Some(true), true) => "★とる",
            (Some(true), false) => "★解除",
            (Some(false), true) => "☆つける",
            (Some(false), false) => "☆登録",
            (None, _) => label,
        };
        let size = (15. * s).max(10.).min((r.width() - 4. * s) / label.chars().count() as f32);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(size), INK);
    }
    let status = layout.tool_status();
    if let Some(ch) = kit.letter {
        let p = ui.painter();
        p.rect_filled(status, 8., WHITE);
        let [r, g, b] = kit.rgb();
        let chip = status.center() - vec2(32., 0.) * s;
        p.circle(chip, 14. * s, Color32::from_rgb(r, g, b), (s, super::EDGE));
        p.text(status.center(), Align2::CENTER_CENTER, ch, crate::tokapen::typography::heading(ui, 23. * s), INK);
        p.text(status.center() + vec2(34., 0.) * s, Align2::CENTER_CENTER, Action::Width(kit.width()).label(kit), FontId::proportional(13. * s), INK);
    } else if kit.studio.stencil.is_some() {
        let label = Action::Unmask.label(kit);
        if control(ui, status, "shelf.unmask", label, SUN, None, s) {
            action = Some(Action::Unmask);
        }
        ui.painter().text(status.center(), Align2::CENTER_CENTER, label, FontId::proportional(16. * s), INK);
    } else {
        let layer = match (kit.kana, color_layer) {
            (true, true) => "いろぬり",
            (true, false) => "せん",
            (false, true) => "色ぬり",
            (false, false) => "線画",
        };
        let caption = format!("{} ・ {layer}", pen_name(kit.pen, kit.kana));
        let size = (14. * s).max(10.).min((status.width() - 4. * s) / caption.chars().count() as f32);
        ui.painter().text(status.center(), Align2::CENTER_CENTER, caption, FontId::proportional(size), INK);
    }
    let items = studio.shelf_items(kit);
    kit.shelf.show_bar(ui, layout, items.len());
    if items.is_empty() {
        let message = match (studio.category, kit.kana) {
            (PenGroup::Recent, true) => "つかった\nふでと もじ",
            (PenGroup::Recent, false) => "使った筆と文字が\n並びます",
            (_, true) => "もじは あA で☆\nふでいちらんで☆",
            (_, false) => "文字は「あA」で☆\n筆は「筆一覧」で☆",
        };
        ui.painter().text(layout.grid().center(), Align2::CENTER_CENTER, message, FontId::proportional(14. * s), INK);
    }
    for (slot, &item) in items.iter().skip(kit.shelf.first).take(layout.slots()).enumerate() {
        let r = layout.tool(slot);
        let pen = match item {
            Item::Brush(pen) => pen,
            Item::Letter(ch) => {
                let selected = kit.letter == Some(ch);
                let id = format!("letter.{:04x}", ch as u32);
                let label = ch.to_string();
                if control(ui, r, &id, &label, if selected { SELECTED } else { WHITE }, Some(selected), s) && !kit.shelf.dragging {
                    action = Some(Action::Letter(ch));
                }
                let size = (24. * s).min(r.width() * 0.76).min(r.height() * 0.75);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, label, crate::tokapen::typography::heading(ui, size), INK);
                continue;
            }
        };
        let name = pen_name(pen, kit.kana);
        let id = format!("tool.{pen:?}").to_ascii_lowercase();
        let selected = kit.letter.is_none() && kit.studio.stencil.unwrap_or(kit.pen) == pen;
        if control(ui, r, &id, name, if selected { SELECTED } else { WHITE }, Some(selected), s) && !kit.shelf.dragging {
            action = Some(Action::Tool(pen));
        }
        let c = r.center() - vec2(0., 8.) * s;
        if pen.is_magic() {
            let width = (r.width() - 8. * s).min(62. * s);
            super::magic::thumbnail(ui, pen, Rect::from_center_size(c, vec2(width, width / 3.)));
        } else {
            tool_icon(ui.painter(), c, 0.42 * s, pen);
        }
        let name = if name == "かみふぶき" && r.width() < 55. { "ふぶき" } else { name };
        let font = (14. * s).max(10.).min((r.width() - 3. * s) / name.chars().count() as f32);
        ui.painter().text(r.center_bottom() - vec2(0., 11.) * s, Align2::CENTER_CENTER, name, FontId::proportional(font), INK);
    }
    action
}

fn brightness([r, g, b]: [u8; 3]) -> &'static str {
    match (299 * r as u32 + 587 * g as u32 + 114 * b as u32) / 1000 {
        0..=84 => "くらい",
        85..=169 => "なか",
        _ => "あかるい",
    }
}

fn palette(ui: &Ui, kit: &Kit, layout: &Layout, recent: &[[u8; 3]]) -> Option<Action> {
    let s = layout.scale;
    let p = ui.painter();
    let sample = layout.sample();
    let [r, g, b] = kit.rgb();
    let edge = Stroke::new(s, INK.gamma_multiply(0.42));
    p.rect_filled(sample, (10. * s) as u8, WHITE);
    let mut action = None;
    if kit.mixing() {
        action = mixing(ui, kit, layout);
    } else {
        p.circle(sample.center() - vec2(55., 0.) * s, 14. * s, Color32::from_rgb(r, g, b), edge);
        p.text(
            sample.center() + vec2(12., -9.) * s,
            Align2::CENTER_CENTER,
            if kit.mixed.is_some() { "まぜたいろ" } else { NAMES[kit.shade] },
            FontId::proportional(15. * s),
            INK,
        );

        let level = brightness([r, g, b]);
        p.text(
            sample.center() + vec2(12., 10.) * s,
            Align2::CENTER_CENTER,
            if kit.showing_color { Action::Recent.label(kit).to_owned() } else { format!("{level} ・ {}", Action::Recent.label(kit)) },
            FontId::proportional((12. * s).max(10.)),
            INK,
        );
        let recent_hit = state_hit(ui, sample, "draw.recent", Action::Recent.label(kit), true, Some(kit.showing_color));
        ui.ctx().accesskit_node_builder(recent_hit.id, |node| {
            node.set_description(format!("{}、{level}", if kit.mixed.is_some() { "作った色" } else { NAMES[kit.shade] }))
        });
        if recent_hit.clicked() {
            action = Some(Action::Recent);
        }
        let mix = layout.mix();
        let picker = layout.picker();
        if control(ui, mix, "draw.mix", Action::Mix(Command::Start).label(kit), WHITE, None, s) {
            action = Some(Action::Mix(Command::Start));
        }
        if control(ui, picker, "draw.picker", Action::Picker.label(kit), WHITE, None, s) {
            action = Some(Action::Picker);
        }
        mix_icon(p, mix.center() - vec2(23., 0.) * s, 0.55 * s);
        p.text(mix.center() + vec2(10., 0.) * s, Align2::CENTER_CENTER, Action::Mix(Command::Start).label(kit), FontId::proportional(13. * s), INK);
        p.text(picker.center(), Align2::CENTER_CENTER, Action::Picker.label(kit), FontId::proportional(14. * s), INK);
        if kit.showing_color {
            let panel = layout.color(0).union(layout.color(55));
            if recent.is_empty() {
                p.text(panel.center(), Align2::CENTER_CENTER, "まだ使った色がありません", FontId::proportional(12. * s), INK);
            }
            for (i, &rgb) in recent.iter().take(8).enumerate() {
                let [r, g, b] = rgb;
                let rect = layout.recent(i);
                let center = rect.center();
                let name = COLORS.iter().position(|c| *c == rgb).map_or("作った色", |n| NAMES[n]);
                if control(ui, rect, &format!("recent.{i}"), &format!("最近の色 {} {name}", i + 1), WHITE, Some(kit.rgb() == rgb), s) {
                    action = Some(Action::Custom(rgb));
                }
                p.circle(center, (rect.width().min(rect.height()) * 0.34).min(21. * s), Color32::from_rgb(r, g, b), edge);
            }
            return action;
        }
    }
    for (i, [r, g, b]) in COLORS.into_iter().enumerate() {
        let rect = layout.color(i);
        let center = rect.center();
        let selected = if kit.mixing() { kit.mixer.picks().contains(&Some(i)) } else { kit.mixed.is_none() && i == kit.shade && kit.pen != Pen::Eraser };
        let response = state_hit(ui, rect, &format!("color.{r:02x}{g:02x}{b:02x}"), NAMES[i], true, Some(selected));
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(brightness([r, g, b])));
        if response.clicked() {
            action = Some(if kit.mixing() { Action::Mix(Command::Pick(i)) } else { Action::Color(i) });
        }
        if response.is_pointer_button_down_on() {
            magnify(ui, rect, NAMES[i]);
        } else if response.hovered() {
            response.clone().on_hover_ui(|ui| {
                ui.label(egui::RichText::new(NAMES[i]).size(19.));
            });
        }
        let radius = if response.hovered() { 16.5 } else { 15.5 };
        p.circle(center, radius * s, Color32::from_rgb(r, g, b), edge);
        if selected {
            p.circle_stroke(center, 18.5 * s, Stroke::new(2.5 * s, INK));
            let mark = vec![center + vec2(-7., 0.) * s, center + vec2(-2., 5.) * s, center + vec2(8., -6.) * s];
            let fg = check_color(i);
            p.add(Shape::line(mark.clone(), Stroke::new(5. * s, if fg == INK { WHITE } else { INK })));
            p.add(Shape::line(mark, Stroke::new(3. * s, fg)));
        }
    }
    action
}

fn mixing(ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    let p = ui.painter();
    let s = layout.scale;
    let c = layout.sample().center();
    let picks = kit.mixer.picks();
    let result = kit.mixer.preview();
    for (i, color) in [picks[0].map(|n| COLORS[n]), picks[1].map(|n| COLORS[n]), result].into_iter().enumerate() {
        let center = c + vec2((i as f32 - 1.) * 55., 0.) * s;
        let fill = color.map_or(PANEL, |[r, g, b]| Color32::from_rgb(r, g, b));
        p.circle(center, (if i == 2 { 17. } else { 14. }) * s, fill, (1.5 * s, INK));
        if color.is_none() {
            p.text(center, Align2::CENTER_CENTER, "？", FontId::proportional(14. * s), INK);
        }
        if i < 2 {
            p.text(center + vec2(27., 0.) * s, Align2::CENTER_CENTER, if i == 0 { "＋" } else { "＝" }, FontId::proportional(15. * s), INK);
        }
    }
    let cancel = layout.mix_choice(false);
    let accept = layout.mix_choice(true);
    let stop = control(ui, cancel, "mix.cancel", "やめる", WHITE, None, s);
    p.text(cancel.center(), Align2::CENTER_CENTER, "やめる", FontId::proportional(14. * s), INK);
    let apply = result.is_some() && control(ui, accept, "mix.accept", "つかう", SELECTED, None, s);
    let label = match picks {
        [None, _] => "2色選ぶ",
        [_, None] => "あと1色",
        _ => "つかう",
    };
    p.text(accept.center(), Align2::CENTER_CENTER, label, FontId::proportional(14. * s), INK);
    if stop {
        Some(Action::Mix(Command::Cancel))
    } else if apply {
        Some(Action::Mix(Command::Accept))
    } else {
        None
    }
}

#[cfg(test)]
pub(super) fn show(app: &PhotocraftApp, ui: &Ui, kit: &Kit, layout: &Layout) -> Option<Action> {
    show_recent(app, ui, kit, layout, &Studio::default())
}
pub(super) fn show_recent(app: &PhotocraftApp, ui: &Ui, kit: &Kit, layout: &Layout, studio: &Studio) -> Option<Action> {
    let recent = &studio.recent;
    if kit.mixing() {
        return palette(ui, kit, layout, recent);
    }
    let top = header(app, ui, kit, layout);
    if kit.focused {
        return top;
    }
    let color_layer =
        app.session.active().and_then(|st| st.active_layer.and_then(|id| st.doc.layer(id))).is_some_and(|layer| layer.name == crate::tokapen::paper::COLOR);
    let pens = if kit.hide_tools { None } else { tools(ui, kit, layout, color_layer, studio) };
    let colors = if kit.hide_palette { None } else { palette(ui, kit, layout, recent) };
    top.or(pens).or(colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput};

    #[test]
    fn all_drawing_controls_are_one_click_away() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        app.enable_tokapen();
        let state = app.tokapen.take().unwrap();
        app.run("file.new", serde_json::json!({"width":64,"height":64})).unwrap();
        for _ in 0..2 {
            app.run("layer.new.layer", serde_json::json!({})).unwrap();
        }
        assert!(app.session.undo());
        let ctx = app.ctx().clone();
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.));
        let layout = Layout::new(bounds);
        let click = |pos, kit: &Kit| {
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
            let mut selected = None;
            for event in [Event::PointerMoved(pos), button(true), button(false)] {
                let input = RawInput { screen_rect: Some(bounds), events: vec![event], ..Default::default() };
                ctx.run_ui(input, |ui| {
                    if let Some(action) = show(&app, ui, kit, &layout) {
                        selected = Some(action);
                    }
                })
                .textures_delta
                .clear();
            }
            selected
        };
        assert!(matches!(click(layout.home().center(), &state.kit), Some(Action::Home)));
        assert!(matches!(click(layout.export().center(), &state.kit), Some(Action::Export)));
        assert!(matches!(click(layout.magic().center(), &state.kit), Some(Action::Magic)));
        assert!(matches!(click(layout.header(0).center(), &state.kit), Some(Action::Gallery)));
        assert!(matches!(click(layout.header(1).center(), &state.kit), Some(Action::Undo)));
        assert!(matches!(click(layout.header(2).center(), &state.kit), Some(Action::Redo)));
        assert!(matches!(click(layout.header(3).center(), &state.kit), Some(Action::Print)));
        for (slot, pen) in [(15, Pen::Stardust), (16, Pen::Feet), (17, Pen::Neon), (18, Pen::Foam), (19, Pen::Ribbon)] {
            assert!(matches!(click(layout.tool(slot).center(), &state.kit), Some(Action::Tool(p)) if p==pen));
        }
        assert!(matches!(click(layout.library().center(), &state.kit), Some(Action::Library)));
        assert!(matches!(click(layout.more().center(), &state.kit), Some(Action::More)));
        assert!(matches!(click(layout.focus().center(), &state.kit), Some(Action::Focus)));
        assert!(matches!(click(layout.replay().center(), &state.kit), Some(Action::Replay)));
        assert!(matches!(click(layout.mix().center(), &state.kit), Some(Action::Mix(Command::Start))));
        let mut mixing = Kit::default();
        mixing.mix(Command::Start);
        assert!(click(layout.replay().center(), &mixing).is_none());
        assert!(click(layout.tool(15).center(), &mixing).is_none());
        assert!(matches!(click(layout.color(55).center(), &mixing), Some(Action::Mix(Command::Pick(55)))));
        assert!(click(layout.mix_choice(true).center(), &mixing).is_none());
        assert!(matches!(click(layout.mix_choice(false).center(), &mixing), Some(Action::Mix(Command::Cancel))));
        mixing.mix(Command::Pick(0));
        mixing.mix(Command::Pick(55));
        assert!(matches!(click(layout.mix_choice(true).center(), &mixing), Some(Action::Mix(Command::Accept))));
        let mut focused = Kit::default();
        focused.focused = true;
        assert!(matches!(click(layout.focus().center(), &focused), Some(Action::Focus)));
        assert!(click(layout.tool(0).center(), &focused).is_none());
        assert!(click(layout.color(55).center(), &focused).is_none());
        assert!(click(layout.tool(15).center(), &focused).is_none());
        assert_eq!(TOOLS.len(), 15);
        assert_eq!(COLORS.len(), 56);
        for (slot, expected) in TOOLS.into_iter().enumerate() {
            assert!(matches!(click(layout.tool(slot).center(), &state.kit), Some(Action::Tool(pen)) if pen == expected));
        }
        for i in 0..56 {
            assert!(matches!(click(layout.color(i).center(), &state.kit), Some(Action::Color(index)) if index == i), "color {i}");
        }
        for i in 0..3 {
            assert!(matches!(click(layout.width(i).center(), &state.kit), Some(Action::Width(index)) if index == i));
        }
    }
}
