## ADDED Requirements

### Requirement: 音響品質の定量評価
検証 SHALL IR、RT60、Echo Density、Spectral Flatness、Modal Distribution、Stereo Correlation、Mono Compatibility、エネルギー収支及び長時間安定性を記録する。目標誤差は承認済みの条件で評価する。

#### Scenario: 9構成の評価
- **WHEN** 3拡散方式と3ライン数の全組合せを試験する
- **THEN** 同一条件の比較結果を保存する

#### Scenario: 特殊FX
- **WHEN** 非線形又は時変構成のIRを評価する
- **THEN** 入力レベル、Seed及び変調条件を明記し固定線形応答と混同しない

### Requirement: 回帰と実時間検証
検証 SHALL 構造変更、Freeze、パラメーター変更、プリセット互換、決定論的生成、実時間禁止操作、CPU・メモリ、長時間動作及びホスト検証を含む。未確定の性能基準を合格と扱ってはならない。

#### Scenario: リリース判定
- **WHEN** 実装と検証が完了したと判断する
- **THEN** 承認済みの判定基準と全必須結果が記録されている
