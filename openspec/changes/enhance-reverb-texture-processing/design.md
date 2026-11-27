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
Spatial Drift、Temporal Stretch（独立した時間伸縮）、Dual Tank、Cross Diffusion、その他特殊FX、Texture Macro、本格的なステレオ変調相関の制御、ベンチマーク・DAW音質確認は後続。試験FXの音質・CPU負荷・ゲイン評価の実測を完了扱いにしない。
