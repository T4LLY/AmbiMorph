## ADDED Requirements

### Requirement: 初期反射方式
初期反射 SHALL Off、Multi-tap、Geometricの排他的な選択を提供する。Multi-tapとGeometricは生成済みタップの処理を共通化し、幾何計算は音声処理外で実行する。

#### Scenario: 無効化
- **WHEN** Offを選択する
- **THEN** 初期反射演算を省略し後期残響は動作する

#### Scenario: 仮想空間の変更
- **WHEN** Geometricで空間形状又は音源位置を変更する
- **THEN** 更新された遅延・反射ゲインを安全に反映する

### Requirement: 初期反射と後期残響の配分
初期反射 SHALL Level、Size、Density、Spread、Width、Absorption、Seed、Late Sendのうち選択方式に対応する制御を提供する。初期反射の直接出力と後期残響への送信を区別する。

#### Scenario: 後期送信
- **WHEN** Late Sendを0に設定する
- **THEN** 初期反射から後期ネットワークへの送信のみ停止する
