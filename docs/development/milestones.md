# 子どもに渡すまでのマイルストーン

[文書一覧](../README.md) · [最新の検証結果](progress.md) · [実機チェック](../verification/README.md)

**写真への追描、魔法の筆、シール、絵本、画像とPDFの書き出しを含む検証版は M3。** [Mac での検証結果](progress.md)と[Windows 実機での確認事項](../verification/README.md)を分けて記録する。 M3 は Windows 用のファイルが作れた段階です。M4 と M5 は使う機器や本人の操作で結果が変わるため、項目数を工数の割合に換算しません。

| 段階 | 判定 | 完了の目印 |
| --- | --- | --- |
| M1 開発基盤 | 完了 | 秘密情報の検査、仕様グラフ、検証ループが動く |
| M2 一枚を描く | 実装済み | 白紙、道具と色、履歴、保存と一覧、印刷確認、大人への切替がつながる |
| M3 検証版を作る | 完了 | 未署名の Windows x64 ZIP を作成し、同梱物・依存先・整合性を確認する |
| M4 大人が実機で試す | 未確認 | Windows での起動・ペン・復旧・印刷に合格し、機種に依存する不具合を直す |
| M5 本人が使う | 未確認 | 6項目すべてを本人の操作で確認し、結果を匿名で記録する |

## 次に進める順序

[公開版 rc.1](https://github.com/nero-15/tokapen/releases/tag/v1.0.0-rc.1) は [Windows Server 2025 の通常起動と互換モード](https://github.com/nero-15/tokapen/actions/runs/50643311525)で起動・応答・終了まで合格した。[rc.2](https://github.com/nero-15/tokapen/releases/tag/v1.0.0-rc.2) では保存競合を保護し、Mac 用の検証版を追加した。Windows 版 rc.3 では標準タイトルバーと終了時の保存を検証する。[ホームから出力までの更新](../product/studio/README.md)は、[合成作品の検証](progress.md)と実機試験を分けて追う。

1. [WIN-01](../specs/foundation/requirements.md) で元にした PhotoCraft と tokapen の版を区別し、Windows でビルドと起動を確認する。
2. [大人向け手順](../manual/windows.md)でペンとマウス、保存・復旧、A4 の印刷を試す。試験用の作品だけを使う。
3. [KID-01〜06](../specs/drawing/requirements.md) を本人が試す。操作の説明が必要だった箇所を記録して改善し、未達の項目を残す。
