## ADDED Requirements

### Requirement: ライン構成の可視化
Network SHALL ライン数（4/8/16）、拡散方式（Matrix/All-pass/Scattering）、Seed、Size/Center/Spread/Regularity、Distributionを編集でき、各ラインの長さ（ms及び実サンプル数）、ロック状態、FX割当をバー表示する。拡散方式の異なる構造を同一の信号図で示さない。生成設定を上段に配置し、ライン一覧とスリムなインスペクターを下段に分離する。狭い幅では縦に積み、隣接領域に重ねない。

#### Scenario: ライン選択
- **WHEN** ラインのバーをクリックする
- **THEN** インスペクターにそのラインの長さ、Lock/Auto、FX割当、Input L/R、Output L/Rが表示され編集できる

#### Scenario: 非アクティブライン
- **WHEN** 16ラインから8ラインに切り替えて戻す
- **THEN** 非アクティブだったラインの設定が保持されている

### Requirement: 空間配分とロック
インスペクター SHALL Input L/RとOutput L/Rを独立して編集でき、XYパッドを補助操作として提供する。Lockした手動値、Auto復帰、未ロックラインのみの再生成を維持する。複数選択時はLock/Auto/FX割当を一括設定できる。

#### Scenario: 再生成
- **WHEN** Regenerate unlockedを実行する
- **THEN** ロックされたラインの長さは変わらない

#### Scenario: 一括割当
- **WHEN** 複数ラインを選択してFXチェーンを割り当てる
- **THEN** 選択した全ラインに同じチェーンが割り当てられる
