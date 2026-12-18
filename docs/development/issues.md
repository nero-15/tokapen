# 開発課題を探す

**UX-08 の画面設計**　[親課題 #73 と個別23件](https://github.com/nero-15/tokapen/issues/73) · [画面見本と実装順](../product/studio/README.md)。実装・試験前の課題は開いたまま管理する。

[体験設計](../product/README.md) · [検証シナリオ](../verification/experience.md) · [作業台](progress.md) · [GitHubの未完了一覧](https://github.com/nero-15/tokapen/issues?q=is%3Aissue%20is%3Aopen)

## 実装を確認する入口

[子ども向けの手順](../manual/README.md)と[保護者向けの手順](../manual/mac.md)から実際の操作を試せる。実装と試験の対応は次の表からたどる。チェックは個別条件ごとに付け、実機や本人の試験が残っているものは区別する。

| 何を確かめるか | 受入条件 | 主な検証先 |
| --- | --- | --- |
| ホームから出力まで | [UX-08](../specs/drawing/tasks.md#ux-08) | `home.rs`、`gallery/tests.rs`、`backgrounds.rs`、`tokapen_ids.rs`、`tokapen_workflow.rs` |
| 筆と効果・模様・ヒント | [KID-19](../specs/drawing/tasks.md#kid-19) | `magic/tests.rs`、`brushes/tests.rs` |
| 写真・シール・なぞり絵・水族館 | [KID-20](../specs/drawing/tasks.md#kid-20) | `album/tests.rs`、`collage/tests.rs` |
| 書き出し・絵本・額・展示 | [KID-21](../specs/drawing/tasks.md#kid-21) | `export/tests.rs`、`book/tests.rs` |
| 拡大・線と色・紙・複製 | [KID-22](../specs/drawing/tasks.md#kid-22) | `studio/tests/zoom_and_layers.rs`、`store/tests/copy.rs` |
| 操作しやすさ・大人画面・復旧 | [UX-06](../specs/drawing/tasks.md#ux-06)・[UX-07](../specs/drawing/tasks.md#ux-07) | `screen/usability.rs`、`adult.rs`、`tokapen_workflow.rs`、`store/tests.rs` |
| 入力遅延・検証の再開・画面操作 | [BASE-03](../specs/foundation/tasks.md#base-03) | `latency.rs`、`tools/test_harness.py`、`tokapen_ids.rs` |

## 通しで確かめる順番

**白紙を開く → 魚を描く → 目を拡大して直す → 線を残して塗る → 保存して再開 → 画像かPDFで贈る。** 同じ操作を写真台紙でも試す。[自動検査の範囲](harness.md)と[実機での結果](progress.md)を分けて記録する。

| 着手順 | 主な課題 | 判断に使う結果 |
| --- | --- | --- |
| 先に計測・保護 | [#49](https://github.com/nero-15/tokapen/issues/49) 入力遅延、[#65](https://github.com/nero-15/tokapen/issues/65) 作品保護、[#66](https://github.com/nero-15/tokapen/issues/66) アプリ検査、[#68](https://github.com/nero-15/tokapen/issues/68) 再現手順 | 現状の測定値と未実行の試験が分かり、実作品を持ち出さない |
| 紙と操作 | [#18](https://github.com/nero-15/tokapen/issues/18) トップ、[#55](https://github.com/nero-15/tokapen/issues/55) 選択状態、[#56](https://github.com/nero-15/tokapen/issues/56) キー操作、[#59](https://github.com/nero-15/tokapen/issues/59) 可読性 | 初めての一筆と、道具を替えて描き続けるまで |
| 直す | [#46](https://github.com/nero-15/tokapen/issues/46) 拡大、[#47](https://github.com/nero-15/tokapen/issues/47) 線と色、[#48](https://github.com/nero-15/tokapen/issues/48) 囲んで移動 | 戻したい所だけ戻り、他の画素が変わらない |
| 写真と出力 | [#21](https://github.com/nero-15/tokapen/issues/21) 写真選択、[#22](https://github.com/nero-15/tokapen/issues/22) 配置、[#19](https://github.com/nero-15/tokapen/issues/19) 画像、[#20](https://github.com/nero-15/tokapen/issues/20) PDF、[#61](https://github.com/nero-15/tokapen/issues/61) 結果表示 | 元写真・原画・出力ファイルが独立し、中止や失敗から戻れる |
| 並行する遊び | [#23](https://github.com/nero-15/tokapen/issues/23) 試し描きから [#24](https://github.com/nero-15/tokapen/issues/24) 光るペンへ。[#22](https://github.com/nero-15/tokapen/issues/22) 配置から [#33](https://github.com/nero-15/tokapen/issues/33) 自作シール、[#34](https://github.com/nero-15/tokapen/issues/34) 水族館へ | 紙を狭めず、本人が自分で始めてやめられる |

これは着手順の提案。P0 は先に確かめる候補、P1 は続く候補。候補の受入条件と進捗は GitHub で管理する。採用後は[仕様IDごとの受入条件](../specs/README.md)と[実際の検証結果](progress.md)を正とする。

## 目的別の索引

| 目的 | 機能候補 [#45](https://github.com/nero-15/tokapen/issues/45) | 制作・操作の改善 [#72](https://github.com/nero-15/tokapen/issues/72) |
| --- | --- | --- |
| 始める・見つける | [#18](https://github.com/nero-15/tokapen/issues/18) トップ、[#38](https://github.com/nero-15/tokapen/issues/38) なぞり、[#43](https://github.com/nero-15/tokapen/issues/43) 左利きと縦長 | [#51](https://github.com/nero-15/tokapen/issues/51) お手本、[#69](https://github.com/nero-15/tokapen/issues/69) 一筆のヒント、[#71](https://github.com/nero-15/tokapen/issues/71) 展示棚 |
| 描く・直す | [#39](https://github.com/nero-15/tokapen/issues/39) 型、[#40](https://github.com/nero-15/tokapen/issues/40) 色の再利用、[#41](https://github.com/nero-15/tokapen/issues/41) 図形、[#42](https://github.com/nero-15/tokapen/issues/42) 紙、[#44](https://github.com/nero-15/tokapen/issues/44) 複製 | [#46](https://github.com/nero-15/tokapen/issues/46) 拡大、[#47](https://github.com/nero-15/tokapen/issues/47) 線と色、[#48](https://github.com/nero-15/tokapen/issues/48) 部分編集、[#49](https://github.com/nero-15/tokapen/issues/49) 遅れ、[#50](https://github.com/nero-15/tokapen/issues/50) 筆圧 |
| 筆で遊ぶ | [#23](https://github.com/nero-15/tokapen/issues/23) 見本、[#24](https://github.com/nero-15/tokapen/issues/24) 光、[#25](https://github.com/nero-15/tokapen/issues/25) 道、[#26](https://github.com/nero-15/tokapen/issues/26) 削り、[#27](https://github.com/nero-15/tokapen/issues/27) 万華鏡、[#28](https://github.com/nero-15/tokapen/issues/28) リボン、[#29](https://github.com/nero-15/tokapen/issues/29) 毛並み、[#30](https://github.com/nero-15/tokapen/issues/30) 水彩、[#31](https://github.com/nero-15/tokapen/issues/31) 変形、[#32](https://github.com/nero-15/tokapen/issues/32) ドット | [#60](https://github.com/nero-15/tokapen/issues/60) 動きの調整 |
| 写真・動く作品 | [#21](https://github.com/nero-15/tokapen/issues/21) 写真、[#22](https://github.com/nero-15/tokapen/issues/22) 配置、[#33](https://github.com/nero-15/tokapen/issues/33) シール、[#34](https://github.com/nero-15/tokapen/issues/34) 水族館、[#35](https://github.com/nero-15/tokapen/issues/35) 経路、[#36](https://github.com/nero-15/tokapen/issues/36) パラパラ | [#57](https://github.com/nero-15/tokapen/issues/57) ドラッグの代替、[#62](https://github.com/nero-15/tokapen/issues/62) 無効な理由、[#70](https://github.com/nero-15/tokapen/issues/70) 大人の目的検索 |
| 仕上げる・贈る | [#19](https://github.com/nero-15/tokapen/issues/19) 画像、[#20](https://github.com/nero-15/tokapen/issues/20) PDF、[#37](https://github.com/nero-15/tokapen/issues/37) 絵本 | [#52](https://github.com/nero-15/tokapen/issues/52) 文字、[#53](https://github.com/nero-15/tokapen/issues/53) 額、[#54](https://github.com/nero-15/tokapen/issues/54) 折りカード、[#61](https://github.com/nero-15/tokapen/issues/61) 結果通知 |
| 操作を支える | [#16](https://github.com/nero-15/tokapen/issues/16) 初見の観察 | [#55](https://github.com/nero-15/tokapen/issues/55) 読み上げ、[#56](https://github.com/nero-15/tokapen/issues/56) キー、[#58](https://github.com/nero-15/tokapen/issues/58) 色の識別、[#59](https://github.com/nero-15/tokapen/issues/59) 文字 |
| 作品を守る・検証する | [#7](https://github.com/nero-15/tokapen/issues/7) Windows実機、[#17](https://github.com/nero-15/tokapen/issues/17) Mac標準選択 | [#63](https://github.com/nero-15/tokapen/issues/63) 未保存の編集、[#64](https://github.com/nero-15/tokapen/issues/64) 世代復旧、[#65](https://github.com/nero-15/tokapen/issues/65) 公開前保護、[#66](https://github.com/nero-15/tokapen/issues/66) 自動検査、[#67](https://github.com/nero-15/tokapen/issues/67) 再開、[#68](https://github.com/nero-15/tokapen/issues/68) 操作試験 |

## 実装へ移すとき

1. [仕様一覧](../specs/README.md)で既存IDの影響範囲を探す。新しい挙動の要件、設計、作業と依存関係をそろえる。Issue番号は追跡用に残す。
2. [検証ループ](harness.md)で失敗と修正結果を確認し、[操作試験](../verification/experience.md)で原画・履歴・出力を照合する。未確認は未確認として残す。
3. 使えるようになった操作だけを[子ども向け手順](../manual/README.md)と大人向け手順に移す。公開情報に実作品や端末情報を添付しない。

## これまでに採用したもの

- [#1](https://github.com/nero-15/tokapen/issues/1)、[#6](https://github.com/nero-15/tokapen/issues/6)、[#12](https://github.com/nero-15/tokapen/issues/12)、[#13](https://github.com/nero-15/tokapen/issues/13)、[#14](https://github.com/nero-15/tokapen/issues/14) で筆、色、紙を整理。[#2](https://github.com/nero-15/tokapen/issues/2) の色ページ案を右側の56色に置き換えた。
- [#3](https://github.com/nero-15/tokapen/issues/3)、[#4](https://github.com/nero-15/tokapen/issues/4)、[#5](https://github.com/nero-15/tokapen/issues/5)、[#10](https://github.com/nero-15/tokapen/issues/10)、[#15](https://github.com/nero-15/tokapen/issues/15) で大人の機能検索、写真の受け渡し、再読込を整えた。標準のファイル選択は [#17](https://github.com/nero-15/tokapen/issues/17) で引き続き確認する。
- [#8](https://github.com/nero-15/tokapen/issues/8)、[#9](https://github.com/nero-15/tokapen/issues/9)、[#11](https://github.com/nero-15/tokapen/issues/11) で混色、塗りの予告、再生を追加。試験範囲は[作業台](progress.md)に記録した。

[国内4製品](research-japan.md) · [海外の遊び6製品](research-play.md) · [海外の編集5製品](research-editor.md)

鏡は片羽から両羽を、花火は一筆から6方向の模様を作る。中心が混みすぎないよう花火は6方向から試した。花やハートはタップでも使えるよう数式で形を作る。写真は合成したコピーを背景にし、元画像を編集しても子どもの線がずれないようにする。各候補の追加調査は個別Issueの参考資料を参照。
