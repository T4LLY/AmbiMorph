## ADDED Requirements

### Requirement: 独立した音声処理
AmbiMorph SHALL DSPをGUI及びホストAPIから独立させ、Mono-to-Stereo及びStereo-to-Stereoの処理を提供する。Dry経路はWet経路のフィルターや残響処理から独立させる。

#### Scenario: ドライ出力
- **WHEN** Mixが0%で音声を入力する
- **THEN** 指定された出力ゲインとチャンネル変換を除き入力信号を維持する

#### Scenario: ステレオ入力
- **WHEN** 左右別々にインパルスを入力する
- **THEN** 左右入力に対応した独立の伝達応答を生成する

### Requirement: 基本エンジンの軽量処理
基本エンジン SHALL CPU上でFloat32を使用し、FFT、コンボリューション及びGPUを要求しない。基本エンジンの追加報告レイテンシは0サンプルとし、意図的なPre-delayや残響到達時間とは区別する。

#### Scenario: 基本構成の処理
- **WHEN** 高負荷モジュールを使用せず処理する
- **THEN** FFT及びGPU依存なしで動作し、追加レイテンシは0となる
