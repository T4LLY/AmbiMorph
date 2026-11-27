# AmbiMorph — セミモジュラー型リバーブの新規開発

## Why

アンビエント、民族楽器、自然楽器のアタックと音程感を保ちながら、滑らかで有機的な残響を低い定常CPU負荷で生成する。残響空間の内部構造と、反復する音響処理そのものを設計できる独立したプラグインを目指す。

## What Changes

- 4 / 8 / 16ラインの共有FDN / FFDN、3種類の排他的拡散エンジン。
- セミモジュラー型の内部FX、任意ラインへのチェーン割当、独立したDSP状態。
- パラメトリック周波数別RT60、静的ゲイン補償と動的安定性保護。
- 状態を可能な限り維持する差分遷移、手動品質設定と負荷監視。
- Static / Dynamic Freeze、Off / Multi-tap / Geometric初期反射。
- Seedによるディレイ長と空間配分の生成、個別編集。
- 共通変調、時間構造制御、階層型プリセット、詳細編集GUI、ホスト連携、定量評価。

## Capabilities

### New Capabilities

- `reverb-core`: 基本音声経路とDSP独立性。
- `delay-network`: ディレイ数、長さ生成、個別編集。
- `diffusion-engine`: Matrix / All-pass / Scattering。
- `feedback-effects`: モジュール契約とFXカタログ。
- `effect-chain`: チェーン管理、割当、状態分離。
- `spectral-decay`: 周波数別RT60。
- `early-reflections`: 初期反射生成。
- `spatial-processing`: 共有FDNのステレオ配分。
- `modulation`: 共通変調エンジン。
- `temporal-shaping`: 残響の立ち上がりと時間構造。
- `freeze`: 静的・動的残響保持。
- `feedback-stability`: 静的補償、動的保護。
- `state-transition`: 差分変更・状態遷移。
- `realtime-processing`: 実時間安全性と休止。
- `performance`: 負荷監視・最適化・測定。
- `parameter-management`: 型、ID、検証、オートメーション。
- `preset-management`: 保存・部分復元・互換性。
- `user-interface`: 編集画面と監視画面。
- `plugin-interface`: ホストとの接続。
- `dsp-validation`: 音響品質・性能・回帰評価。

### Modified Capabilities

なし（新規プロジェクトを想定）。

## Impact

- 対象: AmbiMorph リポジトリ。実装コードはこの変更提案には含めない。
- 承認済み技術基盤: Rust Stable・8クレートWorkspace、Windows x64 / VST3、nice-plug、egui + nice-plug-egui、CPU/Float32、Scalar/実行時SIMD、44.1～192 kHz、Mono-to-Stereo / Stereo-to-Stereo、JSONプリセット、MIT、Cargo.lock、初期版0.1.0。DSPとホスト接続を分離する。
- 基本エンジンはFFT、コンボリューション、GPU、外部IRに依存しない。選択的高負荷FXのFFTは例外候補。
- 外部DSPプラグインの任意読込、既製品の複製、他OSの初回リリースは対象外。
- 個別承認された13項目と承認済み技術基盤を維持する。それ以外の追加推奨案は仕様草案に含めるが、実装開始前に design.md の残りの承認ゲートを満たすこと。
