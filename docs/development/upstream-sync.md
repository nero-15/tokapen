# PhotoCraft の変更を取り込む

[開発ガイド](README.md) · [統合した版と検証結果](progress.md)

`origin` は [tokapen](https://github.com/nero-15/tokapen)、`upstream` は [PhotoCraft](https://github.com/storytold/photocraft)。製品の main には独自の画面、保存先、検査フックがある。上流の差分は同期ブランチでレビューする。GitHub の Sync fork を製品 main に直接適用するとローカルの検査を通らない。

## 1. 取り込む範囲を固定する

作業ツリーが空で、手元の main が origin/main と一致することを確認する。upstream がないクローンだけで `git remote add upstream https://github.com/storytold/photocraft.git` を実行する。

```sh
git fetch --no-tags origin main
git fetch --no-tags upstream main
git switch main
git status -sb
candidate=$(git rev-parse upstream/main)
git merge-base HEAD "$candidate"
git log --oneline HEAD.."$candidate"
git diff --stat HEAD..."$candidate"
git merge-tree --write-tree HEAD "$candidate"
```

## 2. tokapen の差分を守る

競合の有無にかかわらず、依存、ライセンス、署名、配布、商標画像、通信、辞書と GitHub Actions を先に確認する。上流用の通知・配布設定は戻さない。上流の資料は [reference](../reference/photocraft/README.md) に分離し、子ども画面の入口と外部ファイルの制限を再確認する。

```sh
git switch -c "codex/sync-$(git rev-parse --short "$candidate")"
git merge --no-ff --no-commit "$candidate"
git diff --cached --stat
git diff --cached --check
python3 tools/tokapen_harness.py verify
```

競合や検査失敗があれば原因を調べる。解決後に [Rust 試験](harness.md) と [Windows ビルド](build-windows.md) を行い、対象 SHA と結果を作業台に残す。push 前の履歴検査は省略しない。

## 3. WIN-01 で実機を判定する

上流の候補 SHA と tokapen の統合コミットを区別する。隔離した Windows 環境で候補を別の場所に展開し、指定 Rust と MSVC で `cargo build --locked -p photocraft` を実行する。tokapen の検証版は[実機チェック](../verification/README.md)で試す。統合やクロスビルドだけで実機合格にしない。
