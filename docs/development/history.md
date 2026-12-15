# 以前の検証版の記録

[現在の作業台](progress.md) · 以下は各ビルド時点の記録です。

## 2026-12-15 開発基盤

正式な fork の codex/tokapen を PhotoCraft 85bd4c8947ae0dcaa06496c4905567deff99a659 から分岐。上流の文書と作業手順を分離し、ロゴと上流用 GitHub 設定を除いた。Rust と Cargo.lock に変更なし。

- BASE-01 で Cutset の検査を移植。辞書2点を展開して検査し、3件の誤検出を内容と行範囲で特定した。
- BASE-02 で仕様グラフと検証ループを追加。独立レビューで指摘された空の試験群と必須依存の欠落を拒否する。初見レビューを受けて、新規クローンでの upstream 設定手順を追加した。
- `cargo +1.99.1 metadata --locked --no-deps --offline --format-version 1` は exit 0、29メンバー。ビルドは未実施。指定の Rust 1.100.0 と Windows での検証は WIN-01 で行う。

## 再クローン後の検証

`python3 tools/tokapen_harness.py verify` で全 index と自動試験が exit 0。初見レビューで SSH と HTTPS の動作差を、保守レビューで Git 設定による照会先の書き換えを確認し、テストを追加した。新規ブランチの公開済み履歴は設定を隔離した Git で問い合わせる。

## 製品実装

初期候補から分岐後、fork の main 982dddc81cba762d0152a5ea733e302421f83f49 を取り込んだ。上流のワークフローと商標画像が戻らないことを確認。以後、main は製品ブランチとし、GitHub の Sync fork を直接適用しない。PKG-01 を含む Python ハーネスは exit 0（16 + 6 + 3 件）。KID-01〜06 は実機受入前。

## 2026-12-15 KID-01〜06、PKG-01 検証版

- Rust 1.99.1 で Mac 版と Windows x64 版のビルドは exit 0。Windows 版は LLVM-MinGW による未署名のクロスビルド。日本語カタログは craft-i18n.rev に固定した。
- Mac のテスト環境で初回の紙、線、一覧に1件の作品、保存ファイルを確認した。初見レビューで見つかった画像取り込み操作とスクロールバーを子ども画面から除き、修正版の画面で再確認した。保守レビューで翻訳の MIT 表示を追加した。
- UI 試験の初回は33件中30件成功。50筆の取り消しとやり直しを画素で照合した。描画出力の破棄と全消去後の比較方法に関するテスト3件を修正。再試験と起動側のテストは結果未確認。
- PKG-01 は PE32+ GUI x64、DLL 依存と同梱物29件を確認。ZIP の CRC と SHA-256 が一致した。端末固有パスの確認とバイナリの文字列に対する Gitleaks は検出なし。成果物は Git 管理外。

## 2026-12-15 上流同期と文書整理

[PhotoCraft 9d8f436d9a](https://github.com/storytold/photocraft/commit/9d8f436d9a2f9f6605035b49c7484d0892f9ac82) の41コミットを [tokapen efb26807d2](https://github.com/nero-15/tokapen/commit/efb26807d28f585665bc1fe46296ca8464f70e4e) に統合。変更は Rust 25ファイル。ぼかし、色調整、レイヤースタイルなどの修正を含む。依存、商標、外部配布設定に変更なし。

| 範囲 | 結果 |
| --- | --- |
| UI・保存・印刷制限 | Rust 1.99.1 で `cargo test --locked -p photocraft-ui-egui --lib tokapen` は33件合格。前回の3件も解消 |
| 通常起動 | `cargo test --locked -p photocraft --bin photocraft tokapen` は1件合格。外部ファイルを取り込まず終了操作を保つ |
| 上流の回帰試験 | 色調整、レイヤースタイル、パターン、スペルチェックの対象13件が合格。上流の全試験は未実施 |
| BASE-01 | フック試験17件合格。上流の課題 ID は履歴に限定して照合し、変更したファイルの拒否を独立レビューで確認 |
| PKG-01 | Mac から Windows x64 を再ビルドし、ZIP 29件のパス、DLL 依存、CRC、SHA-256、バイナリ文字列の Gitleaks 検査を通過 |
| DOC-01 | [文書一覧](../README.md)から使い方、構成、検証、開発を分離。現行文書の孤立と相対リンクの欠落を自動検査 |

`python3 tools/tokapen_harness.py verify` は exit 0。17件の秘密情報検査テスト、6件のグラフ、2件の文書、3件のパッケージ試験に合格。初見レビューで印刷回数と本人の試験条件を明記し、保守レビューでコード例を文書の導線に数えないようにした。

検証用ファイルは `tokapen-windows-x64-efb26807d2.zip`。SHA-256 は `3b29ebac1a79922996f6dcc9af8b327572553613402374b66b4db1d6526b71c0`。未署名で、ローカルの target にのみ作成した。

上流の古い文書は [reference](../reference/photocraft/README.md) に置く。上流の xtask は移動前のパスを使うため、[同期手順](upstream-sync.md)に沿って出力先を確認する。
