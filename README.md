<h1 align="center">
  <img src="assets/app-icon/logo.svg" width="300" alt="tokapen">
</h1>

**写真に虹を描いたり、夜空に花火を咲かせたり。** tokapen は、白い紙や好きな写真に絵を描ける子ども向けのデスクトップアプリです。作品はこの端末に自動保存されます。

[ダウンロードと起動](#ダウンロードと起動) · [子どもと読む使い方](docs/manual/README.md) · [開発ガイド](docs/development/README.md) · [ライセンスと出典](#ライセンスと出典)

<p align="center">
  <img src="assets/tokapen/backgrounds/coral.svg" width="32%" alt="背景の例　サンゴの海">
  <img src="assets/tokapen/backgrounds/dinosaur.svg" width="32%" alt="背景の例　恐竜の世界">
  <img src="assets/tokapen/backgrounds/balloon.svg" width="32%" alt="背景の例　気球">
</p>

## ダウンロードと起動

現在は **検証版** です。お子さんに渡す前に、大人がテスト用の絵を描き、アプリを閉じてから「つづきから」で開けることを確認してください。

| 環境 | 入手方法 | ガイド |
| --- | --- | --- |
| Windows x64 | [検証版 rc.1 の ZIP（約119 MiB・未署名）](https://github.com/nero-15/tokapen/releases/download/v1.0.0-rc.1/tokapen-1.0.0-rc.1-windows-x64.zip) · [SHA-256](https://github.com/nero-15/tokapen/releases/download/v1.0.0-rc.1/tokapen-1.0.0-rc.1-windows-x64.zip.sha256) | [rc.1 の照合と起動](https://github.com/nero-15/tokapen/blob/v1.0.0-rc.1/docs/manual/windows.md) |
| macOS | [手元の Mac でビルド](docs/development/build-macos.md)（配布用アプリは未公開） | [Mac での使い方](docs/manual/mac.md) |

> [!WARNING]
> **Windows 版 rc.1 の起動中は、別の tokapen を開かないでください。** 同じ作品を編集すると、後の保存で先に描いた内容が消えるおそれがあります。競合した絵を別作品に残す機能は開発版 rc.2 で追加しました。

Windows では SHA-256 を照合し、ZIP を新しいフォルダにすべて展開します。**rc.2 以降は `tokapen/tokapen.exe`** を開きます。上のリンクから入手できる rc.1 の起動ファイルは `tokapen/photocraft.exe` です。インストールや管理者権限は不要です。保護機能で起動が止まったら使用を中止してください。[GitHub Releases](https://github.com/nero-15/tokapen/releases) の「Source code」には実行ファイルが含まれません。

## 最初の一枚を描く

ホームで「新しく描く」を押し、左の筆棚から「虹」を選びます。白い紙に線を引いてみましょう。「戻す」で一筆ずつ取り消せます。

| やりたいこと | 操作 |
| --- | --- |
| 背景に描く | 「おすすめの背景」の「すべて見る」を開き、海や恐竜、電車など30枚から選びます。「ぬりえ」で色塗りもできます。 |
| 写真に描く | 「写真を選ぶ」か「フォルダから追加」で写真を登録し、「写真に描く」→「新しい紙に描く」を押します。線を消しても写真は残ります。 |
| 筆や色を変える | 左の「筆一覧」で水玉や花火を試せます。右のパレットでは56色から選んだり、好きな2色を混ぜたりできます。 |
| 文字を押す | 左の「あA」で、ひらがな・カタカナ・英字・数字・記号を選び、紙をタップして1文字ずつ押します。 |
| 細かく編集する | 「スタジオ」でレイヤーや色を調整し、上部の「子ども画面へ」で戻ります。 |
| 絵を渡す | 「書き出し」で PNG・JPEG・WebP・TIFF・PDF から形式を選び、サイズや切り抜き範囲、保存先を指定します。 |
| 絵本を作る | 「作品」→「選ぶ」で絵をページ順に押し、[1冊の PDF にまとめます](docs/manual/README.md#絵を渡す)。 |
| 印刷する | 「プリント」で A4 の用紙に収まるか確認します。送信結果が不明なときは、再送前に印刷待ちを確認してください。[Windows](docs/manual/windows.md#印刷) · [Mac](docs/manual/mac.md#mac-から印刷する) |

「操作一覧」で道具を検索できます。検索は Mac で `⌘K`、Windows で `Ctrl+K`、ショートカットの一覧は `?` で開きます。

**保護者の方へ**　写真の選択とスタジオには年齢制限がありません。共有端末でファイルの閲覧範囲を分ける場合は、OS のユーザーを分けてください。

## 開発と検証

- [ドキュメント一覧](docs/README.md) · [コードの地図](docs/development/repository-map.md) · [仕様と受入条件](docs/specs/README.md)
- [Windows ビルド](docs/development/build-windows.md) · [テストの実行](docs/development/harness.md) · [PhotoCraft の取り込み](docs/development/upstream-sync.md)
- [進捗](docs/development/progress.md) · [実機チェック](docs/verification/README.md) · [作業手順](AGENTS.md)

公開 ZIP は [Windows Server 2025 で通常起動と互換モードを確認済み](https://github.com/nero-15/tokapen/actions/runs/50643311525)です。利用先の Windows PC での起動・復旧・ペン入力と、両 OS での実際の印刷には未確認項目があります。

不具合の報告にはテスト用の絵を使い、写真や実作品、氏名、ファイルの場所、プリンター名、鍵、ログ全体は公開しないでください。[秘密情報と作品の保護](docs/security/credentials.md) · [セキュリティ報告](SECURITY.md)

## ライセンスと出典

tokapen は [PhotoCraft](https://github.com/storytold/photocraft) をベースに、描画・作品管理・起動時の設定などを変更した独立したフォークです。上流の公式製品やサポート窓口ではありません。

- **コード**　[ワークスペース](Cargo.toml) の宣言は [MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) です。PhotoCraft の著作権・許諾表示と [NOTICE](NOTICE) を保持しています。個別に条件が付いたファイルはその記載に従ってください。
- **素材**　ペンギンや背景イラストの制作方法と扱いは [tokapen の出典](ATTRIBUTION-tokapen.md) に記載しています。コードの利用条件は第三者の商標や素材単体の利用権を保証しません。[上流のブランド条件](docs/brand/LICENSE-brand.txt)
- **第三者のソフトウェア**　[フォント・辞書・アイコンなどの出典](ATTRIBUTION.md) を参照してください。検証用の配布物には、対象 OS の Rust 依存関係とライセンス表示を `THIRD-PARTY.txt` にまとめています。
