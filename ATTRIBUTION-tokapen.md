# tokapen の出典

ペンギンの[ロゴ・キャラクター・アプリアイコン](assets/app-icon/README.md)は、tokapen 用に AI を使って制作した SVG です。文字もパスで描いています。[素材の扱い](assets/app-icon/LICENSE.txt)を参照してください。

[Cutset](https://github.com/hoshima-ut/cutset/tree/77d79eb47626d5b6999cfc995c0588d560a4b53e) から .githooks、tools/install-hooks、tools/secret-guard、tools/test-secret-guard.py と .gitignore の一部を [MIT 条件](docs/reference/cutset/LICENSE-MIT)で移植。名称、作品・認証ファイルの拒否、全 index 検査、辞書検査、送信先の判定を変更し、任意の公開元指定による免除を削除した。

[PhotoCraft の分岐元](https://github.com/storytold/photocraft/commit/85bd4c8947ae0dcaa06496c4905567deff99a659) のライセンス、NOTICE、ATTRIBUTION.md、個別素材の条件を保持する。上流用の商標画像は削除し、[利用条件](docs/brand/LICENSE-brand.txt)を残した。tokapen は独立したプロジェクトで、上流の公式配布ではない。

[PhotoCraft の統合版](https://github.com/storytold/photocraft/commit/e6f149831461d5fff3a09249df5351d24284a0cc) は、エージェントの接続設定に [craft-ai-agents](https://github.com/storytold/craft-ai-integrations/tree/d94a3593adcff504eaaad9e5aee4c84fd2f07a72/crates/app/ai-agents)（MIT または Apache-2.0）を使っています。tokapen では通常起動時にエージェント接続を有効にしません。被写体選択と背景除去は内蔵処理を使い、モデルの重みは同梱しません。

翻訳は [craft-i18n のカタログと訳者一覧](https://github.com/storytold/craft-i18n/blob/e56d26244bbac099bfd42e23fb12f78a4be418a7/ATTRIBUTION.md) を参照。[MIT 条件](licenses/craft-i18n/LICENSE-MIT)を配布物に含める。

## コードと配布物

tokapen は PhotoCraft のソースを変更し、子ども向けの描画・自動保存・写真・文字スタンプ、スタジオへの切り替え、印刷、起動設定の分離、配布物の組み立てを追加・変更しています。アプリ名やアイコンも変更しました。上流コードは [MIT](LICENSE-MIT) の条件を満たす形で利用し、その著作権・許諾表示、[Apache-2.0](LICENSE-APACHE) と [NOTICE](NOTICE) を保持します。上流が提供しているライセンスの選択肢は変わりません。個別指定があるコードや素材にはその条件が適用されます。

NOTICE は PhotoCraft の原文です。今回使用する craft-libs のリビジョン、jpeg-encoder 0.7.1 と Solarized の帰属・ライセンスは [同梱物の一覧](ATTRIBUTION.md)に記載しています。手元の OS から読み込む日本語書体のファイルを配布物に含めません。

### 依存ソフトウェアのソース

macOS のメインスレッド処理には [dispatch2 0.3.1](https://docs.rs/crate/dispatch2/0.3.1/source/) を使います。`dispatch 0.2.0+tokapen.1` は、古い objc2-foundation から同じ処理を呼ぶための [tokapen 独自のコード](compat/tokapen-dispatch/src/lib.rs) です。crates.io の `dispatch 0.2.0` のコードを含みません。

`option-ext 0.2.0` は変更せず [MPL-2.0](https://www.mozilla.org/MPL/2.0/) のもとで使用しています。[ソースを取得](https://crates.io/api/v1/crates/option-ext/0.2.0/download) · [ソースを閲覧](https://docs.rs/crate/option-ext/0.2.0/source/)。配布元のアーカイブの SHA-256 は `04744f49eae99ab78e0d5c0b603ab218f515ea8cfe5a456d7629ad883a3b6e7d` です。`self_cell 1.3.0` については Apache-2.0 の選択肢を使用しています。

## 背景とお手本

すべて tokapen 用の新作です。版は v1。素材 ID はファイル名から拡張子を除いたものです。[アプリ内の対応表](crates/ui-egui/src/tokapen/backgrounds.rs)と同じ順で並べています。制作方法と扱いは以下の各行に適用します。

- SVG 20点は図形とパスで構成したオリジナルのベクター画です。AI の支援で作図しました。
- 乗り物 PNG 10点と[クジラのお手本](assets/tokapen/whale.png)（ID `whale`）は画像生成 AI で描いたイラストです。車種名と路線名は題材の識別に使います。各社の公式画像やロゴを提供するものではなく、各社との提携・監修はありません。
- [アプリアイコンと同じ扱い](assets/app-icon/LICENSE.txt)で、tokapen の一部として同梱します。素材単独の再利用や第三者の商標・意匠等に関する権利はここで新たに許諾しません。

| ID（v1） | 表示名 | 制作形式 |
| --- | --- | --- |
| [coral](assets/tokapen/backgrounds/coral.svg) | 海の中 | SVG |
| [kite](assets/tokapen/backgrounds/kite.svg) | たこあげ | SVG |
| [crescent](assets/tokapen/backgrounds/crescent.svg) | 三日月の夜 | SVG |
| [ice](assets/tokapen/backgrounds/ice.svg) | 氷の国 | SVG |
| [sunset](assets/tokapen/backgrounds/sunset.svg) | 夕焼けの海 | SVG |
| [mushrooms](assets/tokapen/backgrounds/mushrooms.svg) | きのこの森 | SVG |
| [flowers](assets/tokapen/backgrounds/flowers.svg) | 花ばたけ | SVG |
| [sakura](assets/tokapen/backgrounds/sakura.svg) | 桜の公園 | SVG |
| [maple](assets/tokapen/backgrounds/maple.svg) | もみじの道 | SVG |
| [pond](assets/tokapen/backgrounds/pond.svg) | すいれんの池 | SVG |
| [street](assets/tokapen/backgrounds/street.svg) | お店の通り | SVG |
| [railway](assets/tokapen/backgrounds/railway.svg) | 高原の線路 | SVG |
| [harbor](assets/tokapen/backgrounds/harbor.svg) | ヨットの港 | SVG |
| [balloon](assets/tokapen/backgrounds/balloon.svg) | 気球の丘 | SVG |
| [orbit](assets/tokapen/backgrounds/orbit.svg) | 宇宙旅行 | SVG |
| [bakery](assets/tokapen/backgrounds/bakery.svg) | ケーキ屋さん | SVG |
| [dinosaur](assets/tokapen/backgrounds/dinosaur.svg) | 恐竜の島 | SVG |
| [castle](assets/tokapen/backgrounds/castle.svg) | 虹のお城 | SVG |
| [treasure](assets/tokapen/backgrounds/treasure.svg) | 宝島 | SVG |
| [festival](assets/tokapen/backgrounds/festival.svg) | 夏祭り | SVG |
| [keikyu-coast](assets/tokapen/backgrounds/keikyu-coast.png) | 京急 2100形と海 | PNG |
| [keikyu-bridge](assets/tokapen/backgrounds/keikyu-bridge.png) | 京急 ブルースカイの鉄橋 | PNG |
| [keikyu-station](assets/tokapen/backgrounds/keikyu-station.png) | 京急 イエローハッピーと駅 | PNG |
| [keikyu-night](assets/tokapen/backgrounds/keikyu-night.png) | 京急 1000形の夕焼け | PNG |
| [nissan-gtr](assets/tokapen/backgrounds/nissan-gtr.png) | 日産 GT-R とサーキット | PNG |
| [nissan-z](assets/tokapen/backgrounds/nissan-z.png) | 日産 フェアレディZと海岸 | PNG |
| [nissan-serena](assets/tokapen/backgrounds/nissan-serena.png) | 日産 セレナでキャンプ | PNG |
| [toyota-supra](assets/tokapen/backgrounds/toyota-supra.png) | トヨタ GRスープラと山道 | PNG |
| [toyota-land](assets/tokapen/backgrounds/toyota-land.png) | トヨタ ランドクルーザーの冒険 | PNG |
| [toyota-prius](assets/tokapen/backgrounds/toyota-prius.png) | トヨタ プリウスと未来の街 | PNG |
