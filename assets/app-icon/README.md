# tokapen アプリアイコン

設計書の 512 × 512 の SVG を原画として採用。水色の地に藍色の t とたんぽぽ色の丸を置く。上流ビルドとの互換性のためファイル名を維持した。[利用条件](LICENSE.txt)を確認すること。

- 原画は `photocraft.svg`。小型版および Linux の scalable 枠も同じ SVG。
- 安定版は原画を librsvg で各サイズに直接レンダリング。Linux は 16、24、32、48、64、128、256、512 px、Windows の ICO は 16、20、24、32、40、48、64、128、256 px の PNG を格納。
- macOS は `viewBox="-62 -62 636 636"` とし、16〜1024 px の PNG を ICNS に格納。
- Nightly のみ周囲の余白を広げる。原画の四辺に Windows・Linux では 26、macOS では 90 単位の余白を設ける。[生成物の照合用ハッシュ](nightly-provenance.json)を参照。
