//! A child-only catalogue. Search filters this exact list, never the desktop command registry.
use super::*;
use screen::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Library,
    Letters,
    Adjust,
    Ink,
    Paint,
    Picker,
    Mix,
    Unmask,
    Zoom,
    Whole,
    Focus,
    Tools,
    Palette,
    Mirror,
    Replay,
    Paper,
    Copy,
    Erase,
    Pixel,
    Undo,
    Redo,
    Photos,
    Collage,
    Place,
    Cut,
    Stickers,
    Aquarium,
    Route,
    Reference,
    Trace,
    Fish,
    Book,
    Movie,
    Shelf,
    Settings,
    Still,
    Tips,
    Keys,
    Gallery,
    Export,
    Print,
}

type Entry = (Command, &'static str, &'static str, &'static str);
type Section = (&'static str, &'static [Entry]);
const SECTIONS: &[Section] = {
    use Command::*;
    &[
        (
            "描く",
            &[
                (Library, "筆一覧", "ふでいちらん", "まほう ペン ぺん 水玉 スタンプ ブラシ こうか"),
                (Letters, "文字スタンプ", "もじスタンプ", "あA ひらがな カタカナ 英字 アルファベット 数字 記号 ABC 123"),
                (Ink, "線を描く", "せんを かく", "線画 レイヤー"),
                (Paint, "色を塗る", "いろを ぬる", "着色 レイヤー"),
                (Picker, "色を拾う", "いろをひろう", "スポイト"),
                (Mix, "色を混ぜる", "まぜまぜ", "混色"),
                (Adjust, "効果の調整", "まほう", "ためしがき 試し描き かたぬき"),
                (Trace, "なぞり描き", "なぞってみよう", "トレース"),
                (Unmask, "型を外す", "かたをはずす", "ステンシル"),
            ],
        ),
        (
            "表示",
            &[
                (Zoom, "拡大する", "むしめがね", "ズーム ばい"),
                (Whole, "全体に戻す", "ぜんたい", "ズーム リセット"),
                (Focus, "広く描く", "ひろく", "道具を戻す"),
                (Tools, "筆の棚を隠す", "ふでをかくす", "ペン 筆の棚を出す"),
                (Palette, "色の棚を隠す", "いろをかくす", "パレット 色の棚を出す"),
                (Mirror, "左右を入れ替える", "ひだりとみぎ", "左利き ひだりきき"),
                (Replay, "再生", "もういっかい", "リプレイ"),
            ],
        ),
        (
            "紙と編集",
            &[
                (Paper, "紙を変える", "かみを かえる", "用紙 背景"),
                (Copy, "コピーして描く", "もういちまい", "複製"),
                (Pixel, "ドット絵", "どっとえ", "ピクセル"),
                (Erase, "すべて消す…", "ぜんぶけす", "全消去"),
                (Cut, "囲んで動かす", "かこんで", "切り取る"),
                (Undo, "戻す", "もどす", "取り消し"),
                (Redo, "やり直す", "すすむ", "やりなおし"),
            ],
        ),
        (
            "写真とシール",
            &[
                (Collage, "写真・シールを開く", "しゃしん・シール", "お手本 なぞり なぞって マイシール 囲んで動かす 道 魚の型 水族館"),
                (Photos, "写真を開く", "しゃしんをひらく", "アルバム カメラ 写真に描く 画像を取り込む"),
                (Gallery, "作品を開く", "さくひん", "ギャラリー"),
                (Place, "写真を置く", "しゃしんを おく", "写真を追加"),
                (Stickers, "マイシール", "まいしーる", "ステッカー"),
                (Aquarium, "水族館", "すいぞくかん", "泳ぐ"),
                (Route, "道を描く", "みちをかく", "動かす"),
                (Reference, "お手本", "おてほん", "見本"),
                (Fish, "魚の型", "さかなの かた", "魚型"),
            ],
        ),
        (
            "絵本と飾り",
            &[
                (Book, "絵本・飾りを開く", "えほん・かざる", "文字 カード ぱらぱら 展示棚"),
                (Export, "書き出し", "かきだす", "PDF PNG JPEG 保存"),
                (Print, "プリント", "ぷりんと", "印刷"),
                (Movie, "ぱらぱら", "ぱらぱら", "アニメ 動画"),
                (Shelf, "展示棚", "てんじだな", "かざる"),
            ],
        ),
        (
            "設定とヒント",
            &[
                (Settings, "設定を開く", "せってい", "文字 かな うごき 動きを減らす"),
                (Tips, "道具のヒント", "ひんと", "お手本"),
                (Keys, "ショートカット", "キーいちらん", "? 早見表"),
                (Still, "動きを減らす", "うごきを へらす", "アニメーションを減らす"),
            ],
        ),
    ]
};

fn normalized(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            'ァ'..='ヶ' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            _ => c.to_ascii_lowercase(),
        })
        .collect()
}

