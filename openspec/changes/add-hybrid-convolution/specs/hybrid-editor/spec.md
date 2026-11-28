## ADDED Requirements

### Requirement: IRとHybrid編集
GUI SHALL 既存の編集機能を維持し、統合Convolution画面でIR A/B波形・経路・編集・生成・Morph・帯域減衰・ルート・レイテンシ・有効構成と準備進捗を編集/表示できるようにする。非対応設定を明示する。

#### Scenario: 構成編集
- **WHEN** IR処理の準備が続く状態で編集する
- **THEN** 編集中と音声側の有効設定を区別して表示する

### Requirement: パラメーターとホスト互換
追加パラメーター SHALL 安定ID、型、単位、範囲、既定値、オートメーション可否を台帳化し、既存IDを変更しない。既存VST3クラスIDとホスト状態復元を維持する。

#### Scenario: 旧セッション
- **WHEN** 既存版で保存したDAW状態を読み込む
- **THEN** FDN単独で従来設定を復元する

#### Scenario: 構造変更
- **WHEN** ホスト又はGUIからIR/ルートを変更する
- **THEN** 音声コールバック外の準備経路を用いる

### Requirement: Hybridプリセット
プリセット SHALL JSONスキーマの移行、Full・IR・Hybrid部分設定、資産ID・編集レシピ・生成版・ルートを保存し、Undo/Redo、A/B比較、部分読込と失敗時の状態保全を提供する。実行中残響波形は保存対象に含めない。

#### Scenario: IR部分読込
- **WHEN** IRプリセットを読み込む
- **THEN** 対象外のFDNとホスト設定を変更しない

#### Scenario: 完全復元
- **WHEN** 有効な資産を持つFullを再読込する
- **THEN** 同じ設定とIRを再現する

#### Scenario: 未知の版
- **WHEN** 非対応の新しい状態を読み込む
- **THEN** 通知し現在の有効設定を保持する
