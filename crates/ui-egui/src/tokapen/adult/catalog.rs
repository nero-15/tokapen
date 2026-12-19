//! Japanese shortcuts to existing menu rows. Keep the engine and UI as the only command handlers.
pub(super) struct Item {
    pub group: &'static str,
    pub label: &'static str,
    pub command: &'static str,
    keywords: &'static str,
}

// Match explicit local intents only. User text never becomes a command argument.
pub(super) fn intent(query: &str) -> Option<(&'static str, &'static str)> {
    let q = query.trim();
    if q.split_whitespace().count() != 1 {
        return None;
    }
    [
        (&["明るく", "暗い", "あかるく"][..], "image.adjustments.brightnessContrast", "明るさを少しずつ上げて見比べます。"),
        (&["切り抜", "切りぬ", "トリミング"], "image.crop", "残す部分を選択してから切り抜きます。原本は別名で保存できます。"),
        (&["余白", "よはく"], "image.canvasSize", "カンバスを広げて追加する部分の色を白にします。"),
        (&["書き出", "かきだ", "画像にしたい"], "file.export.exportAs", "画像のコピーを作ります。形式と保存先を選んでください。"),
    ]
    .into_iter()
    .find(|(words, _, _)| words.iter().any(|w| q.contains(w)))
    .map(|(_, command, hint)| (command, hint))
}
impl Item {
    pub fn matches(&self, query: &str) -> bool {
        if let Some((command, _)) = intent(query) {
            return self.command == command || self.command == "file.open";
        }
        let command = self.command.to_ascii_lowercase();
        query.split_whitespace().all(|term| {
            let term = term.to_ascii_lowercase();
            [self.group, self.label, self.keywords, &command].iter().any(|value| value.contains(term.as_str()))
        })
    }
}

const fn item(group: &'static str, label: &'static str, command: &'static str, keywords: &'static str) -> Item {
    Item { group, label, command, keywords }
}

const OPEN: &str = "写真を開く・表示";
const LIGHT: &str = "光と色";
const SIZE: &str = "サイズと向き";
const EFFECTS: &str = "質感と加工";
const LAYERS: &str = "編集とレイヤー";
const SAVE: &str = "保存と書き出し";
pub(super) const GROUPS: &[&str] = &[OPEN, LIGHT, SIZE, EFFECTS, LAYERS, SAVE];

pub(super) const ITEMS: &[Item] = &[
    item(OPEN, "写真を開く", "file.open", "読み込み ファイル 画像を開く"),
    item(OPEN, "新しい画像", "file.new", "新規 作成 白紙"),
    item(OPEN, "画面に合わせる", "view.fitOnScreen", "全体 ズーム"),
    item(OPEN, "実際のピクセル", "view.actualPixels", "等倍 100%"),
    item(LIGHT, "明るさ・コントラスト", "image.adjustments.brightnessContrast", "暗い 明るく"),
    item(LIGHT, "色相・彩度", "image.adjustments.hueSaturation", "鮮やか 色味"),
    item(LIGHT, "トーンカーブ", "image.adjustments.curves", "階調"),
    item(LIGHT, "白黒にする", "image.adjustments.blackWhite", "モノクロ"),
    item(SIZE, "選択範囲を切り抜く", "image.crop", "トリミング"),
    item(SIZE, "画像サイズ", "image.imageSize", "解像度 拡大 縮小 リサイズ"),
    item(SIZE, "カンバスサイズ", "image.canvasSize", "余白 キャンバス"),
    item(SIZE, "右に90度回転", "image.imageRotation.90cw", "時計回り 縦 横"),
    item(SIZE, "左右を反転", "image.imageRotation.flipCanvasHorizontal", "ミラー 鏡"),
    item(EFFECTS, "ぼかし（ガウス）", "filter.blur.gaussianBlur", "ぼかす フィルター"),
    item(EFFECTS, "シャープにする", "filter.sharpen.unsharpMask", "くっきり 輪郭"),
    item(EFFECTS, "ノイズを軽減", "filter.noise.reduceNoise", "ざらつき"),
    item(EFFECTS, "モザイク", "filter.pixelate.mosaic", "ピクセル"),
    item(LAYERS, "元に戻す", "edit.undo", "取り消し"),
    item(LAYERS, "やり直す", "edit.redo", "進む"),
    item(LAYERS, "新規レイヤー", "layer.new.layer", "追加"),
    item(LAYERS, "レイヤーを複製", "layer.duplicate", "コピー"),
    item(SAVE, "別名で保存", "file.saveAs", "名前を付けて pcraft psd"),
    item(SAVE, "画像を書き出し", "file.export.exportAs", "エクスポート png jpg jpeg"),
];
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_multiple_terms_in_any_order() {
        let find = |q: &str| ITEMS.iter().filter(|item| item.matches(q)).map(|item| item.command).collect::<Vec<_>>();
        assert_eq!(find(" 明るさ　色 "), ["image.adjustments.brightnessContrast"]);
        assert_eq!(find("PNG 書き出し"), ["file.export.exportAs"]);
        assert_eq!(find("GAUSSIAN"), ["filter.blur.gaussianBlur"]);
        assert_eq!(find("   ").len(), ITEMS.len());
        assert!(find("撮影位置").is_empty());
    }

    #[test]
    fn commands_are_unique_and_have_a_group() {
        for (i, item) in ITEMS.iter().enumerate() {
            assert!(!ITEMS[..i].iter().any(|other| other.command == item.command));
            assert!(GROUPS.contains(&item.group));
        }
    }
}

#[test]
fn local_search_only_returns_reviewed_actions() {
    for (q, id) in [
        ("写真を明るくしたい", "image.adjustments.brightnessContrast"),
        ("切り抜き", "image.crop"),
        ("白い余白を足す", "image.canvasSize"),
        ("画像を書き出す", "file.export.exportAs"),
    ] {
        let matches: Vec<_> = ITEMS.iter().filter(|i| i.matches(q)).map(|i| i.command).collect();
        assert_eq!(matches, ["file.open", id]);
    }
    assert!(!ITEMS.iter().any(|i| i.matches("https://invalid.example/command")));
}
