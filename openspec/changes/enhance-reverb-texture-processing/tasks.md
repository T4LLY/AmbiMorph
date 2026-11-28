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
- [x] 3.4 有限長ソースの独立時間伸縮、残りの特殊FXを設計する（6。ライブ全体の非等速処理は対象外、Dual Tankは5、複数パラメーターMacroは4）。
- [x] 3.5 v0.1.8のコンパイル・テスト（ユーザー報告：エラーなし）。
- [ ] 3.6 v0.1.8の音響・負荷実測を実行する。

## 4. Texture controls and audition candidates
- [x] 4.1 既存グループMixを維持し、8種類の複数パラメーターShape操作を追加する。
- [x] 4.2 既存候補を維持し、7種類のTexture試聴候補を追加する。
- [x] 4.3 Shapeの対象制限・端点prepare・候補の経路・既存roundtripのテストを追加する。
- [ ] 4.4 v0.1.9のCI・OpenSpec strict・音質・負荷測定を実行する。

## 5. Main Dual Tank
- [x] 5.1 旧設定と互換な任意のメインFDN B、線形合成、Network操作を追加する。
- [x] 5.2 両タンクの帰還FX・Freeze・グラフ遷移・状態集計を整備する。
- [x] 5.3 旧設定、二つの残響、更新契約、Freeze、音声スレッドの確保禁止のテストを追加する。
- [ ] 5.4 CI・OpenSpec strict・DAW試聴・CPU負荷を検証する。

## 6. Special textures and finite-source stretch
- [x] 6.1 Slow Frequency Drift、Spectral Resonance、Dynamic Swell、Infinite Textureを外部FXとMacroに追加する。
- [x] 6.2 既存Varispeedと別の有限長IR向けWSOLA系時間伸縮をGUIとオフライン処理へ追加する。
- [x] 6.3 リセット、有限出力、持続動作、ピッチ・長さ、チャンネル整合、資源制限のテストを追加する。
- [ ] 6.4 CI・OpenSpec strict・DAW試聴・実測を行う。

## 7. Phase 10: acoustic quality and measurement candidates
- [x] 7.1 Spectral Mistの周波数方向のパワー再配分、粒子読み取りの4点補間、拡散・変調の左右独立化を実装する。
- [x] 7.2 Frequency Shiftの帰還上界をCauchy-Schwarzで改善し、Mixを考慮した補償指標と回帰テストを追加する。
- [x] 7.3 GUIと共有する44 FXの試験設定、9 FDN構成、22試聴候補のオフライン測定コマンドと測定テストを追加する。
- [ ] 7.4 CI・OpenSpec strict、音響・負荷測定、音量を揃えたDAW試聴、長時間・最大構成の検証を実行する。
- [ ] 7.5 測定に基づき試聴プリセットと旧Block系の音質を調整し、承認済み閾値で評価する。
- [ ] 7.6 メインAttack/Bloom/Tail Shapeの未承認の意味・範囲と非指数減衰を確定し、実装・検証する。

## 8. Phase 11: measured-loss correction and processing cost
- [x] 8.1 v0.1.16の計測結果を基にMulti-Tap Smearの符号付き疎FIRのエネルギー正規化、粒子・変調合成の有界な試験補償、Texture試聴候補のレベルとMixを調整する。
- [x] 8.2 リング読み取り、Slow Frequency DriftのHilbert FIR、FFTバタフライと左右FFTスケジュール、変調先参照の準備側省略を改善し、回帰テストを追加する。
- [x] 8.3 品質測定に反復、長い有限応答、全ブロック負荷統計、プリセットのトーン入力、エネルギー整合診断を追加する。
- [ ] 8.4 CI・OpenSpec strict、v0.1.16との比較測定、レベルを揃えたDAW試聴、最大構成の定常・遷移負荷を確認する。試験補償を製品合格値とみなさない。
- [ ] 8.5 新規SIMDカーネルの必要性、未使用経路の動的休止、Dual Tank端点休止、構造再構築削減・動的品質管理を実測と既存契約に基づき確定する。変調可能なMixやFreezeの状態保持は無断で削らない。
