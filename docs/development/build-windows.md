# Mac から Windows x64 検証版を作る

[開発ガイド](README.md) · [実機チェック](../verification/README.md)

上流の定期ビルドは上流リポジトリ専用。手元で未署名の検証版を作る場合は、Rust 1.99.1 に x86_64-pc-windows-gnullvm ターゲットを追加する。リポジトリ指定の Rust 1.100.0 での検証は別に行う。

[LLVM-MinGW 20261202](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261202) の ucrt-macos-universal 版を検証後、bin が target/tokapen-build/llvm の直下に来るよう展開する。使用したアーカイブの SHA-256 は `cbf33e0d169989c45f250c01e22f6db85471def1c53474a9b408419de2f2e4fa`。[日本語カタログの準備](harness.md)を先に行う。以下はリポジトリ直下から専用シェルで実行する。既存の target/winbuild を残すと、同じ設定での次回ビルドに中間ファイルを再利用できる。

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
