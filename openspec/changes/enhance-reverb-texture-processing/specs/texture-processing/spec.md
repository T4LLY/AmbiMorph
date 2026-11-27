## ADDED Requirements

### Requirement: Wet FXの配置
エディター SHALL チェーンをPre、Post、Parallel又は帰還ラインに割り当てられる。Texture及び高負荷FXは帰還に配置できない。

#### Scenario: 旧プリセットの読込
- **WHEN** 新規割当を含まない旧設定を読み込む
- **THEN** Pre、Post、Parallelは未割当となり従来の経路を維持する

#### Scenario: 未認証FXの帰還割当
- **WHEN** Texture又は高負荷FXを含むチェーンを帰還ラインに割り当てる
- **THEN** 検証は設定を拒否する

#### Scenario: ParallelのBypass
- **WHEN** ParallelチェーンをBypass又は空にする
- **THEN** Parallelからの加算は行わない

### Requirement: 質感FXの試験実装
実装 SHALL Cloud Diffuser、Bloom、Organic Modulation、Dark Velvet、Multi-Tap Smear、Multiband Diffusion、Granular Cloud、Spectral Mist、Harmonic Halo、Reverse Cloud、Soft Body、Transient Softener及び既存6種の高負荷FXを試験用として提供する。

#### Scenario: 未使用の処理
- **WHEN** FXが未割当又はBypassである
- **THEN** 音声スレッドはそのFXの処理を実行しない

#### Scenario: Spectral Mistの処理
- **WHEN** Spectral Mistを使用する
- **THEN** 準備済みFFTバッファーと窓付きOverlap-Addで振幅の時間・周波数拡散を行う

#### Scenario: リアルタイム編集
- **WHEN** 外部チェーンの設定を変更する
- **THEN** 制御側で準備・検証し、既存Wetグラフ遷移を介して反映する
