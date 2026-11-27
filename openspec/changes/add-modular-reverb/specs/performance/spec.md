## ADDED Requirements

### Requirement: 手動品質と負荷監視
性能管理 SHALL ディレイ数、方式、FXをユーザーが決定し、CPU負荷を理由に無断で変更しない。平均・ピーク処理負荷、DSPメモリ、過負荷警告及び任意のモジュール別計測を提供する。

#### Scenario: 過負荷
- **WHEN** 処理時間がブロックの時間予算を超える
- **THEN** 警告を通知し音質設定を勝手に変更しない

#### Scenario: 詳細計測の停止
- **WHEN** プロファイリングを無効にする
- **THEN** 詳細計測の追加処理を停止する

### Requirement: 最適化と測定
実装 SHALL Scalar経路を保持し、`std::arch` による実行時CPU機能検出で対応するSIMDを選択できる。平均・最大・P99処理時間とメモリ量を再現可能な条件で計測する。実測していない性能を保証しない。

#### Scenario: CPU機能差
- **WHEN** SIMD非対応環境で起動する
- **THEN** Scalarで正常に処理する

#### Scenario: 比較測定
- **WHEN** 同一入力でScalarとSIMDを測定する
- **THEN** 定義済み誤差内の音声結果と処理時間を記録する
