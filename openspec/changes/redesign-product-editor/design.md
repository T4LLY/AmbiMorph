# Design — Product editor redesign

## 1. 目的と境界
v0.1.6の7画面、全パラメーター、FX、プリセット、IRオフラインプレビュー、ネイティブWAV選択を保持したまま、製品用エディターとして導線と状態管理を再構成する。egui 0.37 / nice-plug-egui 0.6を維持し、DSP・ホスト・プリセット形式の責務は既存クレートに残す。GUI専用にDSP設定型を複製しない。未実装の機能はダミー操作として有効にしない。

モックアップ（提案書の画像）の配色・寸法・値・プリセット名は例示であり、製品既定値ではない。本Changeで採用する暫定値は本書に「暫定」と明記する。

## 2. 全体レイアウト
```text
+--------------------------------------------------------------------------+
| AmbiMorph v0.1.6     [Preset ▾] [Undo][Redo] [A/B] [Bypass]              |  header
| (Mix) (Pre-delay) (Decay) (Size) (Width) (Late send) (Wet input) (Output)                        |  macros
| [Main][Network][Effects][Modulation][Convolution][Presets][Performance][Settings]
|                                                                          |
|                          page (scrollable)                               |
|                                                                          |
| ● state | FDN / Matrix / 8 lines | CPU — | 48 kHz | Latency 0 smp | msg  |  status
+--------------------------------------------------------------------------+
```
- 既存7画面（Main、Network、Effects、Modulation、Performance、Presets、Settings）を維持し、IRとHybridを統合したConvolutionを追加した8タブ。表示順は上図（暫定）。
- ヘッダー・マクロ・タブは上部パネル、状態バーは下部パネル、ページは中央の縦スクロール領域に置く。狭い幅ではヘッダー・マクロ・タブを折り返す。
- エディターはホストのリサイズ能力の範囲で可変（暫定: 既定1100×780、最小860×600 logical）。GUIスケールはSettingsから0.75～2.0（暫定）で変更する。
- 配色は暗色ベース（暫定パレット: 背景#15181C、パネル#1F242B、アクセント#7FD1B9、補助#7A9BB0、警告#E8B04B、エラー#E57373）。状態は色に加えて文字と記号で示す。

## 3. 設定同期（Apply依存の解消）
現行の `EditorModel::draw()` はApply時にGUIスレッドで `Settings::prepare()` を実行し、`Actions.settings` に設定全体を渡していた。毎フレームの無条件Applyには変更しない。

### 3.1 状態の区別
| 状態 | 保持場所 | 意味 |
|---|---|---|
| draft | `editor::synchronization::Sync` | 入力中の値 |
| request(gen) | `controllers::graph::Validator` | GUI外ワーカーで検証中の候補と世代番号 |
| committed | ホストの `GraphState` | GUIが書き込んだ構成（制御ワーカーが拾う） |
| active | 制御ワーカー/音声側 | `graph_pending == false` かつ committed と一致した構成 |

### 3.2 変更分類と反映方式（採用）
| 分類 | 対象 | 反映 |
|---|---|---|
| Continuous | Mixのみが異なる | GUIスレッドで `ScalarId::Mix` の範囲検証のみ行い毎フレームcommit。既存Mix更新経路で平滑化 |
| Structural | 上記以外（Pre-delay、Decay、Size、Width、Wet input、ネットワーク、Decay曲線、空間配分、FX、反射） | ジェスチャー終了（ポインター解放かつテキスト入力の確定）後、150 ms（暫定）変化がなければ検証ワーカーへ要求。検証成功かつ世代・draft・ホスト値が一致した時のみcommit。差分遷移は既存制御ワーカーが選ぶ（Chains/Graph） |
| Host | Output Gain、Bypass | ParamSetterでbegin/set/endジェスチャーを送る。表示値は常にホストのパラメーター値 |
| Freeze | Freeze要求 | 既存の専用経路（telemetry.freeze_request）を維持。拒否・遷移待ちを状態表示 |
| IR | 読込・加工・生成 | IRジョブワーカーでプレビューのみ。音声適用はPhase 8の承認済みフローまで提供しない |

