## ADDED Requirements

### Requirement: 共通変調エンジン
変調 SHALL Sine、Triangle、Sample & Hold、Smooth Random、Random Walk、Envelope Follower、Multi-LFO及びホストテンポ同期を提供する。ソースを複数の対応パラメーターに割り当てられる。

#### Scenario: ソース共有
- **WHEN** 1つのLFOを2つの対象に割り当てる
- **THEN** 同じソースの出力を再利用し個別の深さで適用する

#### Scenario: 未使用ソース
- **WHEN** 全割当を解除する
- **THEN** 当該ソースの演算を省略する

### Requirement: 変調の連続性
変調 SHALL Seedを保存し、低周波処理は制御レートと補間を用い、必要な処理のみサンプル単位とする。変調先の有効範囲及び安定性条件を超えてはならない。

#### Scenario: 境界を超える変調
- **WHEN** 変調によって有効範囲を超える値が要求される
- **THEN** 定義済みの安全な範囲内に制限される
