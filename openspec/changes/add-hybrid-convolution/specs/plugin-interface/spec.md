## MODIFIED Requirements

### Requirement: 承認済み開発基盤
製品 SHALL Rust Stableで開発し、初期8クレートWorkspaceを維持して reverb-convolution、reverb-ir、reverb-hybrid の3クレートを追加した計11クレートへ拡張する。初期版は0.1.0の履歴を維持し、製品ライセンスをMITとし、nice-plugを用いてWindows x64向けVST3のみを初期提供する。依存解決はリポジトリ内のCargo.lockで固定し、採用版と推移的依存のライセンス・配布条件を検証する。

#### Scenario: 再現可能なビルド
- **WHEN** 確定した依存とCargo.lockを使ってWindows x64向けにビルドする
- **THEN** ロック済み依存でビルドでき、製品版・ライセンスとVST3成果物が確認できる

#### Scenario: ホスト境界の分離
- **WHEN** DSP中核・エンジン・オフライン検証をビルドする
- **THEN** nice-plug、VST3 API及びGUIフレームワークを必要とせず、ホスト接続は外側のクレートに限定される

#### Scenario: FFT依存の分離
- **WHEN** 既存FDN基本DSPを追加エンジンなしでビルドする
- **THEN** FFT・IR読込及び追加クレートに依存せず従来のDSP-only検証を実行できる