fn results(query: &str) -> Vec<Section> {
    // A section title is searchable too. Return contiguous groups independently of grid width.
    let query = normalized(query);
    SECTIONS.iter().copied().filter(|(title, entries)| normalized(title).contains(&query) || entries.iter().any(|e| matches_entry(*e, &query))).collect()
}

fn matches_entry((_, text, reading, aliases): Entry, query: &str) -> bool {
    query.is_empty() || [text, reading, aliases].into_iter().any(|s| normalized(s).contains(query))
}

impl Command {
    fn id(self) -> String {
        use Command::*;
        match self {
            Erase => "draw.clear",
            Undo => "draw.undo",
            Redo => "draw.redo",
            Library => "draw.library",
            Gallery => "draw.gallery",
            Export => "draw.export",
            Print => "draw.print",
            Focus => "draw.focus",
            Adjust => "draw.magic",
            Replay => "draw.replay",
            Picker => "draw.picker",
            Mix => "draw.mix",
            _ => return format!("command.{self:?}").to_ascii_lowercase(),
        }
        .to_owned()
    }
    fn blocked(self, state: &State, app: &PhotocraftApp) -> Option<&'static str> {
        use Command::*;
        if state.printer.busy() || state.exporter.busy() || app.live_stroke.is_some() || state.fill.is_some() || state.kit.studio.active() {
            return Some("処理が終わってから選ぶ");
        }
        let Some(doc) = app.session.active() else { return Some("先に紙を開く") };
        match self {
            Whole if state.studio.zoom.is_none() => Some("全体を表示中"),
            Undo if !doc.history.can_undo() => Some("戻す操作がありません"),
            Redo if !doc.history.can_redo() => Some("やり直せる操作がありません"),
            Unmask if state.kit.studio.stencil.is_none() => Some("型を使っていません"),
            Copy if doc.path.is_none() && !doc.is_dirty() => Some("先に絵を描く"),
            _ => None,
        }
    }
    fn run(self, state: &mut State, app: &mut PhotocraftApp, ctx: &egui::Context) -> Result<(), String> {
        use Command::*;
        if self.blocked(state, app).is_some() {
            return Ok(());
        }
        state.studio.reset();
        let action = match self {
            Library => Action::Library,
            Letters => {
                state.kit.focused = false;
                state.kit.hide_tools = false;
                Action::Group(crate::tokapen::model::PenGroup::Letters)
            }
            Picker => Action::Picker,
            Adjust => Action::Magic,
            Replay => Action::Replay,
            Gallery => Action::Gallery,
            Focus => Action::Focus,
            Keys => Action::Shortcuts,
            Undo => Action::Undo,
            Redo => Action::Redo,
            Erase => Action::ConfirmErase,
            Export => Action::Export,
            Print => Action::Print,
            Mix => Action::Mix(crate::tokapen::mix::Command::Start),
            Ink | Paint => return state.switch_layer(app, self == Paint),
            Zoom => return state.open_zoom(app, ctx),
            Whole => {
                state.studio.zoom = None;
                return Ok(());
            }
            Mirror | Still => {
                let mut settings = state.studio.settings.clone();
                if self == Still {
                    settings.still = !settings.still;
                } else {
                    settings.left = !settings.left;
                }
                settings.save()?;
                state.studio.settings = settings;
                return Ok(());
            }
            Tools | Palette => {
                let kit = &mut state.kit;
                if kit.focused {
                    kit.focused = false;
                    kit.hide_tools = true;
                    kit.hide_palette = true;
                }
                if self == Tools {
                    kit.hide_tools = !kit.hide_tools;
                } else {
                    kit.hide_palette = !kit.hide_palette;
                }
                if kit.hide_tools && kit.hide_palette {
                    kit.focused = true;
                    kit.hide_tools = false;
                    kit.hide_palette = false;
                }
                return Ok(());
            }
            Unmask => {
                state.kit.studio.stencil = None;
                state.kit.studio.cancel_gesture();
                return state.kit.apply(app);
            }
            Pixel | Tips => {
                state.special_tab(self == Pixel);
                return Ok(());
            }
            Paper => {
                state.studio.page = Page::Paper;
                state.studio.paper_choice = 0;
                return Ok(());
            }
            Copy => {
                state.store.flush(app)?;
                let path = app.session.active().and_then(|st| st.path.as_deref()).and_then(|p| std::path::Path::new(p).parent()).ok_or("先に絵を描いてね")?;
                return state.open_copy(path.to_owned(), ctx);
            }
            Photos => return state.browse_photos(app),
            Collage | Place | Cut | Stickers | Aquarium | Route | Reference | Trace | Fish => {
                state.collage = Default::default();
                // Keep these in the same order as the collage menu.
                if let Some(index) = [Place, Cut, Stickers, Aquarium, Route, Reference, Trace, Fish].iter().position(|&cmd| cmd == self) {
                    state.start_collage(index)?;
                }
                state.studio.page = Page::Collage;
                return Ok(());
            }
            Book | Movie | Shelf => {
                state.store.flush(app)?;
                state.store.refresh()?;
                state.book = Default::default();
                if self == Movie {
                    state.book.start_movie();
                } else if self == Shelf {
                    state.book.start_shelf();
                }
                state.studio.page = Page::Book;
                return Ok(());
            }
            Settings => {
                state.studio.editing = state.studio.settings.clone();
                state.studio.page = Page::Settings;
                return Ok(());
            }
        };
        state.dispatch(app, ctx, action)
    }
}

