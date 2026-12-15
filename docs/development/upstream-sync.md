# PhotoCraft の候補を評価する

origin は nero-15/tokapen、upstream は https://github.com/storytold/photocraft.git 。候補は `85bd4c8947ae0dcaa06496c4905567deff99a659`。Cargo の版は 0.24.6 だが、タグ v0.24.6 の `3d66f4ef4448acd3ff969884df052d4b8cacf2f7` とは異なる。

## 新しいクローン

`git remote` に upstream がない場合のみ `git remote add upstream https://github.com/storytold/photocraft.git` を実行する。既存の設定は勝手に変更しない。検証用の別クローンで次を実行する。

```sh
git fetch --no-tags upstream main
git merge-base --is-ancestor 85bd4c8947ae0dcaa06496c4905567deff99a659 upstream/main
git switch --detach 85bd4c8947ae0dcaa06496c4905567deff99a659
```

## WIN-01

1. 検証用 Windows 環境で候補 SHA を別の作業場所に展開する。ライセンス・依存・ビルドスクリプトを確認し、既存ユーザーの作品や認証情報を置かない。
2. Rust 1.100.0 と MSVC の環境で `cargo build --locked -p photocraft` を実行。起動後、A4 横でペンとマウスの線、取り消し、保存・再読込、印刷を確認する。PDF 出力と実機結果を別に記録する。
3. SHA、終了値、目視結果、未確認を作業台へ記録する。失敗時は候補を保留する。製品への採用までは追従更新を行わない。

## ブランチ運用

main は tokapen 用。最初の統合で上流 main の 982dddc81cba762d0152a5ea733e302421f83f49 を取り込んだ。以後は必要なときだけ別の同期用ブランチを作る。[Sync fork](https://docs.github.com/en/pull-requests/how-tos/work-with-forks/syncing-a-fork) は同期用ブランチでだけ使う。GitHub 上の操作にはローカルフックが効かない。上流のワークフローを実行しないよう Actions の状態を確認する。候補ブランチに同期結果を直接上書きしない。

採用後も別ブランチで `git merge-tree --write-tree HEAD upstream/main` を使い競合を調べる。共通祖先は `git merge-base HEAD upstream/main` で先に確認する。依存、ライセンス、ロゴ、通信、ワークフロー、辞書の差分を再レビューする。上流の通知・署名・配布設定は導入しない。
