# AmbiMorph — DSP Architecture and Design

## Context

音楽的な残響の生成を目的とする新規の軽量セミモジュラー型DSP。既製品固有の名前・プリセット・コードを設計要件としない。アルゴリズムは一般的な数学・DSPの定義に基づく。

### 確定事項と提案の境界

個別承認済み: 用途（軽量・アンビエント・民族楽器）、セミモジュラー、任意ライン割当、3拡散方式、4/8/16ライン、軽量FXと選択的高負荷FX、パラメトリックRT60、静的補償＋動的保護、差分遷移、手動品質＋監視、2 Freeze、3初期反射方式、手続き的ディレイ＋個別編集、共有FDN＋個別空間配分。用途は前提であり、個別方式の承認は13件。

2026-11-25 追加承認済み: 以下の技術基盤。最初の13項目は変更しない。

| 項目 | 確定内容 |
|---|---|
| 言語・ツールチェーン | Rust Stable |
| 初期プラグイン形式・OS | VST3のみ、Windows x64 |
| ホスト接続 | nice-plug |
| GUI基盤 | egui + nice-plug-egui |
| DSP | CPU、Float32、GPU不使用 |
| 最適化 | `std::arch` による実行時SIMD選択とScalarフォールバック |
| サンプルレート | 44.1～192 kHz |
| バス | Mono-to-Stereo / Stereo-to-Stereo |
| Workspace | 9節の8クレート構成 |
| プリセット形式 | JSON |
| 製品ライセンス | MIT（依存ライブラリの個別ライセンスは別途遵守） |
| 依存管理 | `Cargo.lock` をリポジトリに含め、依存解決を固定 |
| 初期製品バージョン | `0.1.0` |
| 境界 | DSPとホスト接続を完全分離 |

この承認は基盤の選定であり、依存ライブラリの具体的な版、Windowsでのビルド・DAW互換性、全依存のライセンス適合を検証済みとするものではない。

Phase 1開始指示を受け、直前の追加推奨案を採用対象として記録する。具体的な範囲・既定値・上限・制御方針と暫定品質目標は `phase-1-decisions.md` を参照する。承認済みの内容に限って基盤を構築し、未確定のアルゴリズム・安全条件・合格閾値を決めずに該当機能の実装を進めない。既存specsのSHALL要件は削除・緩和しない。

## Goals / Non-Goals

- Goals: 滑らかさ、自然な立ち上がり、周波数別減衰、長い残響、低い定常CPU負荷、独立モジュール、リアルタイム安全性、再現性。
- Non-goals: 基本DSPでのFFT/畳み込み、外部IR必須、GPU必須、音質の無断自動変更、外部任意コードのループ内ロード、商用製品固有の複製。

## Decisions

### 1. Signal flow

```text
Input -> Input gain/EQ -> Pre-delay -> Early reflection taps -> Early out
                            |                  |
                            |                  +-- Late send --+
                            +-------------------------------+  |
                                                            v  v
                                                   Input diffusion
                                                            |
                                                    Spatial injection
                                                            |
                               +--------------------------> (+)
                               |                            |
                               |                        Main delays
                               |                            +----> Late out
                               |                            |
                               |                     Per-line FX chains
                               |                            |
                               |                     Static compensation
                               |                            |
                               |                     Spectral decay
                               |                            |
                               |                     Selected diffusion
                               |                            |
                               +----- Dynamic protection <-+
Early out + Spatial output(Late out) -> Wet width/EQ/gain -> Dry/Wet -> Output gain
Input --------------------------------------------------------^
```

Freezeは入力注入と循環減衰・特殊処理を横断する制御。変調は許可されたパラメーターに作用する。Dryのチャンネル変換・ゲイン仕様は別に定義し、Wetフィルターを通さない。

