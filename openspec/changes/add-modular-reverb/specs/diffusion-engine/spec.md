## ADDED Requirements

### Requirement: 排他的な拡散方式
拡散エンジン SHALL Matrix（Householder）、All-pass拡張型、Scattering（Paraunitary FFDN）を提供する。通常動作では選択方式だけを処理し、切替時のみ遷移仕様に従う。

#### Scenario: 方式の選択
- **WHEN** 各ライン数で各方式を選ぶ
- **THEN** 9通りの組合せが有効である

#### Scenario: 非選択方式
- **WHEN** 定常状態の処理を計測する
- **THEN** 他の拡散方式の音声演算は実行されない

### Requirement: 損失のない散乱構造
散乱構造 SHALL 減衰処理と分離し、固定された損失のない設定では遅延状態を含めたエネルギー保存条件を満たす。Seedによる生成でも直交又はParaunitary条件を満たさない構造を使用してはならない。

#### Scenario: 損失なしの検証
- **WHEN** 減衰と特殊FXを除いて有限の入力エネルギーを与える
- **THEN** 蓄積エネルギーを含む収支が定義済み許容誤差内となる

#### Scenario: 不正な行列
- **WHEN** 保存条件に違反する候補が生成される
- **THEN** 候補を採用せず有効な旧構造を維持する

### Requirement: 拡散特性の編集
拡散方式 SHALL 対応するDiffusion、Scatter、Texture及び生成Seedの制御を提供し、方式固有で非対応の操作は明示する。時間方向の拡散とライン間の混合を区別する。

#### Scenario: 非対応パラメーター
- **WHEN** Matrix方式で時間散乱固有の設定を選ぶ
- **THEN** 非対応であることが表示され、保存済み設定を失わない
