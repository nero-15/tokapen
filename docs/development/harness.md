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
3. guard は Git index 全体と隔離したフック試験、graph は依存と停止条件の試験、package は配布物の構成試験。検証 ID と実行コマンドの対応は Python 側で固定する。JSON にシェル命令を入れない。作業ツリーの仕様・テストと index の内容が揃うよう、コミット対象を明示的にステージしてから再検証する。
4. exit 0 は自動検査の成功。review_pending の差分を別の担当者が確認する。manual は担当者が実機で確認する。作業台に ID、対象コミットまたは差分、コマンド、終了値、レビュー結果、未確認、次の操作を残す。生ログは保存しない。

## アプリ本体の検証

アプリの変更時は、上の検査に加えて下記を実行する。日本語カタログは craft-i18n.rev と同じコミットを取得し、CRAFT_I18N_DIR に絶対パスを設定する。テストと普段の作業の保存先を分ける。

```sh
export CRAFT_I18N_REQUIRED=1 PHOTOCRAFT_NO_PRINT=1
export TOKAPEN_CONFIG_DIR="$PWD/target/tokapen-test-profile"
cargo test --locked -p photocraft-ui-egui --lib tokapen
cargo test --locked -p photocraft --bin photocraft tokapen
cargo build --locked -p photocraft
```

実機確認は [Windows 手順書](../manual/windows.md) を使用する。実機の印刷を試すときはテスト用の環境変数を引き継がない。初回起動の確認には既存の作品がない別の検証用アカウントを使う。

## Mac から Windows x64 検証版を作る

上流の定期ビルドは上流リポジトリ専用。手元で未署名の検証版を作る場合は、Rust 1.99.1 に x86_64-pc-windows-gnullvm ターゲットを追加する。リポジトリ指定の Rust 1.100.0 での検証は別に行う。

[LLVM-MinGW 20261202](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261202) の ucrt-macos-universal 版を検証後、bin が target/tokapen-build/llvm の直下に来るよう展開する。使用したアーカイブの SHA-256 は `cbf33e0d169989c45f250c01e22f6db85471def1c53474a9b408419de2f2e4fa`。[翻訳](https://github.com/storytold/craft-i18n) は target/tokapen-build/i18n に指定リビジョンを展開する。以下はリポジトリ直下から専用シェルで実行する。既存の target/winbuild を残すと、同じ設定での次回ビルドに中間ファイルを再利用できる。

```sh
set -e
unset PHOTOCRAFT_NO_PRINT TOKAPEN_CONFIG_DIR
test "$(git -C target/tokapen-build/i18n rev-parse HEAD)" = "$(cat craft-i18n.rev)"
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang
export CXX_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang++
export AR_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-ar
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=/private/tmp=/tmp"
export CFLAGS_x86_64_pc_windows_gnullvm="-ffile-prefix-map=$HOME=/build"
export CXXFLAGS_x86_64_pc_windows_gnullvm="-ffile-prefix-map=$HOME=/build"
export CARGO_PROFILE_DEV_STRIP=symbols
export CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false
export PATH="$PWD/target/tokapen-build/llvm/bin:$PATH"
export CRAFT_I18N_DIR="$PWD/target/tokapen-build/i18n"
export CRAFT_I18N_REQUIRED=1
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
export CARGO_PROFILE_DEV_DEBUG=0
export CARGO_NET_GIT_FETCH_WITH_CLI=true
export CARGO_TARGET_DIR="$PWD/target/winbuild"
export PHOTOCRAFT_REQUIRE_WINRES=1
cargo +1.99.1 --config 'profile.dev.package."*".opt-level=1' build --target x86_64-pc-windows-gnullvm --locked -p photocraft -j 2
python3 tools/package-tokapen.py --exe target/winbuild/x86_64-pc-windows-gnullvm/debug/photocraft.exe --output target/tokapen-windows-x64.zip --dll-dir target/tokapen-build/llvm/x86_64-w64-mingw32/bin
(cd target && shasum -a 256 -c tokapen-windows-x64.zip.sha256 && unzip -tq tokapen-windows-x64.zip)
```

配布前に exe と DLL の依存先、埋め込みパス、ライセンス、秘密情報の検査を行う。Windows 上での起動、印刷、ペンタブレットの確認は別途必要。
