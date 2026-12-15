# 作業台

[文書一覧](../README.md) · [マイルストーン](milestones.md) · [初回検証版の記録](history.md)

**次は M4 の Windows 実機確認。** `python3 tools/tokapen_harness.py show WIN-01` で対象を確認し、[実機チェック](../verification/README.md)を開く。ペン入力、強制終了後の復旧、A4 印刷、本人による受入は未確認。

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
