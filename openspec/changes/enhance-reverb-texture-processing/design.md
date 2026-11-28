## Signal path
Pre FX → 既存WetPath → Post FX。Parallel FXはPre前のステレオ入力を独立処理し、チェーンMixをリターン量としてPost後へ加算する。最外周Dry/Wetは変更しない。空またはBypassされたParallelチェーンは無音とする。
帰還FXは従来の個別ライン契約と補償を維持する。Texture及び既存高負荷FXを帰還ラインへ割り当てる設定は拒否する。外部FXは帰還補償を行わず、非有限出力を除去する。各経路・各チャンネルは独立の準備済み状態を持つ。

## Algorithms (trial)
Cloud Diffuser: 複数AllPass、Bloom: 符号付きraised-sine疎FIR、Organic: 異なる周期の時変ディレイ、Dark Velvet: 疎FIR＋ローパス、Multi-Tap Smear: 減衰タップ、Multiband: 相補2帯域＋異なる拡散、Granular Cloud: 連続リング＋Hannグレイン、Harmonic Halo: 複数detuneグレイン、Reverse Cloud: 逆方向グレイン、Spectral Mist: 50% overlapの正弦窓STFTと振幅平滑化・持続、Soft Body: 低域ソフト飽和、Transient Softener: アタック依存ローパス混合。
数値範囲と初期値は試験値。Spectralとグレインの遅延はWet内の効果時間として扱い、Dryの遅延補償は変更しない。FFT/グレイン処理の負荷と音質は要実測。

## Safety and lifecycle
制御側でのみメモリ確保・検証し、音声側では準備済み状態のみ処理する。外部FXを含む構造・値変更は既存Wetグラフ遷移を使う。未割当／Bypass FXは音声側で実行しない。試作段階では外部FXのゲイン上限は未認証とする。
遅いModDelayは隣接読み取り位置の下限m>0.7を使い、線形補間の列和を3−2mで上界評価する。高速・非単調条件では既存の保守的な上界にフォールバックする。

## Deferred
メインFDN自体のDual Tank化、独立した全体時間伸縮、複数DSPパラメーターを横断するMacro、その他特殊FX、本格的なステレオ変調相関の制御、ベンチマーク・DAW音質確認は後続。試験FXの音質・CPU負荷・ゲイン評価の実測を完了扱いにしない。

## Stereo texture follow-up (v0.1.8)
外部FXにステレオ準備契約を追加する。従来のモノラルFXは独立2インスタンス、Spatial Driftは低速の直交回転、Cross Diffusionは4段の左右非対称AllPassと直交交差行列、補助Dual Tankは独立した4ラインFDN二基の並列合成とする。補助TankはメインFDNのFreeze、ライン割当や測定状態とは独立する。補助Tankのメモリ表示は主遅延バッファーとインライン状態に基づく概算。全て外部FX専用。
Temporal Stretch (Texture)は有界リングバッファーと位相をずらしたHann窓付き遅延ボイスによる局所的な時間拡散（1～4倍の時間幅係数）であり、全体の再生時間やテンポを変える処理ではない。試験範囲はUI・prepareで一致させる。
Texture Macroは選択チェーンの既存の有効スロットを対象とし、各グループの平均Mixを表示し、ユーザー操作時のみ対象Mixを同じ値に設定する。スロットを追加・有効化しない。独立した永続化フィールドを追加せず、既存の履歴・保存・自動適用を使用する。

## Texture Shape and audition candidates (v0.1.9)
既存のグループMixとは別にShapeを追加する。対象は選択チェーン内の有効な既存Textureスロットのみ。各対象パラメーターをprepareと同じ範囲で0～1へ正規化し、その平均を表示する。操作時のみ対象を同じ正規化値へ設定し、整数は四捨五入、Dark Velvet/Soft BodyのColorは逆方向にする。各FXの二つのパラメーターを連動させ、FFTサイズ、ボイス数、段数、Mix、Bypass、割当は保持する。独立した永続化フィールドや音声スレッド上の更新を追加しない。試作マッピングであり、音響的な最適値は試聴で調整する。
既存15候補の名称・順序・内容を維持し、7つのTexture試聴候補を追加する。Full candidateとして既存試聴・復元・保存機能を使う。Pre/Postを割り当て、一部は低いParallelリターンを追加する。帰還へは割り当てない。初期設定や既存プリセットは変更しない。Lingering MistはFreezeを意味しない。
メインFDNのDual Tank化、全体時間伸縮、残りの特殊FX、実測は引き続き後続とする。

