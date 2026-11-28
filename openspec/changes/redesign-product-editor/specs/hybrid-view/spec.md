## ADDED Requirements

### Requirement: 定義済みHybridルートの表示
Convolutionタブ SHALL 既存仕様で定義済みの6ルート（FDN only、IR only、Parallel、IR→FDN、FDN→IR、ER/Tail）の信号経路を自由なノードエディターではなく定義済みの略図として表示し、略図が共通Dryや遅延補償を省略していることを明示する。

#### Scenario: ルート図の確認
- **WHEN** ルート名を選んで図を表示する
- **THEN** そのルートのWet経路の略図が表示される

### Requirement: 未統合状態の明示
Convolutionタブ SHALL ライブ統合前はルート選択・ゲイン・ER/Tail調整を操作不可として表示し、有効ルートがAlgorithmic / FDN onlyであること、報告レイテンシ、各ルートのFreeze対応状況を示す。有限IRの無限保持を示唆しない。

#### Scenario: ライブ統合前
- **WHEN** Convolutionタブを開く
- **THEN** 有効ルートはFDN onlyと表示され、他のルートを音声に適用する操作は提供されない

### Requirement: 統合試聴の操作
Convolutionタブ SHALL A/Bのチャンネル候補、自動適用の有効/無効、明示的な適用、dBゲイン、ParallelでのIR/FDNバランスとA/Bブレンド、準備中/有効状態を表示する。A/Bブレンドは構造変更として検証後に適用し、連続リアルタイムMorph又はオートメーションとして表示しない。

#### Scenario: 未準備IR
- **WHEN** 新しいIRの読込又は編集が失敗するか、選択したスロットが存在しない
- **THEN** 前の有効設定を維持してエラーを表示する

#### Scenario: FDNからIRを試聴
- **WHEN** FDN onlyでWAVの読込が成功する
- **THEN** IR onlyと対象A/Bを選択し、Auto applyが有効なら既存の検証経路に渡す

#### Scenario: ホスト復元
- **WHEN** Hybrid設定を含む状態を復元する
- **THEN** GUIのルートと資産を復元し、開いただけで別設定を再適用しない

### Requirement: コンパクトなルーティング操作
エディター SHALL IR A/Bの資産・マッピング情報とゲイン操作を分離し、固定幅のノブを横並びにする。幅が不足する場合は折り返す。既存のゲイン、Balance、適用方式を変更しない。

#### Scenario: 横幅の変化
- **WHEN** Convolution画面をリサイズする
- **THEN** ゲインとBalanceのノブが重ならず、必要に応じて折り返される
