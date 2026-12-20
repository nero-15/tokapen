# tokapen 開発ハンドブック

[体験設計](../product/README.md) → [開発課題を選ぶ](issues.md) → [一枚を通して試す](../verification/experience.md)

[文書一覧](../README.md) · [マイルストーン](milestones.md) · [検証一覧](../verification/README.md) · [Mac 版の作成](build-macos.md) · [Windows 版の作成](build-windows.md)

[作業台](progress.md)で前回の結果と次の一手を確認し、[仕様一覧](../specs/README.md)から受入条件を一つ選ぶ。担当するファイルは[ディレクトリ案内](repository-map.md)で探せる。

## 初めてのクローンで行うこと

```sh
git clone https://github.com/nero-15/tokapen.git
cd tokapen
```

1. [開発規約](engineering.md)と[秘密情報・作品の保護](../security/credentials.md)を読む。Git、Python 3.9 以上、Gitleaks 8.30.1 互換版、POSIX シェルを用意する。Windows では Git Bash を使う。
2. [フック](../../.githooks/)と[検査器](../../tools/secret-guard)、[インストーラー](../../tools/install-hooks)を確認し、リポジトリ直下で以下を実行する。既存フックがある場合は上書きせず、保護手順に沿って併用する。

```sh
gitleaks version
python3 tools/test-secret-guard.py
tools/install-hooks
python3 tools/tokapen_harness.py verify
```

3. [検証ループとビルド手順](harness.md)に沿って日本語カタログ、テスト専用の保存先、印刷停止を設定する。上の `verify` はグラフに登録した自動検査を行う。Rust の試験・ビルドと [Windows 実機での確認](../manual/windows.md)は別に行う。

## 一件の変更を進める

たとえば自動保存を変えるなら、次の二つで対象の文書と影響先を確認する。

```sh
python3 tools/tokapen_harness.py show KID-04
python3 tools/tokapen_harness.py impact KID-04
```

`KID-04` の受入条件・設計・作業を読み、保存を待つ印刷（`KID-05`）と大人への切り替え（`KID-06`）も確認する。合成データで失敗を再現し、修正後に対象の試験と `verify` を実行する。初見の利用者と保守担当者の両視点でレビューし、実行コマンド、終了値、未確認点、再開手順を作業台に残す。

[エージェントの作業手順](../../AGENTS.md) ・ [上流の取り込み](upstream-sync.md) ・ [問題の非公開報告](../../SECURITY.md)
