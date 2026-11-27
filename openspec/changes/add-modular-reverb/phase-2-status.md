# Phase 2 — 基本DSP実装・残りの承認ゲート

製品開発版 0.1.1。Phase 1の仕様・全27タスクを維持する。以下は固定構成の実装と試聴用実験設定であり、未承認の製品仕様を確定させない。タスク完了チェックは検証が行われるまで付けない。

## 実装した範囲

- `delay`: 事前確保の循環バッファ、明示的な分布/中心/Spread/Regularity/Size/Seedによる決定論的生成、個別長・ロック・非アクティブライン値保持、共通周期と重複の診断。生成・丸め・Sizeと個別長の優先順位は試験用で、最終承認待ち。サンプルレートが異なる生成済み長は拒否する。
- `diffusion`: Householder、Schroeder All-pass＋Householder、符号付き直交混合と対角遅延を交互に配置するScattering。準備された方式のみ処理する。損失なしの内部状態込みエネルギー収支の回帰テストを追加。All-passは遅延状態のエネルギーを `(1-a²) * sum(state²)` として評価する。
- `decay` / `biquad`: 基準RT60からライン別振幅ゲインを計算し、Bell/Low/High Shelfによる試験的なパラメトリック倍率曲線と固定IIR近似を提供する。実際のf32係数の極安定条件を検査し、二次多項式の全区間評価からL2ゲイン上限を保守的に評価する。必要時は追加減衰し、その補償係数を取得できる。周波数サンプリングだけを安定性証明としない。極端な設定で係数設計が成立しない場合は拒否する。実効RT60の保証ではない。
- 平坦なRT60では、ScatteringとAll-pass内部の追加遅延にも指数減衰を適用する。後期出力は主遅延の読み出しから取得するため、最終主遅延分は出力到達前に減衰されない。平坦RT60の比較テストは出力ラインを一つに限定し、この差を考慮する。周波数依存減衰は主遅延のIIRと内部遅延の基準RT60による近似で、追加遅延の周波数別フィッティングは未実装。
- `spatial`: 共有FDNへの独立ステレオ配分とライン別出力係数、Seedによる試験的な符号配分、各チャンネルL2ノルムの制限、Mid/Side Width。正規化の製品仕様、Pan/Crossfeed/Input Spreadと相関評価は未確定。
- `reflections`: Off/MultiTap/Geometricの共通タップ再生、明示的なMulti-tap生成、矩形室の一次鏡像ソースの試験的生成、初期反射の直接出力とLate Sendの分離。二・三次反射、最終形状・吸音モデル・制御パラメーターの対応は未実装。
- `temporal`: 明示的な遅延タップによる連続入力の励起整形、Attack/Bloomの試験的カーネルと入力側All-pass。最終の時間構造・Texture・Tail Shape、方式別Diffusion/Scatter制御の台帳連携は未実装。
- `modulation`: Sine/Triangle/Sample & Hold/Smooth Random/Random Walk/Envelopeの制御tickソース、Seed、テンポから周波数を設定する基礎。共通ソースバンク、Multi-LFO管理、ホストからの同期、制御レート補間、ターゲット割当と時変安全性は未実装。
- `wet` / `reverb`: Wet側Input Gain/EQ、Pre-delay、初期反射、入力拡散、FDN、Early/Late Gain、Width、出力EQ、独立Dry/WetとOutput Gain。Mix/Output Gainは20ms平滑化。モノDryの左右複製はPhase 1から維持する暫定方式。構造と係数の変更は再prepareを要し、コールバック中には行わない。
- `network`: 全主遅延の読み出し後に書き込む。固定線形の静的減衰と非有限値の検出・循環停止、Denormal抑制の基礎。動的エネルギー異常検出、介入通知と自動復帰、時変安定性、特殊FXは未実装。非有限値検出後のネットワークはresetまで停止する試験動作。

## 試聴・検証専用の設定（承認対象の製品既定値ではない）

`reverb-engine::preview::preview_config` に限定する。Seed 42、中心37ms、対数分布、Spread 0.85、Regularity 0.35。All-pass係数0.65、内部遅延1.1msからラインごと0.37ms増加。Scatteringは2段の純遅延と符号/Householder、二段目は逆順の半分の遅延。初期反射・入力拡散・入力/出力EQ・時間整形は試聴設定ではOff、Early/Late Gainは1。VST3では承認済み8ライン/Matrix/3秒/30% Mixを使い、ホスト公開パラメーターは従来のOutput Gainのみ。DSP APIから別の固定構成で試験可能。GUIは試聴状況表示のみ。

## 未完了・検証

- Cargo/rustfmt/OpenSpec CLIを利用できない作成環境のため、Rustのコンパイル・整形・clippy・実行テスト・OpenSpec厳密検証・DAW疎通は未実施。Cargo.lockは添付されたものを基準にローカル8パッケージの版と既存クレートへの依存辺を更新した。外部依存の版は変更しない。
- 回帰テストは全9方式の損失なし拡散エネルギー収支、平坦RT60の指数減衰の比較、独立Dry、ステレオ伝達、ロック、反射送信、変調源、固定構成での確保/解放検出を含む。音響の合格判定や実効RT60測定の代替ではない。
- `cargo run --locked --release -p reverb-benchmarks` は固定9構成のオフライン平均処理負荷を表示する。基準CPUやブロックP99・遷移時測定ではない。
- 上記の未実装事項と `design.md` のOpen Questionsはそのまま残す。2.1〜2.6、3.2を完了扱いにせず、詳細承認と測定を経て続ける。Phase 3で状態遷移・FX等を実装し、Phase 4で編集UIを実装する計画は変更しない。