線形・時不変の基本形は `d_i[n]=v_i[n-m_i]`, `v[n]=B x[n]+R(z) G(z) E(z) d[n]`, `y_wet[n]=C d[n]+y_early[n]` と表現できる。BはN×2、Cは2×N、Eはラインごとの特殊FX、Gは静的補償と減衰、Rは拡散。時変・非線形の場合は伝達関数ではなく状態を持つ処理作用素として扱う。全ラインを読み出してから同時刻の戻り値を書き込む。主遅延は常に正とし代数ループを禁止する。内部保護は循環の戻りに適用する。

### 2. Delay network and diffusion

- 全3方式×3ライン数を同じDSPホストで実装する。方式別に基本遅延・チェーン・保護を重複させない。
- Matrix: 正規化されたHouseholder `H = I - 2 uu^T/(u^Tu)`。uを全1とする場合は総和と各要素の差でO(N)。符号配置・遅延分布を評価し、少ないラインでの周期性を測定する。
- All-pass: 固定係数の安定なSchroeder all-pass `A(z)=(z^-m-a)/(1-a z^-m)`、`|a|<1` と直交混合を用いる。Nested構造は内部状態・安定性・減衰への影響を検証する。
- Scattering: 正規直交行列と対角純遅延行列を交互に合成する `R(z)=Q_K D_K(z)...Q_1 D_1(z)Q_0`。固定構造では `R(e^jw)^H R(e^jw)=I`。Hadamard/Householder、Givens回転、Velvet Feedback Matrixの設計を候補とする。Velvetの疎なタップを任意に足しただけでは損失なしとみなさない。
- 周波数別結合はエネルギー収支と安定性を確認した構成だけを候補とする。周波数依存の混合を単純な独立EQの組合せで無条件に直交と扱わない。
- Seed、生成バージョン、サンプルレート、分布、サイズ、個別値、ロックを保存。自動生成では遅延の共通周期やモード分布を評価する。互いに素な整数長は候補であって音質保証ではない。
- 手動では意図的な周期性を許すが安全範囲は守る。主遅延1～1000 ms、ライン数減少時の設定退避・復元を採用。量子化、サイズ倍率と個別長の優先順位及び復元の詳細は承認事項とする。

### 3. Spectral decay

目標RT60曲線を基準Decayとパラメトリックな倍率で構築する。基準線形・単一遅延の振幅ゲインは `g_i(f)=10^(-3 * d_i / T60(f))`（d_iは秒）。異なる長さのラインに同一の減衰係数を適用しない。

- IIRシェルフ/ベルを基本候補とし、ターゲット曲線への近似設計を制御側で実行。周波数グリッドのフィッティングと安定性確認を行う。グリッドだけで全周波数の最大ゲインを保証しない。
- FFDNの追加純遅延には減衰を対応させる。共通の指数減衰なら、全ての純遅延の長さに応じた減衰を散乱構造の遅延段にも適用する等価設計を候補とする。周波数依存、All-pass内部帰還、時変、非線形FXでは近似・測定が必要。
- 目標と実効RT60は区別する。特殊FXや動的保護中のRT60を一律に保証しない。補償が目標曲線を変える場合は理由を表示する。
- 係数更新時は安定領域を維持した補間・切替を使用する。任意のIIR係数線形補間を一般に安全とみなさない。

### 4. Feedback effects and chains

固定ネットワークにチェーン処理の差込口を設ける。チェーンは順序付きの定義、各ラインの実行状態は独立。安定IDで関連付け、同一設定の共有とDSP状態の共有を混同しない。追加/削除/並べ替え/複製/Bypass/Dry-Wetを提供する。Bypass後は遷移完了時に不要演算を停止する。

モジュール契約: prepare/reset/process、パラメーター型とID、対応範囲、サンプルレート、必要メモリ、内部遅延・報告対象遅延、最大増幅の保守的評価又は安全条件、Freeze互換性、変調可否、状態移行可否。処理開始前に構成を検証し、未検証の組合せを無制限に実行しない。チェーンとモジュールのDry/Wet混合も増幅評価対象。

