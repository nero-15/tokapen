# 受入条件を一件ずつ検証する

リポジトリ直下で次を実行する。

```sh
python3 tools/tokapen_harness.py validate
python3 tools/tokapen_harness.py graph
python3 tools/tokapen_harness.py show KID-04
python3 tools/tokapen_harness.py impact KID-04
python3 tools/tokapen_harness.py ready
python3 tools/tokapen_harness.py loop --limit 1
python3 tools/tokapen_harness.py loop --resume --limit 1
python3 tools/tokapen_harness.py verify
```

1. validate は機能ディレクトリと3文書の見出しを照合し、未知の参照、重複、循環を拒む。graph は Mermaid 形式。矢印は前提から後続に向く。show は前提と文書の場所、impact は間接的な影響も返す。
2. ready は毎回再実行できる自動検証を依存順に並べる。loop は先頭から最大指定件数を実行し、失敗で止まる。verify はグラフに登録した自動検証をすべて行う。どちらも手動項目とその未解決の後続を unchecked として表示する。
3. guard は Git index 全体と隔離したフック試験、graph は依存と停止条件の試験、handbook は現行文書の相対リンクと到達性、package は配布物の構成試験。検証 ID と実行コマンドの対応は Python 側で固定する。JSON にシェル命令を入れない。作業ツリーの仕様・テストと index の内容が揃うよう、コミット対象を明示的にステージしてから再検証する。
4. exit 0 は自動検査の成功。review_pending の差分を別の担当者が確認する。manual は担当者が実機で確認する。作業台に ID、対象コミットまたは差分、コマンド、終了値、レビュー結果、未確認、次の操作を残す。生ログは保存しない。

## アイコンの検査

`icons` は [PKG-02](../specs/foundation/requirements.md#pkg-02) の配色・サイズ・Nightly の照合用ハッシュを確認する。通常の検査では[アイコンの再生成](../../assets/app-icon/README.md)は不要。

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

## 中断した検査を再開する

初回から `loop --resume --limit 1` を使うと、次の実行は未検証の先頭から始まる。ローカルの `target/tokapen-loop.json` は通過した ID とハッシュのみを保持する。対象ファイル、検査スクリプト、依存、実行環境、ブランチと HEAD を照合し、不一致時は後続を再検査する。ステージ内容が変わると公開前検査の対象が変わるため先頭からやり直す。通常の `loop`、`verify`、`verify-app`、Git フックには再開記録を使わない。

## アプリ本体の検証

日本語カタログを準備したら、次のコマンドで通常の `verify` とアプリの試験を順に実行する。上流が指定するツールチェーンを使う場合は `RUSTUP_TOOLCHAIN=1.99.1` を省く。

```sh
RUSTUP_TOOLCHAIN=1.99.1 python3 -B tools/tokapen_harness.py verify-app
```

| `check` | 確認する内容 |
| --- | --- |
| `verify` | グラフに登録した通常の自動検査 |
| `catalog` | `CRAFT_I18N_DIR` の HEAD と `craft-i18n.rev` の一致。既定の場所は `target/tokapen-build/i18n` |
| `drawing` | `photocraft-ui-egui` の tokapen 単体試験と配色のコントラスト |
| `workflow` | 合成画像と仮想操作によるデスクトップの通し試験 |
| `controls` | 960幅と1366幅で操作ID・選択状態・履歴・再読込を確認 |
| `launch` | `photocraft` の tokapen 起動引数の試験 |
| `mac_print` | Mac のみ。合成 A4 用紙で余白・確認後の変更・多重送信防止を検証する。実機への問い合わせや送信は行わない |

各 Rust 試験で別の一時ディレクトリを `TOKAPEN_CONFIG_DIR` に設定し、`PHOTOCRAFT_NO_PRINT=1` と `CRAFT_I18N_REQUIRED=1` を指定する。各段階の制限時間は既定で1,800秒。初回ビルドなどに時間がかかる場合は `verify-app --timeout 3600` のように秒単位で指定する。

標準出力は1行1件の JSON。各段階の `running` の後に結果を出す。末尾の `check` が `verify-app` の行で `exit_code` とプロセス終了値を照合する。たとえば通し試験で時間を超えた場合、最後の4行は次のようになる。

```jsonl
{"check": "workflow", "status": "timeout"}
{"check": "controls", "status": "not_run"}
{"check": "launch", "status": "not_run"}
{"check": "verify-app", "status": "timeout", "exit_code": 124}
```

| 最終 `status` | 終了値 | 次の確認 |
| --- | --- | --- |
| `review_pending` | 0 | 自動検査を通過。差分レビューと手動の確認を残す |
| `failed` | 1 | 仕様グラフ、検査、ビルドまたは試験の失敗。該当段階を手元で再実行する |
| `not_run` | 1 | フィルターに一致する試験がないか、必須の試験結果が欠けている |
| `environment_missing` | 2 | Git、Gitleaks、Cargo の起動可否、日本語カタログと一時領域を確かめる |
| `timeout` | 124 | 制限時間を超えた段階の停止状況と処理時間を調べる |

個別行の `manual_pending` は実機または本人による確認待ち。前提が未確認の項目と停止後の後続は `not_run`。どちらも自動合格には含めない。子プロセスの出力や環境情報を JSON に含めない。個別に調べる場合は、専用シェルで該当コマンドだけを実行する。配布候補のビルドは別に行う。

```sh
export CRAFT_I18N_DIR="$PWD/target/tokapen-build/i18n"
test "$(git -C "$CRAFT_I18N_DIR" rev-parse HEAD)" = "$(cat craft-i18n.rev)" || exit 1
export CRAFT_I18N_REQUIRED=1 PHOTOCRAFT_NO_PRINT=1
export TOKAPEN_CONFIG_DIR="$PWD/target/tokapen-test-profile"
cargo test --locked -p photocraft-ui-egui --lib -- tokapen theme::tests::every_palette_holds_text_contrast --test-threads=1
cargo test --locked -p photocraft-ui-egui --test tokapen_workflow --test tokapen_ids
cargo test --locked -p photocraft --bin photocraft tokapen
cargo build --locked -p photocraft
```

実機確認は [Windows 手順書](../manual/windows.md) を使用する。実機の印刷を試すときはテスト用の環境変数を引き継がない。初回起動の確認には既存の作品がない別の検証用アカウントを使う。

[Mac 検証版のアプリと ZIP 作成](build-macos.md) · [Windows 検証版のビルドと ZIP 作成](build-windows.md) · [検証一覧](../verification/README.md)

[写真の通し試験](../../crates/ui-egui/tests/tokapen_workflow.rs) は一時保存先を使い、合成 PNG の受け渡し、フォルダ取込、乗り物のぬりえ、保存再開と PDF を確認する。印刷禁止時の PDF 確認には `PHOTOCRAFT_NO_PRINT=1` を指定する。OS のファイル選択と日本語フォントの表示は [Mac で別途確認](../manual/mac.md)する。
