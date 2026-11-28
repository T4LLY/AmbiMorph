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

### Requirement: 追加の特殊Texture FX
外部Wet FX SHALL Slow Frequency Drift、Spectral Resonance、Dynamic Swell、Infinite Textureを試験用として提供する。これらは帰還ラインに割り当てられない。既存のグループMix及びShapeの操作対象に含める。

#### Scenario: 緩やかな音色の変化
- **WHEN** Slow Frequency Drift又はSpectral Resonanceを有効にする
- **THEN** 前者は連続位相の低速周波数シフト、後者は指定された倍音の減衰共振を行う

#### Scenario: Dynamic Swell
- **WHEN** Dynamic Swellに持続する信号を入力する
- **THEN** 入力依存の包絡によって立ち上がりを抑え、設定されたRiseに従いゲインを回復する

#### Scenario: Infinite Texture
- **WHEN** Sustainを1にする
- **THEN** 有界な内部遅延と直交混合による継続的な再循環を行い、入力を引き続き受け付ける。これはメインFDNのFreeze又はキャプチャFreezeではない

#### Scenario: リセットと配置
- **WHEN** 追加FXをリセットする又は帰還チェーンに配置する
- **THEN** リセットは準備直後の状態へ戻し、帰還への配置は拒否する

### Requirement: 有限長IRのピッチ維持時間伸縮
IRの非破壊編集 SHALL 既存Varispeedとは別のPitch-preserving stretchを提供する。ライブ入力の全体テンポ変更は要求しない。

#### Scenario: 時間長の変更
- **WHEN** 有効な比率でピッチ維持時間伸縮を実行する
- **THEN** 指定した比率のフレーム数へ変更し、共有チャンネル位置による波形整合と重複合成で局所的なピッチを維持する。厳密な全信号の音高保存を保証しない

#### Scenario: 既存レシピと制限
- **WHEN** 旧Varispeedレシピを読む又は新しい処理が資源制限に達する
- **THEN** 旧処理の挙動を維持し、新規処理も既存オフラインJobのフレーム・作業量制限とキャンセルを尊重する

### Requirement: 質感FXの音響改善候補と計測
Texture処理 SHALL Spectral Mistの周波数方向の再配分でDC/Nyquistを考慮した実数信号のパワーを維持し、時間平滑化と位相復元による実効出力の変化と区別する。粒子処理は準備済みの有限バッファーを使用し、質感拡散・変調の左右差は決定論的に再現可能とする。帰還の安全条件を緩和してはならない。

#### Scenario: スペクトルの拡散
- **WHEN** 狭帯域又は端点のスペクトル成分を拡散する
- **THEN** 時間平滑化前の周波数パワーの総和を維持し、位相復元後の実効音量を保証値として扱わない

#### Scenario: 拡散と粒子の再現
- **WHEN** 対応する外部Texture FXへ同じ左右入力を与える又はリセットする
- **THEN** 拡散・変調の独立状態による左右差を生じさせ、同じ設定と入力に対してリセット後の出力を再現する

#### Scenario: 品質測定
- **WHEN** オフライン品質測定を実行する
- **THEN** GUIと共有する試験設定、入力レベル、サンプルレート、ブロック長及び応答長を明記して、応答エネルギー、帯域別RT60推定、残響密度、相関、モノラル合成、平坦性及びCPU時間を比較する。スペクトルピークは固有モード分布と区別し、時変・非線形応答をLTI IRと混同しない。未実測を合格としない

### Requirement: 外部Texture FXの合成エネルギー改善候補と負荷計測
外部Texture FX SHALL 合成時の意図しないエネルギー損失を抑える試験的な補償と、再現可能な負荷比較を提供する。帰還認証の条件、既存の線形Mix、設定範囲、保存形式を緩和又は変更してはならない。

#### Scenario: 疎タップと粒子の合成
- **WHEN** Multi-Tap Smear又は対象の外部粒子・変調FXを使用する
- **THEN** 前者は衝突を考慮した符号付き疎インパルスのエネルギーを正規化し、後者は準備済みの有界な合成補償を用いる。時間・音程の変更がない同一読み取りの粒子処理は従来の遅延された恒等入力を維持する

#### Scenario: 処理コストの改善
- **WHEN** 疎FIR、Slow Frequency Drift、Spectral Mist又は外部FX変調を処理する
- **THEN** 準備済みバッファーと決定論的な状態を保持し、不要な剰余・重複係数処理・未割当の変調先参照を省略する。左右のSTFTホップ位相を分散しても既存の報告遅延を変えない。変調可能なゼロMixや残響状態は処理を継続する

#### Scenario: 測定の反復
- **WHEN** オフライン品質測定で反復、応答時間又は対象フィルターを指定する
- **THEN** 各試行は独立した初期状態で実行し、全測定ブロックの負荷統計と有限応答のエネルギー整合診断を出力する。診断値を聴感音量、実機負荷又は製品合格として扱わない
