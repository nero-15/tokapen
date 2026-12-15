# 作業台

## 2026-12-15 開発基盤

正式な fork の codex/tokapen を PhotoCraft 85bd4c8947ae0dcaa06496c4905567deff99a659 から分岐。上流の文書と作業手順を分離し、ロゴと上流用 GitHub 設定を除いた。Rust と Cargo.lock に変更なし。

- BASE-01 で Cutset の検査を移植。辞書2点を展開して検査し、3件の誤検出を内容と行範囲で特定した。
- BASE-02 で仕様グラフと検証ループを追加。独立レビューで指摘された空の試験群と必須依存の欠落を拒否する。初見レビューを受けて、新規クローンでの upstream 設定手順を追加した。
- `cargo +1.99.1 metadata --locked --no-deps --offline --format-version 1` は exit 0、29メンバー。ビルドは未実施。指定の Rust 1.100.0 と Windows での検証は WIN-01 で行う。

## 再クローン後の検証

`python3 tools/tokapen_harness.py verify` で全 index と自動試験が exit 0。初見レビューで SSH と HTTPS の動作差を、保守レビューで Git 設定による照会先の書き換えを確認し、テストを追加した。新規ブランチの公開済み履歴は設定を隔離した Git で問い合わせる。

## 次の確認

`python3 tools/tokapen_harness.py show WIN-01` から[候補の評価](upstream-sync.md)へ進む。Windows 実機、描画、印刷、KID-01〜06 は未確認。上流の xtask には移動前の docs パスを使う処理がある。上流文書の再生成はパスを確認してから行う。
