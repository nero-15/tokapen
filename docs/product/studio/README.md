# tokapen の画面設計

**現行の画面**　[スタジオの起動・編集・復帰](studio-ux09.md) · [UX-09 の要件](../../specs/drawing/requirements.md#ux-09)　以下の初期案と異なる部分は UX-09 を優先する。

**UX-08 の設計と画面見本**　[親課題 #73](https://github.com/nero-15/tokapen/issues/73) · [描くときの設計](drawing.md) · [写真・作品・書き出し・印刷](files.md) · [現在の操作](../../manual/README.md)

最初に見えるのは、ペンギンが描いた線、その先にある新しい紙、そして前に描いた自分の絵。描き始めたら、ペンギンは左上の小さなホームボタンに戻る。次にどんな線が出るか、何を描いたかを、文字を追う前に目で選べるようにする。

![再開時のホーム。左にペンギン、中央に新しい紙と写真、右に前の作品、下に最近の作品と背景](home.png)

## 文字と色

見出しは Mac のヒラギノ丸ゴ ProN W4、Windows のメイリオ太字が端末にあれば利用する。未導入時や欠字は既存の UI フォント群で補う。フォントファイルは取得・再配布しない。操作文字は標準の日本語書体、桁を比較する数値には等幅を使う。通常の操作文字は16〜18 pt、補助は14 ptを基準とし、狭い棚では短い名前と読みの切替を使う。背景は白・淡い水色、本文は濃紺。文字は4.5対1以上、選択枠は3対1以上を検査する。

## 画面見本

[ホームの乗り物棚](vehicles-home.png) · [乗り物10枚の一覧](vehicles.png) · [実装と検証の記録](../../development/progress.md)

1366 × 768 の等倍で確認する。見本の絵や写真、作品名、件数、機器名はすべて架空。状態を比べるための静止画で、実機の試験結果は含まない。

| やりたいこと | 画面を開く | 見てほしいところ |
| --- | --- | --- |
| すぐ描く | [初回](first.png) · [再開](home.png) | 新しい紙は同じ位置。右の見本と下の棚は作品の有無で変わる |
| 線と色を選ぶ | [描画](draw.png) · [筆一覧](brushes.png) | 紙を狭めず、筆跡から直接選べるか |
| 操作を覚える | [操作一覧](actions.png) · [キー早見表](keys.png) · [文字と読み方](type.png) | 名前を知らなくても辿れ、慣れれば短縮できるか |
| たくさんの絵を見比べる | [作品32枚](gallery.png) | 選ぶ前に絵と更新日を見分けられるか |
| 画像を使う | [複数取り込み](import.png) · [写真の配置](photo.png) · [背景20枚](backgrounds.png) | 自分の写真と用意された背景を混同しないか |
| 形を変えて渡す | [範囲・サイズ・形式](export.png) · [名前と保存先](save.png) | 何が欠けるか、どこにできるかを決定前に確認できるか |
| 紙に出す | [送れないとき](print.png) · [送れるとき](ready.png) | 未送信と受付済みを混同せず、同じ絵を2枚送らないか |

## 最初の30秒

![初回のホーム。お手本と6種の筆から始められる](first.png)

- **初回**　「新しく描く」は1回で白紙へ。名前・サイズ・保存先の入力は不要。最初の筆を選んでも白紙を開く。クジラは「お手本を見て描く」で紙の横に置き、原画に焼き込まない。
- **再開**　右は最後に開いた紙の「つづきから」。下にそれ以外の最近の6枚を並べる。1枚しかないときは筆の棚を残す。続きが一時的に読めないときは復旧の案内へ。空の作品で置き換えない。
- **画面の行き来**　ホーム・作品から「スタジオ」、編集画面から「子ども画面へ」。写真の追加と保存先は1操作で OS の選択を開く。保存失敗時は絵を閉じず、やり直せるようにする。

## 紙を開いたら

![筆跡の並ぶ左の棚と右の56色。中央はA4横の原画](draw.png)

「足あと」を押したら、そのまま歩かせる。止まって試したいときだけ筆一覧を開く。強さの設定を終えないと描けない手順は置かない。道具・キー・文字の判断は[描画設計](drawing.md)へ。

## 選んだ絵をどう渡すか

![作品を正方形に切り抜く範囲と書き出し形式のプレビュー](export.png)

同じクジラをアイコンにするなら正方形、紙で渡すなら全体をA4横へ。元の絵はどちらも変わらない。最後に[保存先](save.png)を選ぶ。印刷が使えないときも作業を失わない。[入出力の設計](files.md)に各操作の中止・失敗・再開条件をまとめた。

## 実装と評価の順番

| 順番 | 作業 | 確認する結果 |
| --- | --- | --- |
| 先に | [#74](https://github.com/nero-15/tokapen/issues/74) の印刷案内、[#76](https://github.com/nero-15/tokapen/issues/76) の文字、[#86](https://github.com/nero-15/tokapen/issues/86) の取込入口、[#90](https://github.com/nero-15/tokapen/issues/90) の寸法、[#93](https://github.com/nero-15/tokapen/issues/93) の保存先 | 未対応時も出口がある。原画、写真、保存先の扱いが決まる |
| 描く | [#77](https://github.com/nero-15/tokapen/issues/77) ホーム、[#80](https://github.com/nero-15/tokapen/issues/80) 描画、[#81](https://github.com/nero-15/tokapen/issues/81) 直接選択、[#82](https://github.com/nero-15/tokapen/issues/82) 筆一覧、[#83](https://github.com/nero-15/tokapen/issues/83) 操作一覧、[#84](https://github.com/nero-15/tokapen/issues/84) キー、[#85](https://github.com/nero-15/tokapen/issues/85) 色 | 白紙まで1操作。足あとも1回の選択で描け、1筆ずつ戻せる |
| 探す | [#78](https://github.com/nero-15/tokapen/issues/78) 密度、[#79](https://github.com/nero-15/tokapen/issues/79) 選択、[#87](https://github.com/nero-15/tokapen/issues/87) 取込保護、[#88](https://github.com/nero-15/tokapen/issues/88) 背景、[#89](https://github.com/nero-15/tokapen/issues/89) 配置 | たくさんの作品や写真を扱い、一覧に戻っても位置を見失わない |
| 渡す | [#91](https://github.com/nero-15/tokapen/issues/91) トリミング、[#92](https://github.com/nero-15/tokapen/issues/92) 形式、[#94](https://github.com/nero-15/tokapen/issues/94) 一括出力、[#75](https://github.com/nero-15/tokapen/issues/75) Mac印刷 | 選んだ見本と出力が一致する。中止でファイルが増えない |
| 通し | [#95](https://github.com/nero-15/tokapen/issues/95) の合成試験と [#16](https://github.com/nero-15/tokapen/issues/16) 初見評価、[#17](https://github.com/nero-15/tokapen/issues/17) Macファイル選択、[#7](https://github.com/nero-15/tokapen/issues/7) Windows実機 | 操作代行・自動試験・本人の使用・実機印刷を分けて記録する |

[現行の受入条件](../../specs/drawing/requirements.md)と[現行の設計](../../specs/drawing/design.md)は引き続き有効。各Issueの対象IDについて要件、設計、作業、依存グラフ、画面試験を一緒に見直す。全消去の移動、狭い画面での折り畳み、表示名、入出力の権限変更を暗黙に採用しない。

## 素材

[採用済みの横組みロゴ・全身イラスト・アプリアイコン](../../../assets/app-icon/README.md)を使う。翼は背中と同じ紺、ペン先の抜きは白、pen は水色。ロゴを文字で組み直さない。ホーム以外では絵の上にキャラクターを重ねない。通常版・Nightly のアイコンは既存素材を維持し、各OSの小サイズと起動中の表示を確認する。

見本用のクジラ、作品、写真、背景はこの設計用に画像生成ツールで制作した架空の作例。画面中の図記号と筆跡は説明用。実作品、第三者サービスの画面、配布用フォントファイルは含まない。ブランド素材の扱いは[既存の表記](../../../assets/app-icon/LICENSE.txt)に従う。背景を製品に同梱する場合は [#88](https://github.com/nero-15/tokapen/issues/88) で原画、来歴、利用条件と出力品質を個別に確認する。
