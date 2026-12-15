# 開発ハンドブック

[作業台](progress.md) で直近の結果を確認し、[仕様一覧](../specs/README.md)から対象の要件、設計、作業を開く。[開発規約](engineering.md)と[検証ループ](harness.md)を使う。

- docs/specs/data に作業グラフ、tools に標準ライブラリで動く Python の検証器、.githooks に Git の入口を置く。
- [認証情報と作品の保護](../security/credentials.md)は全作業に適用する。
- [上流の確認](upstream-sync.md)で候補の履歴と採用判定を管理する。docs/reference は参考資料に限る。
