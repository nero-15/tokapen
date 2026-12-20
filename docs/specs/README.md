# 仕様一覧

現行版の受入条件は下表から開く。[体験設計](../product/README.md)と[開発課題](../development/issues.md)には次期案が含まれる。実装に入るときは変更する挙動に対応するIDを選び、要件・設計・作業・依存関係を一緒に更新する。

| 範囲 | 受入条件 | 設計 | 作業 |
| --- | --- | --- | --- |
| BASE-01〜03、DOC-01、PKG-01〜02、WIN-01 | [開発基盤](foundation/requirements.md) | [検査と依存](foundation/design.md) | [基盤作業](foundation/tasks.md) |
| KID-01〜22 | [描画・保存・印刷](drawing/requirements.md) | [画面と作品](drawing/design.md) | [検証項目](drawing/tasks.md) |
| UX-10 | [文字スタンプ](drawing/requirements.md#ux-10) | [筆棚と文字の配置](drawing/design.md#ux-10) | [描画と出力の確認](drawing/tasks.md#ux-10) |
| UX-01〜09 | [大人の機能検索・写真・Mac 検証](drawing/requirements.md#ux-01) | [編集と受け渡し](drawing/design.md#ux-01) | [通し検証](drawing/tasks.md#ux-03) |

[依存関係](data/graph.json)は作業の順序と変更時に再確認する範囲を定義する。本人による最終受入を後続機能の開発開始条件にはしない。操作確認には大人による代行試験を使う。

Mac の通し検証は大人による動作確認として記録する。Windows 実機での印刷・ペン入力や本人による受入は別に判定する。
