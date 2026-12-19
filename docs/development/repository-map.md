# tokapen のディレクトリ案内

[デスクトップの起動処理](../../apps/photocraft/src/main.rs)で `enable_tokapen()` を探すと、[子ども画面の入口](../../crates/ui-egui/src/tokapen/mod.rs)にたどり着く。PhotoCraft から引き継いだ [Cargo ワークスペース](../../Cargo.toml)では、パッケージ名と Windows の実行ファイル名に `photocraft` が残る。

## ルート直下の見分け方

| 目的 | フォルダー・ファイル |
| --- | --- |
| tokapen の変更箇所 | [起動](../../apps/photocraft/) · [子ども画面](../../crates/ui-egui/src/tokapen/) · [手順と仕様](../README.md) |
| 日常の検査 | [tools](../../tools/) · [Git フック](../../.githooks/) · [作業ルール](../../AGENTS.md) |
| 共通エンジンと素材 | [crates](../../crates/) · [assets](../../assets/) · [licenses](../../licenses/) |
| 上流のビルドと補助資料 | `xtask/`、`scripts/`、`packaging/`、`nix/`、`book/`、`scorecard/`、`perf/`。上流との同期や相対パスのため位置を維持する |
| 手元だけの成果物 | `target/` 以下にコンパイラ、テスト用の作品、生成した ZIP を置く。Git には追加しない |

## 操作からコードを探す

| 調べたいこと | 読む順番 |
| --- | --- |
| 起動して白い紙が出るまで（KID-01・14） | [画面の分岐](../../crates/ui-egui/src/app/frame.rs) → [トップ](../../crates/ui-egui/src/tokapen/home.rs) → [画面遷移](../../crates/ui-egui/src/tokapen/navigation.rs) → [`make_paper`](../../crates/ui-egui/src/tokapen/paper.rs)。`file.new` で白紙を作り、`layer.new.layer` で描画用レイヤーを重ねる。 |
| 見本を確認して書き出す（KID-15） | [確認と再試行](../../crates/ui-egui/src/tokapen/export.rs) → [画像合成とPDF配置](../../crates/ui-egui/src/tokapen/export/image.rs) → [保存先と連番](../../crates/ui-egui/src/tokapen/export/files.rs) |
| 登録した写真を使う（KID-16） | [写真の加工](../../crates/ui-egui/src/tokapen/photo.rs) → [アルバム](../../crates/ui-egui/src/tokapen/album.rs) |
| 効果を試す（KID-17） | [試し描き](../../crates/ui-egui/src/tokapen/magic.rs)と[実際の筆](../../crates/ui-egui/src/tokapen/brushes.rs) |
| 原画を残す（KID-18） | [一覧のコピー操作](../../crates/ui-egui/src/tokapen/gallery.rs) → [別IDで保存](../../crates/ui-egui/src/tokapen/store.rs) |
| 「もっと」と見本（KID-19〜22） | [追加機能と拡大](../../crates/ui-egui/src/tokapen/studio.rs) → [紙と層](../../crates/ui-egui/src/tokapen/studio/sheets.rs) · [色の採取](../../crates/ui-egui/src/tokapen/studio/palette.rs) · [配置と遊び](../../crates/ui-egui/src/tokapen/collage.rs) · [絵本](../../crates/ui-egui/src/tokapen/book.rs) |
| 入力の検証（BASE-03） | [合成軌跡と遅延](../../crates/ui-egui/src/tokapen/latency.rs) · [安定した操作ID](../../crates/ui-egui/tests/tokapen_ids.rs) |
| 道具、色、太さ、取り消し（KID-02・03） | [画面](../../crates/ui-egui/src/tokapen/screen.rs) → [配置](../../crates/ui-egui/src/tokapen/screen/layout.rs)・[操作](../../crates/ui-egui/src/tokapen/screen/controls.rs)・[アイコン](../../crates/ui-egui/src/tokapen/screen/icons.rs) → [道具の状態](../../crates/ui-egui/src/tokapen/model.rs) → [命令への変換と履歴](../../crates/ui-egui/src/tokapen/paper.rs)。入力制限は [アプリの入力処理](../../crates/ui-egui/src/app.rs)から [入力フィルター](../../crates/ui-egui/src/tokapen/input.rs)を呼ぶ。 |
| 「さくひん」と自動保存（KID-04） | [一覧](../../crates/ui-egui/src/tokapen/gallery.rs) → [保存・再読込](../../crates/ui-egui/src/tokapen/store.rs) → [保存のタイミング](../../crates/ui-egui/src/tokapen/store/clock.rs)と[作品フォルダー・世代管理](../../crates/ui-egui/src/tokapen/store/files.rs)。 |
| 印刷する前の確認と送信（KID-05） | [プレビューと送信](../../crates/ui-egui/src/tokapen/print.rs) → [枚数制限](../../crates/ui-egui/src/tokapen/print/limit.rs) → [印刷命令](../../crates/engine-core/src/cmd/print_cmds.rs)。送信成功と紙への印刷完了は別に確認する。 |
| 遊びと色（KID-07〜10） | [ブラシ](../../crates/ui-egui/src/tokapen/brushes.rs) · [道具](../../crates/ui-egui/src/tokapen/model.rs) · [色と紙](../../crates/ui-egui/src/tokapen/screen.rs) |
| 混色・再生・ぬりえ（KID-11〜13） | [色の決定](../../crates/ui-egui/src/tokapen/mix.rs) · [縮小画像の再生](../../crates/ui-egui/src/tokapen/replay.rs) · [バケツの範囲](../../crates/ui-egui/src/tokapen/bucket.rs) · [線画](../../crates/ui-egui/src/tokapen/photo/lines.rs) |
| 機能一覧と写真（UX-01・02・04） | [一覧](../../crates/ui-egui/src/tokapen/adult.rs) · [検索対象](../../crates/ui-egui/src/tokapen/adult/catalog.rs) · [写真から新しい紙へ](../../crates/ui-egui/src/tokapen/photo.rs) |
| スタジオへの切り替え（KID-06、UX-09） | [入口](../../crates/ui-egui/src/tokapen/navigation.rs) → [編集画面](../../crates/ui-egui/src/tokapen/adult/workspace.rs) → [復帰と終了](../../crates/ui-egui/src/tokapen/lifecycle.rs)。[筆棚](../../crates/ui-egui/src/tokapen/screen/shelf.rs) · [文字](../../crates/ui-egui/src/tokapen/typography.rs) · [Mac印刷](../../crates/engine-core/src/cmd/print_cmds/tokapen_macos.rs) |

