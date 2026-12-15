# 受入条件を一件ずつ検証する

リポジトリ直下で次を実行する。

```sh
python3 tools/tokapen_harness.py validate
python3 tools/tokapen_harness.py graph
python3 tools/tokapen_harness.py show KID-04
python3 tools/tokapen_harness.py impact KID-04
python3 tools/tokapen_harness.py ready
python3 tools/tokapen_harness.py loop --limit 1
python3 tools/tokapen_harness.py verify
```

1. validate は機能ディレクトリと3文書の見出しを照合し、未知の参照、重複、循環を拒む。graph は Mermaid 形式。矢印は前提から後続に向く。show は前提と文書の場所、impact は間接的な影響も返す。
2. ready は毎回再実行できる自動検証を依存順に並べる。loop は先頭から最大指定件数を実行し、失敗で止まる。verify はグラフに登録した自動検証をすべて行う。どちらも手動項目とその未解決の後続を unchecked として表示する。
3. guard は Git index 全体と隔離したフック試験、graph は依存と停止条件の試験、handbook は現行文書の相対リンクと到達性、package は配布物の構成試験。検証 ID と実行コマンドの対応は Python 側で固定する。JSON にシェル命令を入れない。作業ツリーの仕様・テストと index の内容が揃うよう、コミット対象を明示的にステージしてから再検証する。
4. exit 0 は自動検査の成功。review_pending の差分を別の担当者が確認する。manual は担当者が実機で確認する。作業台に ID、対象コミットまたは差分、コマンド、終了値、レビュー結果、未確認、次の操作を残す。生ログは保存しない。

## 日本語カタログの準備

初回のみリポジトリ直下の専用シェルで実行する。既に取得したカタログがある場合は次の検証で版を照合し、手元の変更を上書きしない。

```sh
set -e
catalog="$PWD/target/tokapen-build/i18n"
test ! -e "$catalog"
git init -q "$catalog"
git -C "$catalog" fetch --depth=1 https://github.com/storytold/craft-i18n.git "$(cat craft-i18n.rev)"
git -C "$catalog" checkout --detach FETCH_HEAD
```

## アプリ本体の検証

アプリの変更時は、上の検査に加えて下記を実行する。[日本語カタログ](https://github.com/storytold/craft-i18n) は craft-i18n.rev と同じコミットを target/tokapen-build/i18n に用意する。以下は専用シェルで実行する。テストと普段の作業の保存先を分ける。

```sh
export CRAFT_I18N_DIR="$PWD/target/tokapen-build/i18n"
test "$(git -C "$CRAFT_I18N_DIR" rev-parse HEAD)" = "$(cat craft-i18n.rev)" || exit 1
export CRAFT_I18N_REQUIRED=1 PHOTOCRAFT_NO_PRINT=1
export TOKAPEN_CONFIG_DIR="$PWD/target/tokapen-test-profile"
cargo test --locked -p photocraft-ui-egui --lib -- tokapen theme::tests::every_palette_holds_text_contrast --test-threads=1
cargo test --locked -p photocraft-ui-egui --test tokapen_workflow
cargo test --locked -p photocraft --bin photocraft tokapen
cargo build --locked -p photocraft
```

実機確認は [Windows 手順書](../manual/windows.md) を使用する。実機の印刷を試すときはテスト用の環境変数を引き継がない。初回起動の確認には既存の作品がない別の検証用アカウントを使う。

[Windows 検証版のビルドと ZIP 作成](build-windows.md) · [検証一覧](../verification/README.md)

[写真の通し試験](../../crates/ui-egui/tests/tokapen_workflow.rs) は一時保存先を使い、選択した合成 PNG をメモリから渡す。OS のファイル選択と日本語フォントの表示は [Mac で別途確認](../manual/mac.md)する。
