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

### Requirement: ステレオ質感FX
外部Wet FX SHALL Spatial Drift、Cross Diffusion、補助Dual Tank及び局所Temporal Stretch Textureを試験用として提供する。ステレオ専用FXを個別ラインの帰還処理へ配置してはならない。

#### Scenario: 左右の独立入力
- **WHEN** Spatial Drift又はCross Diffusionを有効にして片側に入力する
- **THEN** 設定した結合量に応じて反対側にも信号が現れ、リセットで再現可能な初期状態に戻る

#### Scenario: 補助Dual Tank
- **WHEN** Dual Tank (Auxiliary)を外部チェーンに挿入する
- **THEN** 独立した二つの残響タンクを設定したBalanceで合成し、メインFDNの設定を変更しない

#### Scenario: 連続入力の時間拡散
- **WHEN** Temporal Stretch (Texture)を連続入力に適用する
- **THEN** 準備済みの有限バッファー内で局所的な時間拡散を行い、全体の再生時間やテンポの変更を要求しない

### Requirement: Texture Macroのグループ操作
Effects画面 SHALL 選択中のチェーンに対してCloud、Bloom、Motion、Softness、Mist、Body、Scatter、HaloのグループMix操作を提供する。

#### Scenario: グループMix編集
- **WHEN** ユーザーがグループのノブを変更する
- **THEN** 対象グループに属する有効な既存スロットのMixのみを更新し、他のスロット、Bypass、ルーティングを変更しない

#### Scenario: 対象なし
- **WHEN** 対象グループに有効スロットが存在しない
- **THEN** ノブを無効化し、新しいスロットを自動作成しない

### Requirement: Texture MacroのShape操作
Effects画面 SHALL 既存グループMixとは別に8グループの複数パラメーターShape操作を提供する。

#### Scenario: Shapeの編集
- **WHEN** ユーザーが選択チェーンのShapeを変更する
- **THEN** 対象の有効な既存Textureスロットの対応する複数パラメーターを有効範囲内で更新し、Mix、Bypass、割当、他のスロットを保持する

#### Scenario: 表示と永続化
- **WHEN** Shapeを表示し又はプリセットを復元する
- **THEN** 現在のDSPパラメーターから表示値を算出し、操作なしでパラメーターを変更しない

### Requirement: Texture試聴候補
Preset Browser SHALL 既存候補を保持したまま7つのTexture試聴候補を提供する。候補は製品品質が保証されたFactory Presetとして扱わない。

#### Scenario: 試聴
- **WHEN** ユーザーがTexture候補を試聴する
- **THEN** 既存Full presetの検証・適用・復元経路を使い、Texture FXを外部Wet経路にのみ配置する

### Requirement: メインFDNのDual Tank
Network設定 SHALL 独立した二つのFDNの後期残響を並列合成する任意のモードを提供する。初期反射と外部Wet FXは共有し、既存の補助Dual Tankとは独立する。

#### Scenario: 旧設定
- **WHEN** Dual Tankのない旧設定を読み込む
- **THEN** Single Tankのまま従来の信号経路を維持する

#### Scenario: 二つの残響
- **WHEN** Main Dual Tankを有効にする
- **THEN** Tank BのSeedとSize ratioによる独立した遅延状態を準備し、線形Balanceで二つの後期残響を合成する

#### Scenario: チェーン編集
- **WHEN** Main Dual Tankで帰還チェーンを変更する
- **THEN** 両タンクの独立したFX状態を制御側で準備し、全Wetグラフ遷移で適用する

#### Scenario: Freeze
- **WHEN** Main Dual TankでFreezeを操作する
- **THEN** 両タンクの適合性を先に検証し、両方への適用又は両方の拒否とする

#### Scenario: 不正なTank B設定
- **WHEN** Balance、Size ratio又は生成遅延長が許容範囲外である
- **THEN** 設定を拒否し、稼働中のグラフを置換しない