Width、Wet input gainは提案書では連続反映対象だが、既存DSPに局所更新経路がないため本ChangeではStructural扱いとする（ジェスチャー終了時にグラフ遷移）。連続経路はDSP側の対応後に移行する。

### 3.3 世代と競合
- 検証要求ごとに世代を単調増加させる。ワーカーは最新要求のみを処理し、古い世代の完了通知は破棄する。
- 検証失敗時はcommitせず、draftを保持してエラーを表示する。ホストの有効構成は変更しない。
- ホスト値の外部変更（状態復元、ホスト側プリセット、制御ワーカーの拒否による巻き戻し）を検出した場合、**ホストを優先**する（採用）。未commitのdraftは破棄し、通知を表示する。検証中の要求も無効化する。
- GUIが書き込んだ値と一致する変更は自身のcommitとして扱い、通知しない。

### 3.4 履歴
- Undo/Redoはcommit単位で記録し、1回のジェスチャー（ポインター押下から解放まで）で複数commitが生じても1件にまとめる（採用）。
- Undo/Redo/A/B、プリセット適用はクリック操作のため既存 `History` の検証付きAPIを使い即時commitする。
- Ctrl+Z / Ctrl+Shift+Z（Ctrl+Y）をテキスト入力中以外のショートカットとする。

## 4. 共通ウィジェットと操作規則
| ウィジェット | 用途 | 操作 |
|---|---|---|
| Knob | 連続値 | 縦ドラッグ、Shift＋ドラッグで1/10、ホイール、ダブルクリックで既定値、下部の数値欄で直接入力、矢印キー（フォーカス時） |
| ParameterField | 単位付き精密入力 | DragValue＋単位、範囲クランプ、右クリックメニューで既定値復帰 |
| DecayCurve | 周波数対RT60 | 5章 |
| WaveformEditor | IR波形と編集ハンドル | 8章 |
| SpatialPad | Input/Output L/R係数の補助操作 | XYドラッグ（横=L、縦=R、-1～1）。数値欄と併用 |
| DelayLineGraph | ライン長・選択・ロック・FX割当 | クリック選択、Ctrl＋クリックで複数選択 |
| RoutingDiagram | 定義済み信号経路 | 表示のみ |
| LoadHistory | GUIが取得したCPU負荷の履歴 | 表示のみ |
| StatusBar | 準備・有効状態・エラー | 表示のみ |

Knobのダブルクリック既定値は `ScalarId` の既定値を使う。既定値が未承認（None）のものは既定値復帰を提供しない。DecayCurveのダブルクリック（点追加）はグラフ領域に限定し、制御点上のダブルクリックは対象外とする。全てのウィジェットはegui標準のTabフォーカスに参加する。

## 5. Spectral Decay直接編集
- 横軸20 Hz～20 kHz（対数）、縦軸0.1～120 s（対数）。曲線は既存 `DecayCurve::target_seconds` から描き、独自近似を作らない。
- 制御点の位置は（周波数、`seconds × ratio`）。横ドラッグで周波数、縦ドラッグでratio、ホイールでQ、ダブルクリックで点追加（上限 `MAX_DECAY_POINTS`）、右クリックで形状変更・Bypass・削除。選択点は下部の数値欄（Shape、Frequency、Decay ratio、Q、Bypass）と連動。
- 値は既存の範囲（20 Hz～20 kHz かつ < Nyquist、ratio 0.01～10、Q 0.1～20）にクランプする。
- 表示は「Target RT60」と明記し、実測値は描画しない（測定基盤の実装後に追加）。

## 6. Network
- 左: Lines（4/8/16）、Engine（Matrix/All-pass/Scattering）、Seed（数値＋明示的な新Seed/再生成）、Size/Center/Spread/Regularity、Distribution、DelayLineGraph。拡散方式ごとに同一の構造図を描かない（方式名と説明文のみ）。
- 右: 選択ラインのインスペクター（Delay length ms＋実サンプル数、Lock/Auto、FX割当、Input L/R、Output L/R、SpatialPad）。複数選択時はLock/Auto/FX割当を一括設定する。
- 非アクティブラインの設定保持、Regenerate unlocked、ライン数変更時の既存 `resolved_plan` 検証を維持する。