| 軽量モジュール | パラメーター候補 |
|---|---|
| All-pass | Delay, Coefficient |
| Nested All-pass | Depth, Delay, Coefficient |
| Dispersion | Amount, Frequency, Stages |
| Velvet Diffusion | Density, Length, Seed |
| Low-pass / High-pass | Frequency, Slope |
| Low Shelf / High Shelf | Frequency, Gain |
| Bell / Notch | Frequency, Gain（Bell）, Q |
| Resonator | Frequency, Resonance, Decay |
| Formant | Frequency, Morph, Intensity |
| Phaser | Rate, Depth, Stages |
| Delay Modulation | Rate, Depth, Phase |
| Frequency Shift | Shift Hz, Direction |
| Ring Modulation | Frequency, Amount |
| Saturation | Drive, Curve, Mix |
| Envelope Gate | Threshold, Attack, Release |

| 選択的高負荷モジュール | 機能 |
|---|---|
| Pitch Shift | 音程移動 |
| Granular | 粒子状時間拡散 |
| Reverse | 因果的なバッファ逆再生 |
| Spectral Shift | 周波数領域加工 |
| Spectral Blur | 周波数方向拡散 |
| Harmonic Resonance | 音程・倍音への共鳴 |

基本拡散が全体を担当し、追加All-pass等は特殊FXとして別扱い。高負荷モジュールは選択時だけ処理する。FFT実装は必要なモジュール内に隔離する。CPU負荷の分類は仮評価であり実測して更新する。

### 5. Stability and Freeze

- 固定線形構成の十分条件として、安定な部分系の直列・並列結合を含めたループ作用素の誘導L2ゲインが1未満となることを確認する。損失なし拡散と対角減衰・FXの保守的なゲイン上界を利用する。単なるサンプルピーク又は有限の測定点での上限確認だけでは証明にならない。
- 時変、非線形、分数遅延補間、遷移、モジュール混合は独自の保守的条件を必要とする。条件が得られない場合は安全範囲へ制限するか拒否する。動的保護のみを安定性保証としない。
- 静的補償は設定変更時に計算し、通常時の常時圧縮を避ける。動的保護は循環状態のエネルギー増加・非有限値を検出し、有界な減衰・復帰を行い介入を通知する。入力レベルを考慮し、正常な入力の増加を発振と混同しない。
- Static Freeze: 新規入力遮断を基本とし、損失なしの許可された固定構成へ連続遷移する。損失や増幅のあるFXを無条件に循環させない。既存設定は保存し解除時に復元する。
- Dynamic Freeze: 許可FX・変調の継続と専用エネルギー管理。目標エネルギーはFreeze開始時等の状態から決める候補とし、無音の無制限増幅は禁止。Evolution、Input Blend、Leakage、Transitionの有効範囲と意味は承認事項。
- Freezeは通常の厳密な収縮条件とは別の有界エネルギー条件を持つ。無限持続を全FX・全設定で保証しない。互換性のないモジュールの扱いは実装前に決定する。

### 6. Early reflections, spatial and temporal shaping

Multi-tapの手続き的生成とGeometricの仮想反射を同じタップ表に変換。幾何計算は制御側で行い、リアルタイムでレイトレーシングしない。タップには時刻、左右の経路ゲイン、吸音特性等を含める候補。Level、Size、Density、Spread、Width、Absorption、Seed、Late Send。Offで処理を省略する。最大反射次数3、最大タップ数128を採用。幾何形状と吸音モデルは承認事項。

空間は共有FDNを用い、BとCを個別編集可能にする。Width、Input Spread、Crossfeed、Spatial Seed、Input Pan、Output Pan、Output Polarity、相関制御候補。入力・出力ベクトルの正規化を定義し、モノラル合成のキャンセルを測定する。実際の相関は入力やネットワークにも依存するため目標値の完全一致を保証しない。

Attack/Bloom/Tail Shapeは残響構造自体の応答を設計する。Immediate/Smooth/Bloom/Reverse-likeの方向性は候補。単発の外部包絡だけで継続入力時の残響を切断しない。群結合・多段拡散などで実現し、目標時間応答を測定する。非指数減衰・Reverse-likeを基本ネットワークでどの範囲まで実現するかは検証後承認する。

### 7. Modulation

