## ADDED Requirements

### Requirement: 波形と時間編集
IR編集 SHALL 波形表示、Trim、Reverse、Stretch、時間包絡、Gainの非破壊編集を提供する。処理順序、時間基準、ピッチ維持の有無、正規化を明示する。

#### Scenario: 逆再生
- **WHEN** Trim済みIRをReverseする
- **THEN** 定義された範囲と順序で各経路の応答が反転する

#### Scenario: 取消
- **WHEN** 時間包絡編集を取り消す
- **THEN** 直前の編集レシピと応答に戻る

### Requirement: 帯域別減衰編集
IR編集 SHALL 共通Spectral Decayの操作体系でIRの周波数別時間減衰を設定できるようにし、出力EQと既存FDN設定から区別する。目標と測定値及び測定不能を表示する。

#### Scenario: 帯域別変更
- **WHEN** 高域の残響を短くする
- **THEN** 検証用IRの高域時間減衰が短くなりFDN設定は変化しない

#### Scenario: 測定不能
- **WHEN** 短い非指数IRを分析する
- **THEN** 未測定のRT60を保証値として表示しない

### Requirement: IR合成とMorph
IR処理 SHALL 2 IRの合成・モーフィングを提供し、時間・チャンネル・極性・ゲインの整合条件を明示する。端点は元の処理済みIRに一致し、変化は承認済み遷移規則で反映する。

#### Scenario: 端点
- **WHEN** Morphを両端に設定する
- **THEN** それぞれのIRに対応する応答となる

#### Scenario: 連続変化
- **WHEN** Morphを再生中に操作する
- **THEN** 合意した連続性と資源制限を満たす

### Requirement: IR側の音響加工
IR側 SHALL フィルターと変調を独立して利用でき、配置、時変処理と静的IR加工の区別、パラメーター範囲、非対応状態を明示する。未使用の処理は省略する。

#### Scenario: 追加加工無効
- **WHEN** 追加フィルターと変調を無効にする
- **THEN** 固定線形畳み込みの数値参照と一致する