## 7. Effects
- 左: チェーン選択（追加・複製・削除）、チェーンMix/Bypass、割当ライン表示、モジュールカード（ドラッグ＆ドロップ並べ替え、ON/OFF、選択）、「+ Add Effect」（検索とカテゴリー: Diffusion / Filter / Modulation / Nonlinear / Dynamics）。
- 右: 選択モジュールの専用パネル（Mix、型ごとのパラメーター、複製、削除）。連続値はKnob、サンプル数・段数等の整数はParameterField、Dispersion/Velvetのセクション・タップは表で編集する。
- UI上の範囲は既存の検証条件（例: All-pass係数 |a|<1、Phaser |center|+depth<1、Frequency Shift half taps 2～256）を超えない編集範囲とする（暫定。音楽的範囲は未承認）。不正値はcommitされず、検証エラーとして表示される。
- 下部: ライン×チェーンの割当表。高負荷FXはPre/Post/Parallelで試験使用可能とし、帰還への割当は拒否する（enhance-reverb-texture-processing）。
- チェーン/モジュールの部分プリセットはPresetsのスコープ（FX Chain/Module）と選択対象を共有する。

## 8. IR
- Convolutionタブ内にIR A / IR B / Morph結果の3ビューを持つ。A/Bの正常な編集結果をHybrid経路に適用し、Morph結果は引き続きオフラインプレビューである。
- 取得: ネイティブWAV選択（既存）、パス入力、WAVのドロップ（ホストが対応する場合）、生成（Procedural、矩形Room、現在の設定からの独立FDNレンダリング）。
- 非破壊レシピ: `EditRecipe` の順序付き手順（Trim、Reverse、Stretch、Fade、Gain、Band gain、Spectral decay）を一覧で追加・並べ替え・削除・編集する。元のIRと編集後を区別し、比較表示を切り替える。レシピ変更から300 ms（暫定）後にワーカーで再描画する。
- 波形: チャンネル別表示、ズーム（Ctrl＋ホイール、ボタン）、スクロール、Trim開始/終了とFade In/Outのハンドル。ハンドルはレシピ先頭のTrimとその直後のFadeを編集する（並べ替えでこの位置にない場合は無効化し理由を表示）。
- Stretchは現行のvarispeed方式であり、ピッチも変わることを表示する。
- 分析: 帯域境界とDecayAnalysis値を明示入力し、帯域別の推定RT60とR²、測定不能を表示する（目標値ではなく推定）。
- Morph: IR AとIR Bの処理結果を、明示的な遅延・ゲイン・極性・量で合成し、Morphビューへ出力する。連続ライブMorphは提供しない。
- 資源制限（Max frames / Max work units / Max file bytes）は承認済み製品制限が定まるまで明示入力を必須とし、セッション内で値を保持する。
- ワーカー: 進捗（work units）、キャンセル、失敗・キャンセル時の旧プレビュー保持。JSONは内部レシピ形式として「Advanced」内のImport/Exportに限定する。

## 9. Hybrid
- 既存OpenSpecで定義済みの6ルート（FDN only、IR only、Parallel、IR→FDN、FDN→IR、ER/Tail）の信号経路図を表示する。図はWet経路の略図で、共通Dry・遅延補償は省略と明記する。
- ライブ統合前のため、ルート選択・ゲイン・ER/Tail調整は操作不可として表示し、有効ルートは「Algorithmic / FDN only」、報告レイテンシ0 samplesと示す。各ルートのFreeze対応状況（FDN only: 既存Static/Dynamic、他: 未統合）を表示する。