Sine、Triangle、Sample & Hold、Smooth Random、Random Walk、Envelope Follower、Multi-LFO、Host Sync。共通ソースから複数ターゲットへ有界な深さで接続。低速制御レート＋補間を基本とし、必要な分数遅延等はサンプル単位で処理。直交回転は直交性を保持するパラメーター化を利用。分数遅延の補間誤差や時間変調によるエネルギー変化を評価する。未使用ソースの演算を省略。ホスト停止・テンポ不明・Seedの再現条件は仕様レビュー対象。

v0.1.15の試聴候補は帰還外に限定した共通変調、実装済みのステレオFXパラメーター、ホストMaster Depth、Modulationプリセットを接続する。候補の数値、テンポフォールバック、位置指定、未承認事項は `phase-9-status.md` に記録し、製品仕様の承認・計測の完了とは区別する。

v0.1.16の音響改善候補、測定手順及び未解決の承認事項は `phase-10-status.md` に記録する。測定値・製品合格を未実測のまま確定しない。

### 8. State transitions and realtime architecture

| 変更 | 遷移 |
|---|---|
| 連続値 | 平滑化 |
| フィルター | 安定な係数変更又は局所切替 |
| チェーン追加/削除/順序/割当 | 対象ラインに限定した再構築・クロスフェード |
| ディレイ時間 | 分数補間又は読出し位置切替 |
| 本数/拡散方式 | 全体遷移 |
| プリセット | 差分による上記組合せ |

互換状態を維持。旧エンジンは1つまで。連続要求は最新優先、通常平滑化20 ms、局所遷移50 msを基本とする。状態引継ぎ可否、長い旧残響をどこで打ち切るかは承認する。ループ内部のクロスフェードではゲイン和が増える方式を無条件に使わない。処理の安全条件を新旧・中間状態で確認する。全体の出力クロスフェードと内部のループクロスフェードを区別する。

制御/ワーカースレッドで構築・検証し、不変設定と準備済み状態を非ブロッキングで渡す。音声スレッドではメモリ確保・解放、ロック、ファイルI/O、描画、グラフ構築・破棄を禁止。所有権の回収も音声スレッド外にする。固定容量のキューが満杯の場合の詳細（最新要求の保持・再試行・状態回収）を該当機能実装前に承認する。ホストのパラメーターイベントのタイミングを保ち、構造変更が即時適用できない場合は保留状態を表示する。

### 9. Workspace boundaries (承認済みRust構成)

- `reverb-core`: 基本音声、delay、diffusion/{matrix,allpass,scattering}、feedback、decay、reflections、spatial、modulation、freeze、stability。FX実装やGUIへの依存を持たない。
- `reverb-effects`: 共通モジュール契約を利用する軽量・高負荷FX。diffusion、dispersion、filters、resonance、modulation、nonlinear、granular、spectral。
- `reverb-parameters`: 安定ID、値型、範囲、スキーマ、ホスト変換用の非ホスト固有定義。
- `reverb-engine`: graph、transitions、chains、processing、profiling。coreとeffectsを接続し、状態構築と音声処理を分離。
- `reverb-presets`: 保存・移行・部分復元。状態の直列化を音声スレッドに持ち込まない。
- `reverb-gui`: 編集・描画・計測表示。音声状態を直接可変参照しない。
- `reverb-plugin`: VST3境界、ホストイベント、状態、バス、レイテンシ報告。
- `reverb-benchmarks`: オフラインIR、ベンチマーク、比較検証。

依存方向は外側から内側へ。`reverb-plugin` はnice-plugによるホスト接続とGUIの接続を担当し、`reverb-gui` はeguiによる描画・操作を担当する。nice-plug-eguiによるホスト埋め込みは外側の接続部分に限定する。`reverb-core`、`reverb-effects`、`reverb-engine`、`reverb-parameters`、`reverb-presets` はnice-plug、VST3 API、GUIフレームワークに依存しない。`reverb-benchmarks` はホスト・GUIなしでDSPを検証できる構成とする。モジュール契約の配置は循環依存を作らないよう決定する。600 LOC超のファイルは責務集中を点検し、必要な場合は実装追加前に分離。単に行数を減らすための分割は行わない。

