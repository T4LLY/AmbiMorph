## ADDED Requirements

### Requirement: Performance表示
Performance SHALL Current/Peak/Mean/P99、Overloads、Active FX、Chain memory、Static compensation、Faultを整理して表示し、計測中はGUIが取得した負荷の履歴を描画する。取得経路のない総グラフメモリ・個別モジュール測定・遷移状態は未接続と表示する。

#### Scenario: 計測オフ
- **WHEN** 計測を無効にしている
- **THEN** 負荷値と履歴は表示されず、計測が無効であることが示される

### Requirement: Settings表示
Settings SHALL GUIスケール、品質方針、IR資源制限、ホスト情報（サンプルレート、最大ブロック長、バス）、プリセット保存先を表示・変更でき、開発者向け詳細は折りたたみ表示とする。過負荷による自動ライン数削減やFX無効化を行わない方針を維持する。

#### Scenario: GUIスケール
- **WHEN** GUIスケールを変更する
- **THEN** エディターの表示倍率が変わり、次回のエディター起動時も維持される

### Requirement: Modulationの対応表示
Modulation SHALL 実装済みの共通ソース、変調先、個別深さ、Bypass、ホストテンポ同期及びMaster Depthを編集できる。未承認・未実装の帰還パラメーターは割当候補に出さず、割当先のない経路は休止状態を明示する。モジュール内変調の編集先も示す。

#### Scenario: 共有マトリクス
- **WHEN** Modulationで対応するソースを複数の変調先に割り当てる
- **THEN** 設定を既存の検証・自動適用経路で適用し、個別深さとBypassを編集できる

#### Scenario: 未割当の変調先
- **WHEN** 対応する外部FXが割り当てられていない又はBypassされている
- **THEN** 当該変調先を休止と表示し、未実装の帰還変調を操作可能に見せない
