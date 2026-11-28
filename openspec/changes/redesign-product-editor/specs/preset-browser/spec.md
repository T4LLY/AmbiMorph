## ADDED Requirements

### Requirement: ファイルベースのプリセットブラウザー
Presets SHALL 保存先フォルダーのJSONプリセットを一覧し、カテゴリー（Full、Network、FX Chain、Module、Decay、Spatial、Favorites、Audition candidates）、検索、お気に入り、保存、上書き確認、Import、Export、削除、試聴、選択対象への部分適用を提供する。既存のPreset JSONスキーマの読み込み互換性を維持する。Hybrid及びIR A/Bは既存の明示埋め込み候補の範囲で使用できるが、製品保存方針を確定したものではない。IR A/Bは適用済みHybridのルート、資源制限、埋め込み方針を保持してスロット資産・マッピング・ゲイン・編集由来のみを置換する。

#### Scenario: 保存と再読込
- **WHEN** 名前とスコープを指定して保存し、一覧から適用する
- **THEN** 保存時と同じ対象設定が復元され、スコープ外の設定は変更されない

#### Scenario: 検索
- **WHEN** 検索欄に文字列を入力する
- **THEN** 名前に一致するプリセットだけが表示される

#### Scenario: IR部分適用
- **WHEN** 明示埋め込み済みのIR A/Bプリセットを適用済みHybridへ読み込む
- **THEN** 宛先のルート・制限・埋め込み方針を維持してIRだけを検証付きで置換し、失敗時は旧設定を保持する。IR編集ドラフトの復元は明示操作とする

### Requirement: 部分適用の事前表示と状態保全
Presets SHALL 適用前に変更対象（例: 選択中のFX Chain）を表示し、未知の版・不正JSON・資産欠落・無効設定では現在の有効構成を保持して理由を表示する。Full graphはホスト所有のOutput Gain/Bypassを含まない。

#### Scenario: 未知の版
- **WHEN** 非対応の版のプリセットを適用する
- **THEN** 適用されず、現在の構成が保持され、理由が表示される

### Requirement: 試聴
Presets SHALL 選択したプリセットを一時適用し、Keep又はRevertで確定・取り消しできる。Audition candidatesを承認済み工場プリセットとして表示しない。

#### Scenario: 試聴の取り消し
- **WHEN** 試聴後にRevertする
- **THEN** 試聴前の構成に戻る