### 10. Initial parameter ranges (Phase 1採用範囲・詳細はphase-1-decisions.md)

| 項目 | 範囲案 |
|---|---|
| Pre-delay | 0–500 ms |
| Decay | 0.1–120 s + Freeze |
| Size | 0.1–10× |
| Main Delay Length | 1–1000 ms |
| Attack | 0–2000 ms |
| Diffusion / Scatter / Bloom / Texture | 0–100% |
| Width | 0–200% |
| Decay Ratio | 0.01–10× |
| Spectral Decay points | 最大8 |
| EQ Frequency | 20 Hz–20 kHz、Nyquist未満 |
| Q | 0.1–20 |
| Modulation Rate | 0.001–20 Hz |
| Modulation Depth | 0–20 ms |
| Dry/Wet | 0–100% |
| Input/Output Gain | −60–+12 dB |
| Chain count / modules per chain | 最大16 / 最大16 |
| Sample rate（承認済み） | 44.1–192 kHz |

Decay Ratio合成後の通常RT60上限は120秒。変調後の遅延長や周波数も安全範囲内にする。範囲・既定値・単位・刻み・オートメーション可否・相互作用をパラメーター台帳に定義する。最小RT60、Sizeと個別長の適用順序、バッファ最大容量は要承認。数値を実測せず性能保証に使用しない。

### 11. Host, GUI and presets

Windows x64向けVST3のみを初期対象とし、他OSへの移植性を維持。nice-plugを使用する。Float32、CPUのみ、`std::arch` による実行時CPU機能検出に基づきScalarと利用可能なSIMDを切替。基本の追加報告レイテンシは0。遅延線・Pre-delay・残響の意図的な時間は報告対象遅延と区別する。高負荷FXのバッファリングがフィードバック内だけにある場合も信号経路全体を評価し、実際に補償が必要な追加遅延のみ報告する。単純に全内部遅延を合算しない。Dry/Wet整合、ホスト通知、状態復元、バス、バイパスとtail報告を検証する。

GUI基盤はegui + nice-plug-eguiとする。以下の7画面構成を採用する。Main（Spectral Decay曲線と基本操作）、Network（遅延・拡散・空間）、Effects（チェーンと割当）、Modulation、Performance、Presets、Settings。GUIはDSPと独立し、閉じた時に描画・不要な詳細計測を停止。

Full/Network/FX Chain/Module/Decay/Spatial/Modulationのプリセット。保存形式はJSONとし、保存単位とUndo/Redo、A/B比較、部分読込、旧版移行は採用対象。詳細は今後確定する。スキーマ版、安定ID、生成バージョン、Seed、手動編集、ロック、割当、設定を保存。Undo/Redo、A/B比較、部分読込、旧版移行。不明ID・未知スキーマ・範囲外値・破損データを検証する。保存は設定であり実行中の残響波形の保存は未承認。

標準プリセット案（15）: Smooth Space、Ethnic Warm、Wooden Temple、Sacred Cave、Breath Space、Percussion Air、Organic Bloom、Floating Mist、Liquid Space、Harmonic Field、Infinite Cloud、Spectral Drift、Dark Chamber、Crystal Air、Abstract Space。音響特性と実測・試聴に基づき作成する。既製品のプリセットを流用しない。

### 12. Performance and acceptance

負荷率 = オーディオブロック処理時間 / (ブロックサンプル数 / サンプルレート)。OS全体のCPU使用率と区別する。平均、最大、P99、DSPメモリ、アクティブモジュール、遷移時負荷を記録する。通常はブロック単位、詳細モジュール計測はオプトイン。未使用演算の省略、事前確保、循環バッファ、係数事前計算、SIMD、Denormal対策、状態が十分に消失している場合の休止。Freeze、Pre-delay、遷移中の残響を誤って休止しない。

