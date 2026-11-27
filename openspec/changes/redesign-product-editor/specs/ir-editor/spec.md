## ADDED Requirements

### Requirement: IR専用画面
IRタブ SHALL Settingsから独立し、IR A、IR B、Morph結果の各ビューで波形、非破壊編集レシピ、生成、分析、Morphを扱う。全てエディター内のオフラインプレビューであり、音声Wet経路・ホスト状態・プリセットに接続しないことを常時表示する。既存のネイティブWAV選択を維持する。

#### Scenario: WAV読込
- **WHEN** Browseで有効なWAVを選択して読み込む
- **THEN** 選択中のスロットに波形が表示され、DAWの音声は変化しない

#### Scenario: 選択キャンセル
- **WHEN** ファイル選択ダイアログをキャンセルする
- **THEN** 以前のパスとプレビューが保持される

### Requirement: 非破壊編集レシピ
IRエディター SHALL Trim、Reverse、Stretch、Fade、Gain、Band gain、Spectral decayを順序付きの手順として追加・並べ替え・削除・編集でき、元のIRと編集後の結果を区別して比較表示する。波形上のハンドルでTrim範囲とFade In/Outを編集できる。Stretchが現行方式ではピッチも変えることを表示する。

#### Scenario: ハンドル編集
- **WHEN** 波形のTrim開始ハンドルをドラッグする
- **THEN** レシピ先頭のTrim手順の開始位置が変わり、編集後プレビューが再生成される

#### Scenario: 順序の保持
- **WHEN** 手順を並べ替える
- **THEN** 指定順で処理され、元のIRは変更されない

### Requirement: ワーカー処理と資源制限
IR処理 SHALL GUIスレッド外のワーカーで実行し、進捗、キャンセル、失敗時の旧プレビュー保持を提供する。承認済み製品制限が定まるまでMax frames / Max work units / Max file bytesの明示入力を必須とする。

#### Scenario: キャンセル
- **WHEN** 処理中にCancelを押す
- **THEN** 処理が停止し、以前のプレビューが保持される

#### Scenario: 制限未入力
- **WHEN** 資源制限を入力せずに処理を開始する
- **THEN** 処理は開始されず、入力が必要であることが表示される

### Requirement: 生成・分析・Morph
IRエディター SHALL Procedural IR、矩形Room IR、現在の設定による独立FDNレンダリングを生成でき、帯域別の推定RT60とR²（測定不能を含む）を表示し、IR AとIR Bを明示的な遅延・ゲイン・極性・量でMorphできる。推定値と目標値、プレビューと実音声を区別する。

#### Scenario: 測定不能帯域
- **WHEN** 分析で回帰条件を満たさない帯域がある
- **THEN** その帯域は値を補わず測定不能と表示される

#### Scenario: 非互換Morph
- **WHEN** サンプルレート又はチャンネル数が異なるIRをMorphする
- **THEN** 処理は拒否され理由が表示される