impl State {
    pub(super) fn commands(&mut self, app: &mut PhotocraftApp, ui: &mut Ui) -> Result<(), String> {
        let area = ui.max_rect().shrink(10.);
        let kana = self.studio.settings.kana;
        if action(ui, Rect::from_min_size(area.min, vec2(112., 44.)), if kana { "えにもどる" } else { "絵に戻る" }, false) {
            self.studio.reset();
            return Ok(());
        }
        ui.painter().text(
            area.center_top() + vec2(0., 22.),
            Align2::CENTER_CENTER,
            if kana { "できること" } else { "操作一覧" },
            FontId::proportional(24.),
            screen::INK,
        );
        let bar = area.min + vec2(0., 54.);
        let search = egui::TextEdit::singleline(&mut self.studio.query)
            .id(egui::Id::unique("tokapen.child-search"))
            .char_limit(40)
            .font(FontId::proportional(17.))
            .margin(10)
            .text_color(screen::INK)
            .hint_text("操作を検索　まほう、しゃしん、PDF…");
        let input = ui.put(Rect::from_min_size(bar, vec2((area.width() - 101.).max(36.), 44.)), search);
        if std::mem::take(&mut self.studio.search_requested) {
            input.request_focus();
        }
        let clear = action(ui, Rect::from_min_size(bar + vec2(area.width() - 92., 0.), vec2(92., 44.)), "クリア", false);
        if clear {
            self.studio.query.clear();
            input.request_focus();
        }
        if clear || input.changed() {
            self.studio.section = None;
        }
        let query = normalized(&self.studio.query);
        let mut list = area;
        list.set_top(bar.y + 50.);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
        let mut scroll = egui::ScrollArea::vertical().id_salt(("child.commands", self.studio.section)).auto_shrink([false, false]);
        if clear || input.changed() {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let mut chosen = None;
        let section = self.studio.section;
        let overview = section.is_none() && query.is_empty();
        scroll.show(&mut child, |ui| {
            let cols = if section.is_some() { 1 } else { ((ui.available_width() / 274.) as usize).clamp(1, 3) };
            let mut groups = results(&query);
            if let Some(selected) = section {
                groups.retain(|(title, _)| *title == selected);
            }
            if groups.is_empty() {
                ui.label(egui::RichText::new("見つかりません。クリアで一覧に戻れます。").size(18.).color(screen::INK));
            }
            for row in groups.chunks(cols) {
                let entries = row
                    .iter()
                    .map(|(title, entries)| {
                        let all = normalized(title).contains(&query);
                        entries.iter().copied().filter(|e| all || matches_entry(*e, &query)).take(if overview { 4 } else { usize::MAX }).collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let h = entries.iter().map(Vec::len).max().unwrap_or(0) as f32 * 46. + 49.;
                let (_, block) = ui.allocate_space(vec2(ui.available_width(), h));
                let w = block.width() / cols as f32;
                for (i, ((title, _), items)) in row.iter().zip(entries).enumerate() {
                    let origin = block.min + vec2(i as f32 * w + 4., 0.);
                    ui.painter().text(origin + vec2(8., 22.), Align2::LEFT_CENTER, *title, FontId::proportional(18.), screen::INK);
                    if query.is_empty() {
                        let index = SECTIONS.iter().position(|(name, _)| name == title).expect("known section");
                        let more = Rect::from_min_size(origin + vec2(w - 124., 2.), vec2(114., 39.));
                        let label = match (overview, kana) {
                            (true, true) => "すべてみる",
                            (true, false) => "すべて見る",
                            (false, true) => "いちらんへ",
                            (false, false) => "一覧に戻る",
                        };
                        let response = screen::named_button(ui, more, label, screen::SELECTED, false, &format!("commands.group.{index}"));
                        ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(*title));
                        if response.clicked() {
                            self.studio.section = overview.then_some(*title);
                            ui.ctx().request_repaint();
                        }
                    }
                    for (j, (command, text, reading, _)) in items.iter().copied().enumerate() {
                        let r = Rect::from_min_size(origin + vec2(0., 47. + j as f32 * 46.), vec2(w - 10., 42.));
                        let label = match command {
                            Command::Tools if self.kit.hide_tools || self.kit.focused => "筆の棚を出す",
                            Command::Palette if self.kit.hide_palette || self.kit.focused => "色の棚を出す",
                            Command::Focus if self.kit.focused => "道具を戻す",
                            _ if kana => reading,
                            _ => text,
                        };
                        let reason = command.blocked(self, app);
                        let active = match command {
                            Command::Ink | Command::Paint => Some(self.color_layer(app) == (command == Command::Paint)),
                            Command::Still => Some(self.studio.settings.still),
                            _ => None,
                        };
                        let response = screen::state_hit(ui, r, &command.id(), label, reason.is_none(), active);
                        if let Some(reason) = reason {
                            ui.ctx().accesskit_node_builder(response.id, |n| n.set_description(reason));
                        }
                        if response.clicked() && reason.is_none() {
                            chosen = Some(command);
                        }
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let focus = response.has_focus() || response.hovered() || active == Some(true);
                        let fill = if focus { screen::SELECTED } else { Color32::WHITE };
                        ui.painter().rect(r, 9, fill, (if focus { 2. } else { 0. }, screen::EDGE), egui::StrokeKind::Inside);
                        let offset = if command == Command::Erase {
                            screen::icons::clear_icon(ui.painter(), r.left_center() + vec2(22., 0.), 0.72);
                            40.
                        } else {
                            13.
                        };
                        let ink = if reason.is_some() { screen::EDGE } else { screen::INK };
                        let y = if reason.is_some() { -9. } else { 0. };
                        ui.painter().text(r.left_center() + vec2(offset, y), Align2::LEFT_CENTER, label, FontId::proportional(16.), ink);
                        if let Some(msg) = reason {
                            ui.painter().text(r.left_center() + vec2(offset, 10.), Align2::LEFT_CENTER, msg, FontId::proportional(12.), screen::EDGE);
                        }
                    }
                }
            }
        });
        if let Some(cmd) = chosen {
            input.surrender_focus();
            cmd.run(self, app, ui.ctx())?;
            ui.ctx().request_repaint();
        }
        Ok(())
    }

    pub(super) fn shortcuts(&mut self, ui: &mut Ui) {
        if top(ui, "ショートカット") {
            self.studio.reset();
            return;
        }
        let mut area = ui.max_rect().shrink(12.);
        area.set_top(area.top() + 64.);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let mac = cfg!(target_os = "macos");
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
            for (key, name) in [
                ("?", "ショートカット"),
                (if mac { "⌘ K" } else { "Ctrl + K" }, "操作を検索"),
                ("1 / 2 / 3", "太さを選ぶ"),
                (if mac { "⌘ Z" } else { "Ctrl + Z" }, "戻す"),
                (if mac { "⇧ ⌘ Z" } else { "Ctrl + Y" }, "やり直す"),
                ("Tab / Shift + Tab", "次の組 / 前の組"),
                ("← ↑ ↓ →", "移動"),
                ("Enter / Space", "選ぶ"),
                ("Esc", "一つ戻る"),
            ] {
                let (_, r) = ui.allocate_space(vec2(ui.available_width(), 48.));
                ui.painter().rect_filled(r, 10, Color32::WHITE);
                ui.painter().text(r.center() - vec2(12., 0.), Align2::RIGHT_CENTER, key, FontId::proportional(16.), screen::INK);
                ui.painter().text(r.center() + vec2(12., 0.), Align2::LEFT_CENTER, name, FontId::proportional(16.), screen::INK);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_lookup_supports_old_names_and_unique_ids() {
        let mut ids = std::collections::HashSet::new();
        for (_, entries) in SECTIONS {
            for e in *entries {
                assert!(ids.insert(e.0.id()));
            }
        }
        for term in ["まほう", "しゃしん", "ぺん", "やりなおし", "PDF", "いろをぬる", "操作ではない文字"] {
            assert_eq!(results(term).is_empty(), term == "操作ではない文字");
        }
        for term in ["おとな", "筆圧", "すべて保存", "外部ヘルプ", "file.saveAll", "help.open"] {
            assert!(results(term).is_empty());
        }
        for term in [
            "文字スタンプ",
            "もじ",
            "ひらがな",
            "記号",
            "123",
            "なぞり",
            "道を",
            "魚の型",
            "ぱらぱら",
            "展示棚",
            "動きを減らす",
            "どっとえ",
            "ぜんぶけす",
            "ひんと",
        ] {
            assert!(!results(term).is_empty(), "{term}");
        }
        assert_eq!(SECTIONS.len(), 6);
    }
}
