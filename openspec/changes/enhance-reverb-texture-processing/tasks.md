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
- [ ] 3.1 Spatial Drift、Temporal Stretch、Dual Tank、Cross Diffusion、Texture Macro及び残りの特殊FXを設計・実装する。