## tokapen と上流の境界

子どもと大人は同じ編集セッションと作品を使う。`child_canvas` が有効な間は子ども向けの操作に絞り、[キャンバス](../../crates/ui-egui/src/canvas/document_display.rs)や [作品形式](../../crates/format/)を共有する。大人の入口は誤操作を防ぐためのもの。通常起動では外部ファイルを取り込まず、許可された制御サーバーの起動は別経路を使う。

Windows の[設定フォルダー](../../crates/automation/src/app_dirs.rs)と[作品の保存先](../../crates/ui-egui/src/tokapen/mod.rs)は別に決まる。ポータブル版の設定は実行ファイルの隣の `tokapenData`、作品は通常 `%LOCALAPPDATA%\tokapen\art` にある。テスト時は [専用フォルダーを指定する](harness.md)。

## 開発と配布の入口

- [仕様一覧](../specs/README.md)と[依存グラフ](../specs/data/graph.json)を[ハーネス](../../tools/tokapen_harness.py)が照合する。画面と編集結果の試験は [tokapen/tests.rs](../../crates/ui-egui/src/tokapen/tests.rs) から読む。
- Windows の ZIP は [専用スクリプト](../../tools/package-tokapen.py)で作る。[使い方](../manual/README.md)と[大人向け手順](../manual/windows.md)も同梱するため、置き場所を変えるときは配布試験も確認する。
- [PhotoCraft の資料](../reference/photocraft/README.md)は分岐元の記録。上流の [xtask](../../xtask/src/main.rs) にある `parity` と `scorecard` は移動前の `docs/` 直下を参照する。[同期手順](upstream-sync.md)で変更範囲を確認する。

[開発ハンドブックへ戻る](README.md)
