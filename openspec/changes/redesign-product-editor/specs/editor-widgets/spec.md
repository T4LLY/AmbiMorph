## ADDED Requirements

### Requirement: 共通ウィジェット
エディター SHALL Knob、ParameterField、DecayCurve、WaveformEditor、SpatialPad、DelayLineGraph、RoutingDiagram、LoadHistory、StatusBarを共通部品として提供し、各画面で再利用する。汎用の数値入力を一律にノブへ変換せず、整数・列・タップには適切な入力を用いる。

#### Scenario: 単位付き入力
- **WHEN** ParameterFieldに値を入力する
- **THEN** 単位が表示され、定義範囲にクランプされる

### Requirement: 共通操作規則
共通ウィジェット SHALL ダブルクリックによる既定値復帰（承認済み既定値がある場合）、Shift＋ドラッグによる微調整、直接数値入力、マウスホイール、単位表示、ツールチップを同じ規則で提供する。キーボードフォーカスで主要操作が可能である。

#### Scenario: 既定値復帰
- **WHEN** 既定値が承認済みのKnobをダブルクリックする
- **THEN** その既定値に戻り、通常の反映経路で適用される

#### Scenario: 微調整
- **WHEN** Shiftを押しながらKnobをドラッグする
- **THEN** 通常の1/10の感度で値が変化する
