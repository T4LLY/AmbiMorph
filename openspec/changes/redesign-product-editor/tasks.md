# Product editor redesign tasks

## 1. 仕様と基盤
- [x] 1.1 提案書とdesign.md 14章の採用項目を確認し、未承認項目（IR製品範囲・資源制限、Stretch/Morph/保存方針、HybridのFreeze/PDC、追加変調ターゲット）を操作不可として扱う。
- [x] 1.2 `reverb-gui` を editor / theme / widgets / pages / controllers に分離し、`wav_picker.rs` の機能とテストを `controllers/file_dialog.rs` へ移す。
- [x] 1.3 暗色テーマ、共通レイアウト（ヘッダー、マクロ、9タブ、状態バー）、可変サイズとGUIスケールを実装する。

## 2. 設定同期
- [x] 2.1 Apply settingsを廃止し、Continuous/Structural分類、ジェスチャー終了と静止時間による自動適用を実装する。
- [x] 2.2 GUIスレッド外の検証ワーカーと世代管理、失敗時のdraft保持とエラー表示を実装する。
- [x] 2.3 ホスト優先の競合処理、自身のcommitの識別、通知を実装する。
- [x] 2.4 操作単位の履歴、ヘッダーのUndo/Redo/A/B、キーボードショートカットを実装する。
- [x] 2.5 ParamSetterによるOutput Gain/Bypassのジェスチャー同期と、Telemetryのホスト情報（最大ブロック長、バス）を実装する。

## 3. 共通ウィジェット
- [x] 3.1 Knob、ParameterField、SpatialPad、DelayLineGraph、RoutingDiagram、LoadHistory、StatusBarと共通操作規則を実装する。
- [x] 3.2 DecayCurve（直接編集）とWaveformEditor（ズーム、スクロール、Trim/Fadeハンドル）を実装する。

## 4. 画面
- [x] 4.1 Main: Spectral Decay直接編集と選択点パネル、Early Reflections、Late send、Wet input、Freeze状態。
- [x] 4.2 Network: ラインバー、インスペクター、複数選択、空間配分、Lock/Auto、再生成。
- [x] 4.3 Effects: チェーン管理、ドラッグ並べ替え、検索・カテゴリー付き追加、型別パラメーター、割当表。
- [x] 4.4 IR: A/B/Morphビュー、読込・ドロップ、レシピ編集、生成（Procedural/Room/FDNレンダリング）、分析、Morph、資源制限、Advanced JSON。
- [x] 4.5 Hybrid: 6ルート略図、未統合状態、Freeze/PDC表示。
- [x] 4.6 Presets: ファイルライブラリ、カテゴリー、検索、お気に入り、保存/上書き確認、Import/Export/削除、試聴、部分適用の事前表示。`Preset::scope()` を追加する。
- [x] 4.7 Modulation/Performance/Settingsの整理と負荷履歴。

## 5. 検証
- [x] 5.1 同期・履歴・座標変換・プリセットライブラリ・パス復号の単体テストと、全9ページのheadless描画テストを追加する。
- [x] 5.2 `scripts/check.ps1` に本Changeのstrict検証を追加し、fmt、clippy、build、test、DSP-only、Hybrid-DSP、OpenSpec strictを実行して結果を記録する。
- [ ] 5.3 VST3をビルドし、DAWでGUI開閉、リサイズ、高DPI、オートメーション競合、準備中の連続編集、Freeze、Undo/Redo/A/B、プリセット、IRプレビューを確認する（実機確認が必要）。
- [x] 5.4 既存Changeのタスクを完了扱いにしていないことを確認し、状態文書に未達項目を記録する。

## 12. GUI・プリセット最終整備候補
- [x] 12.1 入出力メーター、共有変調値、音声遷移状態を接続する。
- [x] 12.2 独立Wet応答の帯域RT60・エネルギー測定、旧測定の識別、個別FXの独立負荷測定を追加する。
- [x] 12.3 IR A/B部分プリセットと明示復元を追加し、既存プリセット読み込みと埋め込み選択を維持する。
- [ ] 12.4 標準プリセットの音響試聴・調整と正式承認、DAW上のGUI/負荷確認、全CI・OpenSpec検証を実施する。


## Convolution操作統合
- [x] C.1 IR/Hybridタブの統合、自動読込・検証経由の自動適用と既存手動適用を実装する。
- [x] C.2 暫定の有限資源プロファイル、チャンネル候補、ゲイン/バランス、IRライブラリ、ピーク正規化を実装する。
- [x] C.3 同一レシピの継続レンダー・失敗時の保持、外部状態復元の回帰テストを追加する。
- [ ] C.4 CI・実DAWのロード/編集/保存復元、長いIRのCPU/メモリ検証を行う。
- [ ] C.5 真の連続A/B Morph・共通変調、IRサムネイル・メタデータフィルター、IR固有の加工・部分プリセットを設計/実装する。
