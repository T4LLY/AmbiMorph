## ADDED Requirements

### Requirement: 共有ネットワークと独立配分
空間処理 SHALL 1つのFDNを共有し左右入力を独立に各ラインへ配分し、各ラインの出力を左右へ独立に配分する。配分の個別編集とSeed生成を提供する。

#### Scenario: 左右独立入力
- **WHEN** 左のみ、右のみのインパルスを別々に処理する
- **THEN** 入力が単純なモノラル合成に置き換えられない

#### Scenario: 個別配分
- **WHEN** 1ラインの出力配分を変更する
- **THEN** 他のラインの設定を保持したまま出力配分を更新する

### Requirement: 空間配分の正規化
空間処理 SHALL Width、Input Spread、Crossfeed、Input/Output Pan及びOutput Polarityを扱い、入出力ゲインの正規化を行う。相関値を直接保証せず、モノラル互換性を測定可能にする。

#### Scenario: モノラル互換性
- **WHEN** ステレオ出力をモノラル合成する
- **THEN** 相関及びキャンセルを評価できる
