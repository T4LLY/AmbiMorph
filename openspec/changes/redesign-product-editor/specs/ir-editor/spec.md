## ADDED Requirements

### Requirement: IR専用画面
Convolutionタブ SHALL Settingsから独立し、IR A、IR B、Morph結果の各ビューで波形、非破壊編集レシピ、生成、分析、Morphを扱う。A/Bの最新の正常な編集結果を既存のHybrid準備経路で適用し、編集・有効構成・オフラインMorphを区別する。ネイティブWAV選択と手動適用を維持する。

#### Scenario: WAV読込
- **WHEN** Browseで有効なWAVを選択して読み込む
- **THEN** 選択中のA/Bスロットに自動で読み込み、成功後にルートを選択し、自動適用が有効かつ準備可能なら検証経由で音声へ反映する

#### Scenario: 選択キャンセル
- **WHEN** ファイル選択ダイアログをキャンセルする
- **THEN** 以前のパスとプレビューが保持される

### Requirement: 非破壊編集レシピ
IRエディター SHALL Trim、Reverse、Stretch、Fade、Gain、Normalize、Band gain、Spectral decayを順序付きの手順として追加・並べ替え・削除・編集でき、元のIRと編集後の結果を区別して比較表示する。波形上のハンドルでTrim範囲とFade In/Outを編集できる。Stretchが現行方式ではピッチも変えることを表示する。

#### Scenario: ハンドル編集
- **WHEN** 波形のTrim開始ハンドルをドラッグする
- **THEN** レシピ先頭のTrim手順の開始位置が変わり、編集後プレビューが再生成される

#### Scenario: 順序の保持
- **WHEN** 手順を並べ替える
- **THEN** 指定順で処理され、元のIRは変更されない

### Requirement: ワーカー処理と資源制限
IR処理 SHALL GUIスレッド外のワーカーで実行し、進捗、キャンセル、失敗時の旧プレビュー保持を提供する。製品の最終上限とは区別した有限の暫定試聴プロファイルを初期値とし、詳細設定でMax frames / Max work units / Max file bytesを変更可能にする。

#### Scenario: キャンセル
- **WHEN** 処理中にCancelを押す
- **THEN** 処理が停止し、以前のプレビューが保持される

#### Scenario: 制限未入力
- **WHEN** 詳細設定で必須の資源制限を空欄にして処理を開始する
- **THEN** 処理は開始されず、入力が必要であることが表示される

### Requirement: 生成・分析・Morph
IRエディター SHALL Procedural IR、矩形Room IR、現在の設定による独立FDNレンダリングを生成でき、帯域別の推定RT60とR²（測定不能を含む）を表示し、IR AとIR Bを明示的な遅延・ゲイン・極性・量でMorphできる。推定値と目標値、プレビューと実音声を区別する。

#### Scenario: 測定不能帯域
- **WHEN** 分析で回帰条件を満たさない帯域がある
- **THEN** その帯域は値を補わず測定不能と表示される

#### Scenario: 非互換Morph
- **WHEN** サンプルレート又はチャンネル数が異なるIRをMorphする
- **THEN** 処理は拒否され理由が表示される

### Requirement: IRライブラリと自動適用
Convolutionエディター SHALL 登録フォルダ、WAV名検索、お気に入り、前後選択、選択時の試聴を提供し、フォルダ走査とIR読み込みをGUI/音声スレッド外で実行する。登録フォルダの直下のみを対象とし、走査件数に上限を設ける。ライブラリ設定はDAW状態から分離する。未対応のサムネイル・再帰走査・長さフィルターを提供済みと表示しない。

#### Scenario: ライブラリの試聴
- **WHEN** 登録フォルダ内のWAVを選択する
- **THEN** 有効なファイルを選択中のA/Bに読み込み、通常の自動適用経路で試聴する

#### Scenario: 長い編集処理
- **WHEN** 変更していないレシピのレンダーが複数GUIフレームにまたがる
- **THEN** 同じレシピの処理を再キャンセルせず、失敗又は取消時は前の有効IRを維持する

#### Scenario: 正規化
- **WHEN** Normalizeをレシピに追加する
- **THEN** 全チャンネル共通のピーク係数を適用し、無音を無音のまま保持する
