# tokapen のロゴとアプリアイコン

<img src="logo.svg" width="264" alt="tokapen">

ペンギンの翼を万年筆のペン先に見立てた。背中・翼・「toka」は紺色（`#1C3D60`）、「pen」は水色（`#4099C8`）。[ロゴ](logo.svg)と[全身のイラスト](mascot.svg)は外部フォントを使わない。利用時は[素材の扱い](LICENSE.txt)を確認する。

## アイコンを更新する

原画は [photocraft.svg](photocraft.svg)。ビルドから参照するファイル名は上流と共通。通常ビルドには生成済みファイルを使う。

リポジトリ直下で `packaging/icons.sh` を実行する。librsvg の `rsvg-convert` と Cargo が必要。ICNS と[照合用ハッシュ](nightly-provenance.json)の更新には Mac の `iconutil` と Python 3 も使う。`iconutil` がない環境では PNG・ICO・SVG のみ更新して終了値 1 を返す。Mac で全形式を生成後、`python3 -B tools/test_app_icons.py` で確認する。

- Windows の ICO には 16、20、24、32、40、48、64、128、256 px の PNG を収録する。
- Linux では原画と同じ SVG と、16、24、32、48、64、128、256、512 px の PNG を用意する。
- Mac は 16〜1024 px の ICNS を使う。226 単位の角丸タイルを通常版は 281、Nightly は 306 単位の枠の中央に置く。Windows・Linux は通常版が全面、Nightly のみ 249 単位の枠を使う。