## Main Dual Tank (v0.1.10)
既存メインFDN Aと独立したFDN Bを、同じ入力拡散の後に並列配置する。初期反射、Pre/Post/Parallel FX、入出力EQ、Dry/Wetは共有し、late出力のみ線形Balance (A: 1-b, B: b) で合成する。タンク間帰還は行わない。両タンクはBalanceの端点でも処理する。Bは独立Seed (試験初期値137) とSize ratio (0.5～2.0、初期値1.4) により遅延長を生成する。Aの手動長・LockはBには適用せず、生成したBの長さが1～1000msを外れる設定は拒否する。ライン数・拡散方式・Decay・Spatial・帰還チェーン定義は共有し、DSP状態は独立にprepareする。旧設定はBなしとし、既存候補は変更しない。
GUIのNetworkに切替・Seed・Size・Balance (初期値0.5)・Bの遅延一覧を追加する。ライン編集はAのみ。Dual時のチェーン変更も全Wetグラフの準備・既存遷移で両タンクへ適用し、片側だけの更新は拒否する。Balanceも現段階ではグラフ変更として扱うため、残響を再構築する。Freezeは両タンクの可否を事前検証してから適用し、グラフ遷移中は保留する。故障と補償は両タンクを評価し、FXメモリは遷移中の旧グラフも含む。既存の補助Dual Tankは変更しない。CPU負荷・音質は要実測。

## Special textures and finite-source stretch (v0.1.11)
Slow Frequency Driftは固定128サンプル半長のHilbert FIRと低速正弦波で連続的に変化する周波数シフト（Depth 0～5Hz、Rate 0.02～2Hz）。Spectral Resonanceは55～880Hzの基本周波数と1～16倍音の複素共振器、Decay 0.05～4秒、Amount 0～1。Dynamic Swellはピークと遅い包絡の比による入力ゲイン整形（Rise/Release 20～2000ms、Amount 0～1）で、残響を生成するBloomとは別の処理。Infinite Textureは四つの固定遅延（Size 20～250ms）、直交Hadamard帰還、Sustain 0～1、Injection 0.05～1、連続ソフト制限を用いる。Sustain 1では小信号が再循環し続けるが、入力の加算と制限器で内容は変化する。キャプチャFreezeやメインFDNのFreezeと独立し、グラフ変更・リセットで初期状態に戻る。すべて外部FX専用で既存Macroへ割り当てる。パラメーター範囲と初期値は試験値で、既存設定や候補を変更しない。
有限長IRの独立時間伸縮は、既存Stretch（Varispeed）を維持し、別のPitchPreservingStretch編集として追加する。0.25～4倍の長さと10～100msの窓長を指定し、前後の窓を固定したWSOLA系の局所相関探索・重複合成を行う。チャンネル間の位置は共有し、入力長に応じて窓を短縮する。短すぎる素材は拒否、比率1は恒等。既存Jobの資源制限・キャンセル・非破壊処理・レシピ版を使用する。既存Varispeedの意味やアルゴリズムを変更しない。連続ライブ入出力のサンプル数は固定なので、無限に続く全体の非等速時間伸縮は実装しない。局所Temporal Stretchは従来通り。音質、CPU負荷、ピッチ維持精度は要実測。

## Phase 11: measurement-driven trial corrections (v0.1.17)
Multi-Tap Smearを符号付き減衰疎FIRへ変更し、量子化後のインパルスエネルギーを正規化する。Organic・粒子・局所Stretchは読み取り分散に応じて既存の平均合成を最大2倍まで試験補償する。同一読み取りは従来の遅延恒等を維持する。7 Texture試聴候補のみCloud/Cross Mixと入力ゲインを調整する。試験値を聴感上の音量一致・任意入力のエネルギー上限とみなさない。左右Spectral Mistの解析位相をずらし、リング/FFT/反対称Hilbert FIR及び未割当の変調参照を改善する。詳細と未達は `../add-modular-reverb/phase-11-status.md` を参照。既存保存データの書換え、帰還認証の緩和、遅延報告の変更、動的品質低下は行わない。

v0.1.18では粒子のCatmull–Rom補間値を参照4サンプルの最小値・最大値に制限し、立ち上がりや急変時のオーバーシュートを抑える。最大2倍の合成補償と既存の振幅上限テストを維持する。任意入力に対するL2帰還認証は追加しない。
