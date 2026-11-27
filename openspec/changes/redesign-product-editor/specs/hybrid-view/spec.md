## ADDED Requirements

### Requirement: 定義済みHybridルートの表示
Hybridタブ SHALL 既存仕様で定義済みの6ルート（FDN only、IR only、Parallel、IR→FDN、FDN→IR、ER/Tail）の信号経路を自由なノードエディターではなく定義済みの略図として表示し、略図が共通Dryや遅延補償を省略していることを明示する。

#### Scenario: ルート図の確認
- **WHEN** ルート名を選んで図を表示する
- **THEN** そのルートのWet経路の略図が表示される

### Requirement: 未統合状態の明示
Hybridタブ SHALL ライブ統合前はルート選択・ゲイン・ER/Tail調整を操作不可として表示し、有効ルートがAlgorithmic / FDN onlyであること、報告レイテンシ、各ルートのFreeze対応状況を示す。有限IRの無限保持を示唆しない。

#### Scenario: ライブ統合前
- **WHEN** Hybridタブを開く
- **THEN** 有効ルートはFDN onlyと表示され、他のルートを音声に適用する操作は提供されない
