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
