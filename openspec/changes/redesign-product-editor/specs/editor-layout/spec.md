## ADDED Requirements

### Requirement: 共通レイアウト
エディター SHALL 全画面共通のヘッダー（製品名、版、プリセット、Undo/Redo、A/B、Bypass）、常設マクロ（Mix、Pre-delay、Decay、Size、Width、Late send、Wet input、Output）、8タブ、状態バーを表示する。Late sendはEarly ReflectionsがOffの場合無効とする。

#### Scenario: どの画面からも共通操作
- **WHEN** 任意のタブを表示している
- **THEN** ヘッダーのUndo/Redo/A/B/Bypassとマクロを操作できる

#### Scenario: 状態バー
- **WHEN** 設定を編集・準備・適用する
- **THEN** 状態バーに有効構成（エンジン、拡散方式、ライン数）、準備状態、CPU（計測時）、サンプルレート、報告レイテンシ、最新メッセージが表示される

### Requirement: リサイズと表示倍率
エディター SHALL ホストが提供するリサイズ能力の範囲で可変サイズとし、最小サイズ以上では主要コントロールを欠落させない。狭い幅ではヘッダー・マクロ・タブを折り返し、ページはスクロール可能とする。GUIスケールを変更できる。

#### Scenario: 狭い画面
- **WHEN** 最小サイズまで縮小する
- **THEN** 全タブと共通操作に到達でき、ページ内容はスクロールで表示できる

#### Scenario: 長いファイル名
- **WHEN** 長いIRファイル名やプリセット名を表示する
- **THEN** 表示を省略又は折り返し、隣接コントロールを隠さない

### Requirement: 色に依存しない状態表示
エディター SHALL 準備中、適用済み、拒否、未対応、プレビュー専用の状態を色だけでなく文字又は記号で示す。

#### Scenario: エラー表示
- **WHEN** 検証に失敗する
- **THEN** エラー文が表示され、色覚に依存せず識別できる