## 10. Presets
- 保存先: 既定 `%APPDATA%\AmbiMorph\Presets`（Windows）、その他 `$HOME/.ambimorph/presets`。Settingsで変更可能。エディター設定（保存先、お気に入り、GUIスケール）は `%APPDATA%\AmbiMorph\editor.json` に保存する（暫定）。
- ファイルは既存 `Preset` JSONスキーマをそのまま使い、名前はファイル名から得る。スキーマ・互換性は変更しない。
- カテゴリー: All、Full、Network、FX Chain、Module、Decay、Spatial、Favorites、Audition candidates。IR・HybridはHybrid仕様の確定後まで無効表示。
- 検索、お気に入り、保存（名前・スコープ）、上書き確認、Import（ファイル選択→検証→ライブラリへコピー）、Export、削除（確認）、試聴（一時適用→Keep/Revert）、選択対象への部分適用。適用前に対象（例: 「FX Chain 2 のみ」）を表示する。
- 未知の版・不正JSON・無効設定は一覧で印を付け、適用時は現在の有効構成を保持して理由を表示する。Audition candidatesは承認済み工場プリセットとして扱わない。
- Full graphはホスト所有のOutput Gain/Bypassを含まない境界を維持する。

## 11. Modulation / Performance / Settings
- Modulation: v0.1.15では共通ソース、対応する外部Wet/FX変調先、深さ、Bypass、ホストテンポ同期、Master Depthを試聴可能にする。未対応の帰還・その他の内部パラメーターは公開しない。詳細と未承認事項はadd-modular-reverb/phase-9-status.mdを参照。モジュール内変調へのリンクを維持する。
- Performance: Current/Peak/Mean/P99、Overloads、Active FX、Chain memory、Static compensation、Faultを表に整理し、計測ON時にGUIが100 ms周期で取得した負荷の履歴（直近120点、暫定）を描画する。総グラフメモリ・個別モジュール測定・遷移状態は「未接続」と表示する。
- Settings: GUIスケール、品質方針（手動。過負荷による自動ライン数削減・FX無効化はしない）、IR資源制限、ホスト情報（SR、最大ブロック長、バス）、プリセット保存先、開発者向け詳細（折りたたみ）。

## 12. 内部構造
```text
crates/reverb-gui/src/
├── lib.rs                 公開API（EditorModel, Snapshot, Actions, HostRequest）
├── editor/{mod,layout,state,actions,synchronization}.rs
├── theme/{mod,palette}.rs
├── widgets/{knob,parameter_field,decay_curve,waveform,spatial_pad,delay_lines,routing,load_history}.rs
├── pages/{main,network,hybrid,modulation,performance,settings}.rs
├── pages/effects/{mod,catalog,parameters}.rs
├── pages/ir/{mod,state,recipe,generate}.rs
├── pages/presets/{mod,browser}.rs
└── controllers/{graph,history,ir_jobs,preset_library,file_dialog,prefs}.rs
```
`wav_picker.rs` の機能（ネイティブWAV選択、Unicodeパス復号とテスト）は `controllers/file_dialog.rs` に移し、JSONの開く/保存ダイアログを追加する。`reverb-gui` は `reverb-hybrid` に一方向依存する（独立FDNレンダリング用）。`reverb-presets` に `Preset::scope()` を追加する以外、DSP・プリセット形式の変更は行わない。

## 13. ホスト連携
- `reverb-plugin` の `ProductEditor::build` で `GuiContext` を保持し、`Actions.host` の要求を `ParamSetter` で実行する。エディターが閉じた後は破棄する。
- Telemetryに最大ブロック長とバス（Mono/Stereo）を追加し、状態表示に使う。音声処理の挙動は変更しない。

## 14. 承認状況
2026-11-26のユーザー指示により、提案書15章の承認項目のうち次を本Changeで採用する: 自動適用の対象と確定タイミング（3.2）、ホスト優先の競合規則と操作単位の履歴（3.3、3.4）、UI配置・操作規則（2、4）、IR編集順序はユーザー指定のレシピ順（8）。次は未承認のまま残す: IR編集の製品範囲・既定値・資源制限、Stretch/Morph/資産保存の製品方針、HybridのFreeze/PDC/品質・遷移、追加変調ターゲット。これらに依存する操作は無効表示とする。

