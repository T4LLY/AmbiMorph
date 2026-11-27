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

### Requirement: Modulationの未対応表示
Modulation SHALL 共有ターゲットルーティングとホスト同期が未実装であることを明示し、マトリクスを操作可能に見せない。モジュール内変調の編集先を示す。

#### Scenario: マトリクス未対応
- **WHEN** Modulationを開く
- **THEN** 変調マトリクスは無効表示で、モジュール内変調はEffectsで編集できると案内される
