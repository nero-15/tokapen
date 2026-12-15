# 一筆がファイルになるまで

[文書一覧](../README.md) · [機能からコードを探す](../development/repository-map.md)

```mermaid
flowchart TD
    A[通常起動] --> B{作品があるか}
    B -->|初回| C[A4 横の紙]
    B -->|あり| D[さくひん]
    D -->|新規・再開| C
    C --> E[ペン入力と色・太さ]
    E --> F[PhotoCraft の編集セッション]
    F --> G[履歴と画面描画]
    F --> H[PC 内の作品とバックアップ]
    H --> D
    F --> I[印刷プレビュー]
    I -->|確定・上限と連打の確認| J[既定プリンター]
    D -->|長押しと掛け算| K[大人の編集画面]
    K -->|戻る・5分無操作| D
```

## 変更するときの境界

- [起動処理](../../apps/photocraft/src/main.rs)が子ども画面を有効にする。[入力と画面遷移](../../crates/ui-egui/src/tokapen/mod.rs)でショートカットや外部ファイル操作を制限する。大人の入口は誤操作防止用で、OS の利用制限は行わない。
- [道具と紙の配置](../../crates/ui-egui/src/tokapen/screen.rs)は tokapen が担当する。実際の線と履歴には上流のキャンバスと編集セッションを使う。色や寸法の判断は[画面設計](../specs/drawing/design.md)に残す。
- [作品の保存](../../crates/ui-egui/src/tokapen/store.rs)と[印刷](../../crates/ui-egui/src/tokapen/print.rs)は別に検証する。保存は次の編集を再開するための処理で、印刷の送信成功だけでは紙が出たかを判断できない。
