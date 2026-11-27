## ADDED Requirements

### Requirement: 数値と音響検証
検証 SHALL 直接畳み込み比較、全チャンネル、IR変換・生成・編集、遅延、Morph、ER/Tail、RT60・残響密度・相関・モノ互換を評価する。許容値は承認・測定し未測定を合格としない。

#### Scenario: 参照比較
- **WHEN** 全対応SR・バスと可変ブロックで試験する
- **THEN** 定義済み誤差と全条件の測定結果を記録する

### Requirement: 性能とリアルタイム検証
検証 SHALL 定常・遷移・最大構成で禁止操作、CPU平均/Peak/P99、メモリ、長時間安定性、Freeze、非有限値、ホストPDC、無効時のFFT省略/解放を測定する。

#### Scenario: 資源計測
- **WHEN** 全ルートとIR無効状態を計測する
- **THEN** 承認済み閾値と既存FDN回帰条件を検証する

### Requirement: 既存機能とリリース検証
検証 SHALL 既存全9構成、FX、Freeze、ホスト状態、プリセットを回帰試験し、追加の全ルートと音量を揃えた試聴を行う。CI、DSP-only、OpenSpec、依存監査と実機DAWを実施する。

#### Scenario: 完了判定
- **WHEN** 追加Changeを完了扱いにする
- **THEN** 全承認済み要件の結果と未達事項を報告し未検証の機能を合格としない
