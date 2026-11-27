# AmbiMorph — 製品用エディターへのGUI再設計

## Why
v0.1.6のGUIはDSP機能の確認を主目的とした構成で、設定編集後にApply settingsを押す必要があり、基本値・ライン・FX・Spectral Decay・IRが数値の縦並びになっている。音を聴きながら基本値を操作し、必要な時だけ内部構造へアクセスできる製品用エディターへ発展させる。機能は削除せず、操作の導線・状態管理・描画部品を再編成する。

`AmbiMorph-GUI-Improvement-Proposal.md`（設計提案、2026-11-26）を基に、ユーザーの実施指示（2026-11-26）を受けて本Changeとして採用する。

## What Changes
- 共通ヘッダー（製品名、プリセット、Undo/Redo、A/B、Bypass）、常設マクロ（Mix、Pre-delay、Decay、Size、Width、Output）、9タブ（既存7画面＋IR、Hybrid）、状態バー（有効構成、準備状態、CPU、SR、追加レイテンシ）。
- Apply settingsボタンを廃止し、連続値の即時反映と構造変更の自動適用（GUI外ワーカーでの検証、世代管理、失敗時の旧構成保持）に置き換える。
- ホスト所有のOutput Gain/Bypassを、ホストの変更通知・オートメーションジェスチャーと同期して操作可能にする。
- 共通ウィジェット（Knob、ParameterField、DecayCurve、WaveformEditor、SpatialPad、DelayLineGraph、RoutingDiagram、LoadHistory、StatusBar）と共通操作規則。
- Spectral Decayの直接編集、Networkのライン長分布・インスペクター、FXチェーンのドラッグ並べ替え・検索・複製、IR専用波形エディターと非破壊レシピ、定義済みHybridルートの表示、ファイルベースのプリセットブラウザー、Performance/Settingsの整理。
- `reverb-gui` 内部を editor / theme / widgets / pages / controllers に分離する。DSP・ホスト・プリセットの責務は既存クレートに残す。

## Capabilities
### New Capabilities
- `editor-layout`: 共通レイアウト、ヘッダー、マクロ、タブ、状態バー、リサイズ。
- `editor-synchronization`: 自動適用、変更分類、世代管理、競合、操作単位の履歴、ホストパラメーター同期。
- `editor-widgets`: 共通ウィジェットと操作規則、アクセシビリティ。
- `decay-editor`: Spectral Decayの直接編集。
- `network-editor`: ライン構成の可視化とインスペクター。
- `effects-editor`: FXチェーン編集。
- `ir-editor`: IR専用オフライン波形編集。
- `hybrid-view`: 定義済みHybridルートの表示と未統合状態の明示。
- `preset-browser`: ファイルベースのプリセット管理。
- `monitoring-pages`: Modulation、Performance、Settingsの整理。

### Modified Capabilities
- `user-interface`（`add-modular-reverb`）: 7画面を維持したうえでIRとHybridを追加した9画面とし、Apply操作を前提としない。

## Impact
- 対象クレート: `reverb-gui`（全面再構成）、`reverb-plugin`（エディター寸法・リサイズ、ParamSetter経由のホストパラメーター操作、状態表示用テレメトリ）。DSP・エンジン・プリセット形式・VST3クラスID・ホストパラメーターIDは変更しない。
- 新規外部依存は追加しない。Windowsのファイルダイアログは既存の `windows-sys` 機能範囲を拡張して使う。
- `add-modular-reverb` と `add-hybrid-convolution` の既存タスクを完了扱いにしない。IRのライブ適用、Hybridルートの音声統合、共通変調ルーティング、入出力メーター、Width/Wet inputの連続反映経路はDSP/ホスト側の対応が先行するため本Changeでは操作可能にしない。
- 製品バージョン変更、git tag、DAW試聴結果の主張は含めない。
