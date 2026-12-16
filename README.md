# <img src="assets/app-icon/photocraft.svg" width="48" alt=""> tokapen（とかぺん）

子どもが自分で絵を描き、写真をぬりえにしたり、できた絵を A4 の紙に印刷したりできるお絵描きアプリです。[PhotoCraft](https://github.com/storytold/photocraft) から分岐しました。現在は検証版です。お子さんに渡す前に、大人がテスト用の絵で保存と再開をお試しください。

**[こどもと読む使い方](docs/manual/README.md)　·　[Mac で試す](docs/manual/mac.md)　·　[Windows の準備](docs/manual/windows.md)　·　[ドキュメント一覧](docs/README.md)**

## 最初の一枚を描く

トップの「かく」を押すと A4 横の白い紙が開きます。左の「にじ」を選び、紙の上をゆっくりなぞると、色の変わるシャボン玉が並びます。「もどす」で一筆ずつ戻せます。

- **色と道具を試す**　左の筆箱に15種類の道具、右に56色があります。「まぜまぜ」で2色を混ぜたり、「まほう」で「ねおん」「ほしくず」「しんじゅ」を試し描きしたりできます。
- **続きから描く**　絵はこの端末に自動保存されます。トップの「つづき」は今開いている紙、起動し直した後は最近の作品を開きます。前の絵を選ぶには「さくひん」を押します。
- **元の絵を残す**　「さくひん」で先に「コピー」を押してから絵を選ぶと、別の作品として描き直せます。

## 写真やぬりえを用意する

トップの「しゃしん」を押すと、未登録のときは海の見本で遊べます。家族の写真を使う場合は、大人が次の手順で用意します。

1. 「さくひん」右下の「おとな・写真」を2秒間押し続け、かけ算の答えを入力して「OK」を押します。これは誤操作を減らすための入口です。
2. 「機能一覧」の「写真を開く」で画像を選びます。写真が開いたら「機能一覧」をもう一度開き、「この画像におえかき」を押します。
3. 「写真」と「ぬりえ」を切り替え、A4 の余白を確認します。すぐに描くなら「こどもに渡す」、あとで子どもが選べるようにするなら「アルバムに登録」を押します。
4. 登録後は「こどもがめんへ」→「トップ」→「しゃしん」で画像を選べます。同じ画像を選ぶたびに新しい作品ができます。

「機能一覧」の「写真アルバムの管理」から登録を解除できます。**元写真、すでに描いた作品、書き出したファイルは残ります。** 共有の端末では、誰がそれらを開けるかも確認してください。

## 絵を渡す・印刷する

- **画像や PDF を残す**　描画画面の「かきだす」で PNG・JPEG・PDF から選び、見本を確認して「かきだす」を押します。「さくひん」からは「かきだす」→ 絵の順に選びます。保存先は大人の「機能一覧」→「書き出し先（画像・PDF）」で確認できます。書き出しだけでは印刷も送信もされません。
- **Windows で印刷する**　「ぷりんと」で仕上がりを確認し、もう一度押すと1枚送ります。送信後は20秒待ちます。1日10回までで、送信エラーも回数に含む場合があります。
- **Mac で印刷する**　大人が書き出した PDF を「プレビュー」で開いて印刷します。別アプリでの印刷には tokapen の回数制限は適用されません。

## 起動方法と確認状況

| 環境 | 起動方法 | 残る確認 |
| --- | --- | --- |
| Mac | この版をビルドした後、Finder で `target/tokapen-canvas.app` を開きます。[Mac ガイド](docs/manual/mac.md) | OS のファイル選択画面から実際の写真を開く一連の操作 |
| Windows x64 | 未署名の検証用 ZIP をすべて展開して `tokapen/photocraft.exe` を開きます。[準備と動作確認](docs/manual/windows.md) | 実機での起動、ペン入力、強制終了後の復旧、A4 印刷 |

GitHub のソース ZIP に実行ファイルは含まれません。お子さん本人が説明なしで使えるかは未確認です。[検証の記録](docs/development/progress.md) · [進み具合と次の確認](docs/development/milestones.md)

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
