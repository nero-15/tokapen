# <img src="assets/app-icon/logo.svg" width="265" alt="tokapen" align="middle">（とかぺん）

子どもが自分で絵を描き、写真をぬりえにしたり、できた絵を A4 の紙に印刷したりできるお絵描きアプリです。[PhotoCraft](https://github.com/storytold/photocraft) から分岐しました。現在は検証版です。お子さんに渡す前に、大人がテスト用の絵で保存と再開をお試しください。

**[こどもと読む使い方](docs/manual/README.md)　·　[Mac で試す](docs/manual/mac.md)　·　[Windows の準備](docs/manual/windows.md)　·　[ドキュメント一覧](docs/README.md)**

## 最初の一枚を描く

ホームの「新しく描く」で A4 横の白い紙を開きます。「足あと」を選び、犬が散歩する道を描いてみましょう。「戻す」で一筆ずつ戻せます。

| したいこと | 操作 |
| --- | --- |
| 筆を見比べる | 左の棚をスクロールするか、「筆一覧」で見本を選びます。星でお気に入りに追加できます。 |
| 色を作る | 右の56色、最近の8色、混色、スポイトを使います。 |
| 絵を探す | 「作品」で小・中・大・リストを切り替えます。1366 × 768 の等倍なら中で32枚、小で60枚です。星で絞り込み、名前や日付で並べ替えられます。 |
| 元の絵を残す | 「作品」→「コピー」で別の紙を作ります。描いた絵はこの端末に自動保存されます。 |
| 道具の場所を調べる | 「操作一覧」から選ぶか、⌘K／Ctrl+K で検索します。「?」でキーの一覧を表示します。 |
| 絵本を作る | 「作品」→「選ぶ」でページ順に押し、画像と絵本PDFの選択へ進みます。文字や飾りを入れるときは「操作一覧」→「絵本・飾りを開く」を使います。 |

## 写真や背景に描く

「写真に描く」には、海や恐竜などの背景20枚と、京急・日産・トヨタを題材にした乗り物10枚があります。写真を登録する前でも使えます。[素材一覧と出典](ATTRIBUTION-tokapen.md)

1. 自分の写真を使うときは、大人がホームの「写真を追加」を2秒長押しし、かけ算に答えます。
2. JPEG・PNG を複数選ぶか、フォルダ直下から候補を読みます。見本を確認して、子どもに渡す写真だけを登録します。
3. 子どもが写真を選び、全体を入れるか切り抜くか決めます。「新しい紙に描く」なら写真と線が別の層に分かれ、消しゴムで線だけ消せます。

大人の「写真アルバムの管理」で登録を解除しても、**元写真、作成済みの作品、シール、絵本、書き出したファイルは残ります**。

## 絵を渡す・印刷する

「書き出し」で PNG・JPEG・WebP・TIFF・PDF から選びます。正方形や壁紙、任意の寸法、印刷用の用紙を指定し、余白や切り抜き範囲を確認します。「保存先を選ぶ」でファイル名とフォルダを確認し、「書き出す」で保存します。新しい保存先の指定は大人用です。

- **Mac**　直接印刷は検証中です。未送信と表示された場合は PDF を保存し、大人が「プレビュー」から印刷します。別アプリでは tokapen の回数制限が効きません。
- **Windows**　「プリント」で用紙と部数を確認します。送信後は20秒間隔、1日10回までです。結果不明の場合は、もう一度送る前に印刷待ちを確認してください。

## 起動方法と確認状況

| 環境 | 起動方法 | 残る確認 |
| --- | --- | --- |
| Mac | ソースからビルドした場合は `./target/debug/photocraft` で起動します。検証用の `target/tokapen-studio4.app` が手元にあれば Finder から開けます。[Mac ガイド](docs/manual/mac.md) | OS のファイル選択画面から実際の写真を開く一連の操作 |
| Windows x64 | 未署名の検証用 ZIP をすべて展開して `tokapen/photocraft.exe` を開きます。[準備と動作確認](docs/manual/windows.md) | 実機での起動、ペン入力、強制終了後の復旧、A4 印刷 |

GitHub のソース ZIP に実行ファイルは含まれません。手順はこの版のコードに合わせています。紙でのカードの折り上がりや、お子さんが説明なしで使えるかは未確認です。[検証の記録](docs/development/progress.md) · [進み具合と次の確認](docs/development/milestones.md)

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
