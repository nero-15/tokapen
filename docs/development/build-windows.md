# Mac から Windows x64 検証版を作る

[開発ガイド](README.md) · [実機チェック](../verification/README.md)

上流の定期ビルドは上流リポジトリ専用。手元で未署名の検証版を作る場合は、Rust 1.99.1 に x86_64-pc-windows-gnullvm ターゲットを追加する。リポジトリ指定の Rust 1.100.0 での検証は別に行う。

[LLVM-MinGW 20261202](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261202) の ucrt-macos-universal 版を検証後、bin が target/tokapen-build/llvm の直下に来るよう展開する。使用したアーカイブの SHA-256 は `cbf33e0d169989c45f250c01e22f6db85471def1c53474a9b408419de2f2e4fa`。[日本語カタログの準備](harness.md)を先に行う。以下はリポジトリ直下から専用シェルで実行する。既存の target/winbuild を残すと、同じ設定での次回ビルドに中間ファイルを再利用できる。

```sh
set -e
unset PHOTOCRAFT_NO_PRINT TOKAPEN_CONFIG_DIR CRAFT_FONTS_DIR
unset PHOTOCRAFT_BUILD_SHA PHOTOCRAFT_BUILD_DATE PHOTOCRAFT_BUILD_CHANNEL
export RUSTUP_TOOLCHAIN=1.99.1
test "$(git -C target/tokapen-build/i18n rev-parse HEAD)" = "$(cat craft-i18n.rev)"
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang
export CXX_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang++
export AR_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-ar
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=/private/tmp=/tmp --remap-path-prefix=/private/var/folders=/tmp --remap-path-prefix=/var/folders=/tmp"
export CFLAGS_x86_64_pc_windows_gnullvm="-ffile-prefix-map=$HOME=/build"
export CXXFLAGS_x86_64_pc_windows_gnullvm="-ffile-prefix-map=$HOME=/build"
export PHOTOCRAFT_OVERRIDE_VERSION="$(cat TOKAPEN_VERSION)"
export CARGO_PROFILE_DEV_INCREMENTAL=false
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
archive="tokapen-$PHOTOCRAFT_OVERRIDE_VERSION-windows-x64.zip"
python3 -B tools/package-tokapen.py --candidate --exe target/winbuild/x86_64-pc-windows-gnullvm/debug/photocraft.exe --output "target/$archive" --dll-dir target/tokapen-build/llvm/x86_64-w64-mingw32/bin
(cd target && shasum -a 256 -c "$archive.sha256" && unzip -tq "$archive")
```

Cargo の出力名は上流と同じ `photocraft.exe`。rc.2 から ZIP 内の起動ファイルは `tokapen/tokapen.exe` のみとし、エクスプローラーの「元のファイル名」も `tokapen.exe` と照合する。手元に残っている旧名のリソースのバイナリはビルドし直す。

配布前に exe と DLL の依存先、埋め込みパス、ライセンス、秘密情報の検査を行う。Windows 上での起動、印刷、ペンタブレットの確認は別途必要。

`--candidate` は製品の版と固定された依存関係を照合し、ライセンス表示を `THIRD-PARTY.txt` に集約する。依存の収録元は [収集ツール](../../tools/collect_licenses.py)を参照する。通常依存から本文を確認できない場合は出典を照合し `licenses/rust/<名前>-<版>/` に原文と出典を補う。収録件数は法的な判断を代替しない。公開時には検証版を明記して ZIP と SHA-256 のみを添付する。

## 公開した ZIP での起動検査

[Windows release smoke test](https://github.com/nero-15/tokapen/actions/workflows/tokapen-windows.yml) を main で手動実行する。検査する版を変えるときは、検証済みの ZIP と手元のハッシュを照合し、[ワークフロー](../../.github/workflows/tokapen-windows.yml) の版、完全なコミット、SHA-256 を一緒に更新する。実行時に別の URL や任意のコードは渡せない。

専用の Windows x64 環境で公開ファイルを照合してから日本語と空白を含むパスに展開し、エクスプローラーとコマンドラインの版表示、通常起動と互換モードでの描画初期化、ウィンドウの応答、正常終了を確認する。印刷は無効。引数なしの起動では ZIP 内の portable.txt に従った保存先も検査する。利用先 PC の GPU、ペン、再起動後の復旧、実際の印刷は [#7](https://github.com/nero-15/tokapen/issues/7) の実機試験に残す。