## 15. 検証
- 単体テスト: 変更分類、世代管理、競合、履歴のまとめ、Knob/DecayCurveの座標変換、プリセットライブラリの列挙・検索・名前の正規化、ファイルダイアログのパス復号。
- egui headlessスモークテスト: 9ページ全てを複数フレーム描画してパニックしないこと。
- 既存の `scripts/check.ps1`（fmt、clippy、build、test、DSP-only、Hybrid-DSP、OpenSpec strict）。本Changeのstrict検証を追加する。
- DAWでの操作・リサイズ・高DPI・オートメーション競合・試聴は実機での確認が必要で、本Changeの自動検証では代替しない。


## Convolution操作統合（v0.1.22）
- ユーザーが承認した操作導線の統合。旧IR/Hybridの全編集機能を1タブに収め、技術設定を折りたたむ。既存適用ボタン、共通マクロ、6ルート、埋め込みの明示的な選択を維持する。
- 初期試聴プロファイル（暫定値、最終製品上限の承認ではない）: 524288 frames / 134217728 work units / 16 MiB WAV / 128 MiB FFT per graph / 256 MiB live router / SRC radius 16 / ImpulseArea / FFT 16,64,256,1024,4096。ER/Tail試聴初期値は start 0/end 80/fade 20/tail delay 60 ms。短いIR等で無効なら従来通り拒否する。埋め込みは既定OFF、試聴用上限1 MiB。旧保存設定と詳細入力を保持する。
- WAV読込成功でFDN onlyならIR onlyへ、A/B単独なら読込スロットへ切り替える。既存の並列・直列A/B選択は保持する。1chは両入力に同じIR、2chは対角、4chはLL/LR/RL/RRを初期候補とする（任意の4ch素材の順序を保証しない）。手動上書き可能。ロード失敗、キャンセル、編集失敗、検証失敗で旧有効経路を変更しない。
- 音声グラフ検証・既存同期・残響遷移を再使用。Freeze中/遷移中は新規自動適用を待つ。A/Bブレンドは線形合成ゲインの総和を維持した構造編集。サンプル単位のMorph、共通変調、PDC、新規DAWパラメーターは対象外。
- ライブラリは直下WAVのみ（16フォルダ、走査2万エントリの暫定上限）、検索・お気に入り・前後試聴。波形サムネイル、長さやchによるフィルターは未対応。既存レシピにチャンネル連動ピーク正規化を追加する。
- `hybrid.rs` を制御/状態と `hybrid/view.rs` / `hybrid/tests.rs` に分割。IRレンダーの同一レシピ再キャンセルを防止し、失敗時は編集変更または明示Retryまで再実行しない。
- CI・DAW実機・音響品質・長いIRの負荷確認は未完。既存Hybridの承認ゲートを完了扱いにしない。

### v0.1.23 レイアウトとWAV選択修正

- WAV BrowseはWindows PowerShell（標準WinForms、別STAプロセス）を利用し、VST内でモーダルループを実行しない。選択・取消・起動失敗はGUIのポーリングで扱う。JSON選択は既存のまま。PowerShellが制限される環境は手動パス入力を使用する。
- ノブと数値フィールドの横幅を固定し、共通常設マクロにLate sendとWet inputを移動する。IRのゲインは同一行で折り返す。Networkの生成設定は全幅、下段はコンパクトなライン一覧とインスペクターに分け、狭い幅では縦に積む。DSP・保存形式は変更しない。

### v0.1.24 ノブ占有領域の修正

- Knobは親レイアウトで84ポイント幅の領域を先に確保し、ラベル・数値欄の描画をその内部に限定する。縦方向はラベルの折返しとフォントサイズを考慮する。数値変更・ホストジェスチャー・既定値・DSP契約は変更しない。
- 標準テーマと製品テーマで隣接ノブの占有幅を検証し、狭い領域での折返しを回帰テストに追加する。実際のDAW上での描画確認は別途必要。
