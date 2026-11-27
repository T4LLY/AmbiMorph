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


### Requirement: 帰還外変調と状態保存
対応済みのWet入出力・幅、Pre/Post/Parallel FXのチェーン及びスロットMix、対応済みステレオFXパラメーターの共通変調 SHALL 保存された基準値へ有界の深さを適用する。共通変調の構成はFull及びModulationプリセットとDAWの設定に保存し、ホストMaster Depthは独立したオートメーション対象とする。未対応の帰還変調を許可してはならない。

#### Scenario: 変調深さゼロ
- **WHEN** Master Depthをゼロにする
- **THEN** 平滑化後は保存基準値に戻り、Dry経路と設定値を変更しない

#### Scenario: テンポ不明
- **WHEN** ホストが有効なテンポを通知しない
- **THEN** 保存されたHz設定を使用し、処理を継続する

#### Scenario: 変調プリセットの部分読込
- **WHEN** Modulationプリセットを読み込む
- **THEN** ソースと割当のみを復元し、チェーン定義・ネットワーク・ホストパラメーターは変更しない
