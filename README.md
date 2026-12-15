# <img src="assets/app-icon/photocraft.svg" width="48" alt=""> tokapen（とかぺん）

子どもが自分で絵を描いて、A4 の紙にプリントできる Windows 向けのお絵描きアプリです。[PhotoCraft](https://github.com/storytold/photocraft) から分岐し、描く道具と作品を開く操作をひらがなでまとめました。

**[はじめての一枚](docs/manual/README.md)　·　[Mac で試す](docs/manual/mac.md)　·　[Windows の準備](docs/manual/windows.md)　·　[ドキュメント一覧](docs/README.md)**

## 描く、つづける、紙にする

- **描く**　最初に開くのは A4 横の白い紙です。左には水玉・星・虹色のシャボン玉など15種類の道具、右には56色。好きな組み合わせをその場で選べます。まちがえたら「もどす」で一筆ずつ戻せます。
- **色で遊ぶ**　右の「まぜまぜ」で2色を選び、「つかう」で自分の色を作れます。「ばけつ」は押したまま塗る場所を確認。描いたら「もういっかい」で振り返れます。
- **写真に描く**　「さくひん」下の「おとな・写真」を2秒長押しし、かけ算を解きます。機能一覧で「写真を開く」から加工し、「この画像におえかき」で写真とぬりえを見比べます。A4 の余白を確認して「こどもに渡す」を押すと新しい紙ができます。
- **つづける**　作品はこの PC に自動保存されます。次は「さくひん」で絵を選ぶと、前のつづきが描けます。
- **紙にする（Windows）**　「ぷりんと」で仕上がりを確認し、もう一度押すと1枚送ります。連打を防ぐため、送信後は20秒待ちます。1日10回までで、送信エラーも回数に含む場合があります。

## Mac で試す

[Mac ガイド](docs/manual/mac.md)に写真の取り込み、加工と作品の保存方法があります。機能一覧は6分類22操作。「ぼかし」「明るさ」などで検索できます。[採用した遊びと今後の課題](docs/development/issues.md)

## Windows で試す

現在は **Windows x64 用の未署名の検証版** です。Windows 実機でのペン入力、復旧、印刷と、お子さん本人の操作確認が残っています。[進み具合と次の確認](docs/development/milestones.md)

検証用 ZIP をお持ちの方は、大人が先に[準備と動作確認](docs/manual/windows.md)を済ませてください。ZIP をすべて展開し、`tokapen/photocraft.exe` を開きます。実行ファイル名は分岐元と共通です。GitHub のソース ZIP には実行ファイルが入っていません。

## 開発に参加する

[目指す描き心地と次期案](docs/product/README.md) · [課題を目的別に探す](docs/development/issues.md) · [制作の通し試験](docs/verification/experience.md)

| やりたいこと | 読む場所 |
| --- | --- |
| 最初の環境を用意する | [開発ガイド](docs/development/README.md) · [ビルド](docs/development/harness.md) |
| 画面や保存の実装を探す | [コードの地図](docs/development/repository-map.md) · [構成図](docs/architecture/README.md) |
| 見た目や動作を変える | [画面設計と配色](docs/specs/drawing/design.md) · [受入条件](docs/specs/drawing/requirements.md) |
| テストして変更を引き継ぐ | [検証一覧](docs/verification/README.md) · [作業台](docs/development/progress.md) · [AGENTS.md](AGENTS.md) |

実際の作品、ログ、印刷先、鍵は公開しないでください。[秘密情報と作品の保護](docs/security/credentials.md) · [セキュリティ報告](SECURITY.md)

## ライセンスと出典

PhotoCraft のコードは [MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) です。素材や商標の扱いは個別に確認してください。[NOTICE](NOTICE) · [素材と依存関係](ATTRIBUTION.md) · [tokapen の出典](ATTRIBUTION-tokapen.md)