検証マトリクス案: 44.1/48/96/192 kHz、32/64/128/256/512/1024サンプル、全9基本構成、Mono/Stereo、Scalar/SIMD、特殊FX単体・代表組合せ・最大構成、構造遷移、Freeze。CPU機種、OS、ビルド、負荷、ウォームアップ、測定時間を記録する。RT60は帯域フィルターとSchroeder積分の減衰曲線から測定し、評価区間・ノイズ床・外挿有無を記録。120秒等の長い設定では十分な測定長を確保。時変・非線形構成は入力レベルとSeed/位相を変えた複数試験を行う。

必須評価: IR、RT60精度、Echo Density、Spectral Flatness、Modal Distribution、Stereo Correlation、Mono Compatibility、Energy Conservation、Feedback Stability、Freeze Stability、Transition Continuity、Parameter Automation、Deterministic Generation、Preset Compatibility、Realtime Safety、CPU/Memory Benchmark、Long-run Test、Plugin Validation。民族楽器とアンビエントの試聴は音量を揃え、アタック保持、濁り、金属感、滑らかさ、定位、音程感を評価する。

## Risks / Trade-offs

- 任意FXと高密度残響はCPU・安定性と競合する。安全条件のない設定は拒否し、音質変更が必要なら通知する。
- 長時間RT60ではわずかなゲイン誤差が大きな差となる。追加遅延とFXを含めて測定する。
- Freeze・時変処理には通常の固定線形の安定性論を直接適用できない。
- 遷移時のCPU負荷は定常時と別に測定する。旧エンジン無制限保持を禁止する。
- モジュール最大数と全ライン割当が最大負荷を決める。数値上限だけで軽量性を保証しない。
- 製品はMITとするが、採用する具体的な依存版と推移的依存のライセンス・配布条件を確認する。Windows x64でのビルド、DAW互換性、リアルタイム安全性は未検証。問題があれば無断で基盤を変更せず協議する。

## Migration Plan

既存AmbiMorph GitリポジトリとOpenSpecを確認済み（基準コミット `73543fa`）。新規DSP実装を想定し、既存仕様を勝手に上書きしない。初期製品バージョンは `0.1.0` とし、実装時にWorkspaceと製品メタデータへ反映する。Phase 1基盤で製品コードの初期版を0.1.0として実装する。タグは検証後に作成する。仕様の承認・実装・検証後にOpenSpecをアーカイブする。

## Open Questions / Approval Gate

採用済み事項は `phase-1-decisions.md` を正とし、以下に含まれる未決の詳細だけを該当機能の実装前にユーザーと合意する。未決の値は推測で固定しない。

- 残る未承認の詳細とspecsとの整合。採用する具体的な依存版、推移的依存のライセンス・配布条件の検証、Windowsビルド・DAW互換性・リアルタイム安全性の確認。
- 全パラメーターの既定値・上限・組合せ、FXカタログと各モジュールの安全範囲・Freeze互換性、承認済み最大チェーン長・総インスタンス数の資源評価。
- 基準CPU、定常・遷移時の処理予算とメモリ予算、RT60許容誤差、残響密度・相関・音響評価基準、Freeze保持時間・エネルギー誤差、連続性許容値、長時間試験条件。
- 遷移時間、連続変更のキュー方針、ライン削減時の割当退避/復元、旧残響打切り、休止条件、異常検出閾値と復帰方針。
- 時間構造の実現方式と範囲、幾何反射の形状/タップ数、空間配分正規化、変調タイミング、Freeze時の非対応モジュールと入力混合、ホストのレイテンシ・バイパス・tail契約。

2026-11-25の明示的な実装開始指示により、採用範囲のPhase 1基盤を実装する。未決の詳細は該当機能の実装前に合意し、検証値や実測がないタスクを完了扱いにしない。

## Phase 11: Texture gain and processing cost
v0.1.17の測定に基づく音響補償候補、負荷改善、反復計測手順と未達項目は `phase-11-status.md` に記録する。帰還・Freeze・線形Mix・保存契約を維持する。実測を伴わない製品合格・負荷改善の断定は行わない。
