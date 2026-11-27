## ADDED Requirements

### Requirement: ライン数の選択
ネットワーク SHALL 4、8、16本を選択可能とし、全ての拡散エンジンで対応する。負荷を理由に自動変更してはならない。

#### Scenario: ライン数変更
- **WHEN** 8本から4本に変更する
- **THEN** 4本の構成へ安全に遷移し設定を勝手に変更しない

### Requirement: 手続き的生成と個別編集
ディレイ長 SHALL Size、Spread、Distribution、Regularity、Seedを用いて生成でき、ラインごとに編集及び再生成時のロックが可能である。生成と品質評価は音声処理外で行う。

#### Scenario: 決定論的生成
- **WHEN** 同じ生成バージョン、Seed、サンプルレート、設定で再生成する
- **THEN** 同じディレイ長配列を取得する

#### Scenario: 個別固定
- **WHEN** ラインをロックしてSeedを変更する
- **THEN** ロックされた長さは維持され他のラインが再生成される

#### Scenario: 減衰更新
- **WHEN** 有効なディレイ長を変更する
- **THEN** 周波数別減衰の設計が更新される
