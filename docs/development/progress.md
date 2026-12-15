# 作業台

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

## 次の確認

[検証手順](harness.md)の Rust テスト結果を確認し、`python3 tools/tokapen_harness.py show WIN-01` から[Windows 手順書](../manual/windows.md)へ進む。Windows 実機での起動、ペン、強制終了後の復旧、A4 印刷、本人による KID-01〜06 の受入は未確認。上流の xtask には移動前の docs パスを使う処理がある。
