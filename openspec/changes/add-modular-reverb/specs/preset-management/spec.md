## ADDED Requirements

### Requirement: 階層的な保存と復元
プリセット SHALL Full、Network、FX Chain、Module、Decay、Spatial、Modulationの保存単位を持ち、スキーマ版、安定ID、Seed、割当、設定を保存する。部分読込、Undo/Redo、A/B比較を提供する。

#### Scenario: 部分読込
- **WHEN** Decayプリセットを読み込む
- **THEN** 対象外のネットワーク・FX設定を変更しない

#### Scenario: 完全復元
- **WHEN** Fullプリセットを保存し再読込する
- **THEN** 保存した設定と生成構造を再現する

### Requirement: 互換性と標準プリセット
プリセット SHALL 旧スキーマの明示的な移行と不正データの検証を行う。標準プリセットはdesign.mdの15方向を採用対象とする。未対応版を黙って設定欠落した状態で読み込まない。

#### Scenario: 未知の形式
- **WHEN** 未対応の新しいスキーマ版を読み込む
- **THEN** 理由を通知し現在の設定を維持する

### Requirement: プリセット保存形式
プリセット SHALL JSON形式を使用する。保存形式の処理は音声コールバック外で行う。

#### Scenario: JSON往復
- **WHEN** 有効なプリセットをJSONに保存し再読込する
- **THEN** 承認済みの保存対象を復元し、スキーマ版と設定の検証を行う
