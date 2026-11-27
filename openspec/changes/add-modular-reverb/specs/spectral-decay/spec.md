## ADDED Requirements

### Requirement: パラメトリックRT60
Spectral Decay SHALL 基準DecayとFrequency、Decay Ratio、Q、Bell/Low Shelf/High Shelf、Bypassを持つ制御ポイントで周波数別の目標RT60を設定可能とする。通常の出力EQとは独立させる。

#### Scenario: 帯域別減衰
- **WHEN** 中域のDecay Ratioを高域より長く設定する
- **THEN** 検証用の標準構成で中域の測定RT60が高域より長くなる

#### Scenario: ポイントの無効化
- **WHEN** 制御ポイントをBypassする
- **THEN** そのポイントを除いた目標曲線と減衰設計に更新される

### Requirement: 実効減衰と近似誤差
減衰設計 SHALL メイン遅延と追加散乱遅延を考慮し、静的補償及びFXの影響を評価する。任意の非線形・変調FXについて正確なRT60を保証したと表示してはならない。達成不能な設定又は近似誤差を明示する。

#### Scenario: 追加遅延
- **WHEN** Scatteringの短遅延構造を変更する
- **THEN** 減衰設計を更新し目標と実効特性の差を評価する

#### Scenario: 非線形FX
- **WHEN** 測定条件依存のFXを使用する
- **THEN** RT60が目標又は近似値であることを示す
