# tokapen

子どもが自分で描いて、A4 の紙に印刷できる Windows 向けお絵描きアプリを目指しています。[PhotoCraft](https://github.com/storytold/photocraft) から分岐し、描画・保存・印刷機能を引き継ぎます。

**Windows x64 向けの検証版です。** 初めて開くと A4 横の白い紙が出ます。名前を付けずに描き始められ、次回は「さくひん」から続きが描けます。印刷する前には紙と絵を確認できます。

[こども向けの使い方](docs/manual/README.md) ・ [おとなの方へ](docs/manual/windows.md)

Windows とペンタブレット、実際に使うプリンターの組み合わせは、大人が先に確認してください。作品は PC 内に保存します。

## 開発を始める

main は tokapen の製品ブランチです。

```sh
git clone https://github.com/nero-15/tokapen.git
cd tokapen
```

Git、Python 3.9 以上、Gitleaks 8.30.1 互換版と POSIX シェルを使います。Windows では Git Bash と python3 が使える環境を用意してください。[秘密情報の扱い](docs/security/credentials.md)を読み、フックと検査プログラムの差分を確認してから実行します。

```sh
tools/install-hooks
python3 tools/tokapen_harness.py verify
python3 tools/tokapen_harness.py show WIN-01
```

Rust 本体は [ビルドと検証](docs/development/harness.md) に従い、日本語カタログを指定してビルドしてください。

- [初版の受入条件](docs/specs/drawing/requirements.md) と [全体の仕様](docs/specs/README.md)
- [開発手順](docs/development/README.md) と [現在の作業](docs/development/progress.md)
- [上流との関係](docs/development/upstream-sync.md) と [出典・ライセンス](ATTRIBUTION-tokapen.md)

実際の作品、端末情報、鍵、ログを Issue や差分に含めないでください。再現には合成データを使います。

## ソースとライセンス

アプリ本体は apps/photocraft、UI は crates/ui-egui、移動した上流資料は [docs/reference/photocraft](docs/reference/photocraft/) にあります。

PhotoCraft のコードには [MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) が適用されます。[NOTICE](NOTICE)、[素材の条件](ATTRIBUTION.md)、[開発ツールの出典](ATTRIBUTION-tokapen.md) も確認してください。
