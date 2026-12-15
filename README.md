# tokapen

子どもが自分で描いて、A4 の紙に印刷できる Windows 向けお絵描きアプリを目指しています。[PhotoCraft](https://github.com/storytold/photocraft) から分岐し、描画・保存・印刷機能を引き継ぎます。

**開発準備中。** 子ども用の画面は未実装で、配布版はありません。このブランチの Rust コードは上流の候補版のままです。起動すると PhotoCraft の設定や通信機能を使用するため、検証用環境で扱ってください。

## 開発を始める

main は上流との同期用です。新しく取得する場合は開発ブランチを指定します。

```sh
git clone --branch codex/tokapen https://github.com/nero-15/tokapen.git
cd tokapen
```

Git、Python 3.9 以上、Gitleaks 8.30.1 互換版と POSIX シェルを使います。Windows では Git Bash と python3 が使える環境を用意してください。[秘密情報の扱い](docs/security/credentials.md)を読み、フックと検査プログラムの差分を確認してから実行します。

```sh
tools/install-hooks
python3 tools/tokapen_harness.py verify
python3 tools/tokapen_harness.py show WIN-01
```

- [初版の受入条件](docs/specs/drawing/requirements.md) と [全体の仕様](docs/specs/README.md)
- [開発手順](docs/development/README.md) と [現在の作業](docs/development/progress.md)
- [上流との関係](docs/development/upstream-sync.md) と [出典・ライセンス](ATTRIBUTION-tokapen.md)

実際の作品、端末情報、鍵、ログを Issue や差分に含めないでください。再現には合成データを使います。

## ソースとライセンス

アプリ本体は apps/photocraft、UI は crates/ui-egui、移動した上流資料は [docs/reference/photocraft](docs/reference/photocraft/) にあります。

PhotoCraft のコードには [MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) が適用されます。[NOTICE](NOTICE)、[素材の条件](ATTRIBUTION.md)、[開発ツールの出典](ATTRIBUTION-tokapen.md) も確認してください。
