# Mac で tokapen.app を作る

[使い方](../manual/mac.md) · [開発ガイド](README.md) · [検証ループ](harness.md) · [PKG-03](../specs/foundation/requirements.md#pkg-03)

## この Mac で試す

Git で取得した作業ツリー、Rust、Python 3、Xcode のコマンドラインツールを用意する。[日本語カタログの準備](harness.md#日本語カタログの準備)を一度行い、変更をコミットしてからリポジトリ直下で実行する。通常のアプリ試験には別途 gitleaks が必要。

```sh
python3 -B tools/package_macos.py
```

初回は依存ライブラリの取得とコンパイルに時間がかかる。中断後は同じコマンドで Cargo の完了済みの成果物を再利用する。標準の出力先は `target/tokapen-macos/<版>-local-<コミット先頭9桁>/`。環境変数 `CARGO_TARGET_DIR` を指定すると `target` の場所が変わる。`CRAFT_I18N_DIR` には必要に応じて別のカタログを指定できる。出力先が存在する場合は上書きせず終了する。再作成する場合は `--output target/tokapen-macos/retry` のように Git の追跡対象外の新しいディレクトリを指定する。

| 成果物 | 用途 |
| --- | --- |
| `tokapen.app` | ビルドした Mac の Finder から起動する |
| `tokapen-…-local.zip` | 手元の保管用。Apple の公証は受けていない |
| `*.zip.sha256` | ZIP の破損を調べる。発行者の本人確認には使えない |

[候補版の番号](../../TOKAPEN_VERSION)をこのコマンドのビルドにだけ渡す。たとえば `1.0.0-rc.1` は最初の候補版で、Finder の数値欄には `1.0.0` と表示される。下記のコマンドで候補番号とコミットを確認できる。上流の Cargo ワークスペース版と通常の Cargo ビルドには影響しない。

```sh
# 出力フォルダに移動して実行
./tokapen.app/Contents/MacOS/tokapen --version
codesign --verify --strict --verbose=2 tokapen.app
shasum -a 256 -c ./*.zip.sha256
```

描画テストと同じ Cargo の test プロファイルとロックファイルを使う。実行ファイルのコピーだけを軽量化し、現在の Mac と同じ CPU のバイナリであること、最小 OS 版、動的依存先を検査する。組み立てたアプリと ZIP から展開したアプリの両方で署名と版を検査する。アドホック署名に証明書や Apple アカウントは使わない。上流の配布スクリプト、Apple への送信、公開処理は呼ばない。作品や設定を同梱しない。開発用バイナリにはビルド環境のパスが残ることがあるため、ZIP を公開しない。

### 依存ライセンスの確認

`Contents/Resources/THIRD-PARTY.txt` に収録結果を残す。検証版 rc.1 の初回ビルドでは、旧版の `block` と `dispatch` に対応する許諾原文を確認できなかった。以降の開発版では Caps Lock を既存の AppKit で参照し、メインスレッドへの同期は [tokapen の互換処理](../../compat/tokapen-dispatch/src/lib.rs) から [dispatch2](https://docs.rs/dispatch2/0.3.1/dispatch2/fn.run_on_main.html) に委ねる。どちらの旧パッケージも使わない。メインスレッド上で処理が1回だけ実行され、呼び出し元へ結果が戻るかを次のコマンドで確認する。

```sh
cargo test --locked -p dispatch --test it
cargo tree --locked --target aarch64-apple-darwin -p photocraft --edges normal --invert dispatch
python3 -B tools/collect_licenses.py --target aarch64-apple-darwin --strict --output target/mac-notices.txt
```

Intel 版を調べる際はターゲットを `x86_64-apple-darwin` に替える。依存更新時には、ローカルの `dispatch` を参照するのが `objc2-foundation 0.2.2` だけであることを確認する。参照がなくなったら Cargo の置き換え指定と互換処理を削除する。原文の収録検査は配布条件の確認や公証を兼ねない。

## 正式版を他の Mac に配る前に

以下は Mac App Store 外での配布を選んだ場合の手順。ローカルの検証用 ZIP を流用しない。

1. 公開する版とコミットを確定する。未解決の[実機確認](../verification/README.md)を見直し、配布対象の Mac ごとに起動、旧版の作品の復旧、写真、印刷、読み上げを検証する。保存フォルダとアプリ ID を維持する。
2. クリーンな環境で配布用に最適化したビルドを作る。パスを置き換え、含まれる文字列、ライセンス、アイコン、署名対象、外部依存、配布先を点検する。開発用の絶対パスやアカウント情報が残ったものを公開しない。
3. [Apple Developer Program の Developer ID Application 証明書](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/)と秘密鍵をキーチェーンで管理する。Hardened Runtime とセキュアタイムスタンプを有効にし、内側のコードから順に署名する。鍵、パスワード、証明書の書き出しファイルをリポジトリやログに置かない。
4. アプリを ZIP にして、承認を得てからキーチェーンのプロファイルを使って `xcrun notarytool submit` で送信し、結果が `Accepted` であることを確認する。アプリ本体に `xcrun stapler staple` を実行し、`xcrun stapler validate`、署名の再検証と `syspolicy_check distribution` で確認する。[Apple の公証手順](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow)
5. チケット添付後のアプリから再度 ZIP と SHA-256 を作る。別の Mac でダウンロード後の起動を Gatekeeper が有効な状態で確認する。タグと配布物は公開判断後に作成する。[Apple の Mac 配布ガイド](https://developer.apple.com/macos/distribution/)
