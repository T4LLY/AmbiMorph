## MODIFIED Requirements

### Requirement: 操作画面
GUI SHALL Main、Network、Effects、Modulation、Performance、Presets、Settingsの7画面を維持し、IRとHybridを統合したConvolutionを加えた8画面を提供して基本操作と詳細編集を分離する。Spectral Decayを周波数対RT60の曲線として直接編集可能とする。設定の反映に明示的なApply操作を必要としない。

#### Scenario: ライン編集
- **WHEN** Networkから1ラインを選ぶ
- **THEN** 長さ、割当、空間配分を確認及び編集できる

#### Scenario: チェーン編集
- **WHEN** Effectsでチェーンを編集する
- **THEN** 割当先とBypass状態を確認できる

#### Scenario: 既存画面の維持
- **WHEN** エディターを開く
- **THEN** 既存7画面とConvolutionタブが表示され、既存の全パラメーター・FX・プリセット機能にアクセスできる
