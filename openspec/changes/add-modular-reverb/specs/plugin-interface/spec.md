## ADDED Requirements

### Requirement: ホスト連携
プラグイン SHALL Windows x64向けVST3としてMono-to-Stereo及びStereo-to-Stereoの有効なバス構成を公開し、44.1～192kHzの設計対象範囲で動作する。状態保存、復元、オートメーション、バイパス及び追加レイテンシ報告を行う。

#### Scenario: ホスト状態復元
- **WHEN** セッションを保存して再度読み込む
- **THEN** 設定を復元し有効なDSP構成を準備する

#### Scenario: レイテンシ変更
- **WHEN** 追加アルゴリズム遅延を持つFX構成へ変更する
- **THEN** 実際の報告対象レイテンシをホストに通知し意図的な残響遅延と区別する

### Requirement: 承認済み開発基盤
製品 SHALL Rust Stableの8クレートWorkspaceで開発し、初期版を0.1.0、製品ライセンスをMITとし、nice-plugを用いてWindows x64向けVST3のみを初期提供する。依存解決はリポジトリ内のCargo.lockで固定し、採用版と推移的依存のライセンス・配布条件を検証する。

#### Scenario: 再現可能なビルド
- **WHEN** 確定した依存とCargo.lockを使ってWindows x64向けにビルドする
- **THEN** ロック済み依存でビルドでき、製品版・ライセンスとVST3成果物が確認できる

#### Scenario: ホスト境界の分離
- **WHEN** DSP中核・エンジン・オフライン検証をビルドする
- **THEN** nice-plug、VST3 API及びGUIフレームワークを必要とせず、ホスト接続は外側のクレートに限定される
