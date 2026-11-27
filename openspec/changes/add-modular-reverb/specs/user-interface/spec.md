## ADDED Requirements

### Requirement: 操作画面
GUI SHALL Main、Network、Effects、Modulation、Performance、Presets、Settingsを提供し、基本操作と詳細編集を分離する。Spectral Decayを周波数対RT60の曲線として編集可能とする。

#### Scenario: ライン編集
- **WHEN** Networkから1ラインを選ぶ
- **THEN** 長さ、割当、空間配分を確認及び編集できる

#### Scenario: チェーン編集
- **WHEN** Effectsでチェーンを編集する
- **THEN** 割当先とBypass状態を確認できる

### Requirement: GUI技術基盤
GUI SHALL egui及びnice-plug-eguiを使用し、描画・操作・ホスト埋め込みをDSPから分離する。

#### Scenario: GUI付きVST3の操作
- **WHEN** ホストでプラグインのエディターを開閉し設定を編集する
- **THEN** GUI接続が機能し、音声処理はGUIの描画やライフサイクルに依存しない
