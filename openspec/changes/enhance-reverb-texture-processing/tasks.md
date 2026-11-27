## 1. Implementation
- [x] 1.1 Pre/Post/Parallelの設定・DSP経路・GUI割当を追加する。
- [x] 1.2 Texture 12種と既存高負荷6種のGUIパラメーターを追加する。
- [x] 1.3 帰還の配置制限・旧プリセット互換・Wetグラフ遷移を追加する。
- [x] 1.4 低速ModDelayの上界評価を改善する。

## 2. Verification
- [x] 2.1 FXの有限出力・リセット、経路・設定検証のテストを追加する。
- [ ] 2.2 fmt、clippy、workspace build/test及びOpenSpec strictを実行する。
- [ ] 2.3 CPU負荷・DAW上の音響・ステレオ相関・遅延・ゲイン境界を実測する。

## 3. Follow-up
- [x] 3.1 Spatial Drift、Cross Diffusion、補助Dual Tank、局所Temporal Stretch Textureを追加する。
- [x] 3.2 選択チェーンのグループMix Macroを追加し、既存設定・履歴を利用する。
- [x] 3.3 ステレオ結合・リセット・設定互換性・配置制限のテストを追加する。
- [ ] 3.4 メインネットワークのDual Tank化、全体の独立時間伸縮、複数パラメーターMacro、残りの特殊FXを設計する。
- [x] 3.5 v0.1.8のコンパイル・テスト（ユーザー報告：エラーなし）。
- [ ] 3.6 v0.1.8の音響・負荷実測を実行する。

## 4. Texture controls and audition candidates
- [x] 4.1 既存グループMixを維持し、8種類の複数パラメーターShape操作を追加する。
- [x] 4.2 既存候補を維持し、7種類のTexture試聴候補を追加する。
- [x] 4.3 Shapeの対象制限・端点prepare・候補の経路・既存roundtripのテストを追加する。
- [ ] 4.4 v0.1.9のCI・OpenSpec strict・音質・負荷測定を実行する。
