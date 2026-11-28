## ADDED Requirements

### Requirement: Spectral Decay直接編集
Mainのグラフ SHALL 対数周波数軸と対数RT60軸で既存の `target_seconds` による目標曲線を描画し、制御点の横ドラッグで周波数、縦ドラッグでDecay ratio、ホイールでQ、ダブルクリックで点追加、右クリックで形状変更・Bypass・削除を行える。選択点の数値入力と双方向に連動する。既存のShape、点数上限、範囲、サンプルレート制約を維持する。

#### Scenario: グラフと数値の一致
- **WHEN** 制御点をドラッグする
- **THEN** 選択点のFrequency/Decay ratio欄が同じ値を示し、数値入力の変更もグラフに反映される

#### Scenario: 点数上限
- **WHEN** 点数が上限に達した状態でダブルクリックする
- **THEN** 点は追加されず、上限に達したことが表示される

### Requirement: 目標と実測の区別
グラフ SHALL 設定上の目標RT60と、明示操作で独立レンダリングしたWet応答から推定した帯域別RT60を区別する。帯域内の連続測定とは見せず、有限長・回帰条件・測定不能を明示し、設定や測定条件が変わった結果は重ねない。

#### Scenario: 未計測
- **WHEN** 未計測のSpectral Decayを表示する
- **THEN** 「Target RT60」と表示され、実測曲線は描画されない

#### Scenario: オフライン帯域測定
- **WHEN** ユーザーがWet応答を測定する
- **THEN** 現行設定を独立インスタンスでレンダリングし、帯域別RT60と回帰品質、応答長、末尾エネルギーを表示する。測定不能帯域は欠損のまま表示し、設定変更時は再測定を促す

### Requirement: 初期反射とFreezeの保持
Main SHALL Early Reflections（Off/Multi-tap/Geometric）、Freeze（Off/Static/Dynamic）を保持し、Late sendとWet input gainは常設マクロから操作できるようにし、Freeze拒否と遷移待ちを状態表示に統合する。

#### Scenario: Freeze拒否
- **WHEN** 非互換構成でFreezeを要求する
- **THEN** 拒否理由が表示され、Freeze要求は元に戻る
