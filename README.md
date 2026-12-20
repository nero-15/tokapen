# <img src="assets/app-icon/logo.svg" width="280" alt="tokapen">　とかぺん

**写真に虹を描いたり、足あとで道を作ったり。** tokapen は、白い紙や好きな写真から始められる、子ども向けのデスクトップお絵描きアプリです。作品は端末に保存されます。細かく編集したいときは「スタジオ」でレイヤーや色を調整できます。

[こどもと読む使い方](docs/manual/README.md)　·　[Windows で試す](docs/manual/windows.md)　·　[Mac で試す](docs/manual/mac.md)　·　[開発ガイド](docs/development/README.md)　·　[ライセンスと出典](#ライセンスと出典)

<p>
  <img src="assets/tokapen/backgrounds/coral.svg" width="32%" alt="背景の例　サンゴの海">
  <img src="assets/tokapen/backgrounds/dinosaur.svg" width="32%" alt="背景の例　恐竜の世界">
  <img src="assets/tokapen/backgrounds/balloon.svg" width="32%" alt="背景の例　気球">
</p>

## 試してみる

現在は **検証版** です。お子さんに渡す前に、大人がテスト用の絵で保存と再開を試してください。

| 環境 | 入手方法 |
| --- | --- |
| Windows x64 | [検証版 rc.1 の ZIP（約119 MiB）](https://github.com/nero-15/tokapen/releases/download/v1.0.0-rc.1/tokapen-1.0.0-rc.1-windows-x64.zip) · [SHA-256](https://github.com/nero-15/tokapen/releases/download/v1.0.0-rc.1/tokapen-1.0.0-rc.1-windows-x64.zip.sha256) · [照合・起動手順](docs/manual/windows.md) · [自分でビルド](docs/development/build-windows.md) |
| macOS | [この Mac 用にビルド](docs/development/build-macos.md)して、Finder で `tokapen.app` を開きます。アドホック署名を使った手元の検証用です。[Mac ガイド](docs/manual/mac.md) |

Windows 版は未署名です。ハッシュを確認し、新しいフォルダーにすべて展開してから `tokapen/photocraft.exe` を起動します。インストーラーや管理者権限は不要です。保護機能で起動が止まったら使用を中止してください。**Source code** の ZIP に実行ファイルは含まれません。

**公開版 rc.1 は同時に複数起動しないでください。** 同じ絵を編集すると、後から保存した内容で上書きされるおそれがあります。競合した絵を別作品に残す対策は開発版 rc.2 で追加しました。

公開 ZIP は [Windows Server 2025 の通常・互換モードで起動を確認](https://github.com/nero-15/tokapen/actions/runs/50643311525)しました。利用先の Windows PC での起動・復旧・ペン入力と両 OS の実プリンターでの印刷には未確認項目があります。[検証の記録](docs/development/progress.md) · [実機チェック](docs/verification/README.md)

## 最初の一枚を描く

ホームの「新しく描く」で A4 横の白い紙を開きます。「足あと」を選び、犬が散歩する道を描いてみましょう。「戻す」で一筆ずつ戻せます。

| したいこと | 操作 |
| --- | --- |
| 筆を見比べる | 左の棚でカテゴリを選び、つまみを上下に動かします。タップするとそのまま使えます。「筆一覧」で見本を選びます。星でお気に入りに追加できます。 |
| 文字を押す | 左の「あA」から文字を選び、紙をタップします。ひらがな、カタカナ、英字、数字、記号を1文字ずつ押せます。 |
| 色を作る | 右の56色、最近の8色、混色、スポイトを使います。 |
| 絵を探す | 「作品」で小・中・大・リストを切り替えます。1366 × 768 の等倍なら中で32枚、小で60枚です。星で絞り込み、名前や日付で並べ替えられます。 |
| 元の絵を残す | 「作品」→「コピー」で別の紙を作ります。描いた絵はこの端末に自動保存されます。 |
| 道具の場所を調べる | 「操作一覧」から選ぶか、⌘K／Ctrl+K で検索します。「?」でキーの一覧を表示します。 |
| 絵本を作る | 「作品」→「選ぶ」でページ順に押し、画像と絵本PDFの選択へ進みます。文字や飾りを入れるときは「操作一覧」→「絵本・飾りを開く」を使います。 |

## 写真や背景に描く

ホームの「おすすめの背景」から絵を選ぶと、該当するカテゴリが開きます。「すべて見る」には、海や恐竜などの背景20枚と、電車や車のイラスト10枚があります。写真を登録する前でも使えます。[素材一覧と出典](ATTRIBUTION-tokapen.md)

1. ホーム・「写真と背景」・スタジオの「写真を選ぶ」か「フォルダから追加」を押します。
2. JPEG・PNG を複数選ぶか、フォルダ直下から候補を読みます。見本を確認して、子どもに渡す写真だけを登録します。
3. 子どもが写真を選び、全体を入れるか切り抜くか決めます。「新しい紙に描く」なら写真と線が別の層に分かれ、消しゴムで線だけ消せます。

スタジオの「機能一覧」→「写真アルバムの管理」で登録を解除しても、**元写真、作成済みの作品、シール、絵本、書き出したファイルは残ります**。

## 図形や文字を重ねる

ホームや作品一覧の「スタジオ」で編集を始めます。左で道具、右でプロパティとレイヤーを選びます。「機能一覧」から加工方法を検索できます。閉じても「子ども画面へ」は上部に残ります。描きかけの紙があれば続きに、なければホームに戻ります。

写真の選択やスタジオの利用に年齢制限はありません。共有端末でファイルの閲覧範囲を分ける場合は、OS のユーザーを分けてください。

## 絵を渡す・印刷する

「書き出し」で PNG・JPEG・WebP・TIFF・PDF から選びます。正方形や壁紙、任意の寸法、印刷用の用紙を指定し、余白や切り抜き範囲を確認します。「保存先を選ぶ」でファイル名とフォルダを確認し、「書き出す」で保存します。「別のフォルダを選ぶ」で今回の保存先を指定できます。

- **Mac**　対応する既定プリンターで A4 の印刷範囲を取得できる場合に、確認後に横向き1枚を送ります。実機での余白は未確認です。未送信と表示された場合は PDF を保存し、大人が「プレビュー」から印刷します。別アプリでは tokapen の回数制限が効きません。
- **Windows**　「プリント」で用紙と部数を確認します。送信後は20秒間隔、1日10回までです。結果不明の場合は、もう一度送る前に印刷待ちを確認してください。

## 開発に参加する

[目指す描き心地と次期案](docs/product/README.md) · [課題を目的別に探す](docs/development/issues.md) · [制作の通し試験](docs/verification/experience.md)

| やりたいこと | 読む場所 |
| --- | --- |
| 最初の環境を用意する | [開発ガイド](docs/development/README.md) · [ビルド](docs/development/harness.md) |
| 画面や保存の実装を探す | [コードの地図](docs/development/repository-map.md) · [構成図](docs/architecture/README.md) |
| 見た目や動作を変える | [画面設計と配色](docs/specs/drawing/design.md) · [受入条件](docs/specs/drawing/requirements.md) |
| テストして変更を引き継ぐ | [検証一覧](docs/verification/README.md) · [作業台](docs/development/progress.md) · [AGENTS.md](AGENTS.md) |

不具合の報告にはテスト用の絵を使ってください。写真や実作品、氏名、ファイルの場所、プリンター名、鍵、ログ全体は公開しないでください。[秘密情報と作品の保護](docs/security/credentials.md) · [セキュリティ報告](SECURITY.md)

## ライセンスと出典

tokapen は [PhotoCraft](https://github.com/storytold/photocraft) をベースに、描画・作品管理・起動時の設定などを変更した独立したフォークです。上流の公式製品やサポート窓口ではありません。

- **コード**　[ワークスペース](Cargo.toml) の宣言は [MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) です。PhotoCraft の著作権・許諾表示と [NOTICE](NOTICE) を保持しています。個別に条件が付いたファイルはその記載に従ってください。
- **素材**　ペンギンや背景イラストの制作方法と扱いは [tokapen の出典](ATTRIBUTION-tokapen.md) に記載しています。コードの利用条件は第三者の商標や素材単体の利用権を保証しません。[上流のブランド条件](docs/brand/LICENSE-brand.txt)
- **第三者のソフトウェア**　[フォント・辞書・アイコンなどの出典](ATTRIBUTION.md) を参照してください。検証用の配布物には、対象 OS の Rust 依存関係とライセンス表示を `THIRD-PARTY.txt` にまとめています。
