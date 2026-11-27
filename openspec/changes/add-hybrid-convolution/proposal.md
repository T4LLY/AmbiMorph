# AmbiMorph — セミモジュラー型ハイブリッドリバーブへの拡張

## Why
実測・生成IRの自然な空間特性と既存FDN/FFDNの動的な長時間残響を組み合わせ、独立した残響エンジンとしても利用できる音響設計環境を実現する。軽量な既存エンジンの品質・互換性を犠牲にしない。

## What Changes
- 低遅延分割畳み込み、独立した2系統IRスロット、Mono/Stereo/True Stereo。
- 外部IRの取込・波形・時間・帯域別減衰・変調/フィルター・合成/モーフィング。
- 手続き的IR生成、幾何音響シミュレーション、既存DSPからのIRレンダリング。
- IR単独、既存FDN単独、並列、正逆直列、ER/Tailハイブリッド。両IRスロットの独立ルーティング。
- 共通出力、レイテンシ整合、差分遷移、負荷監視、Freezeの明示的な範囲、編集画面・プリセット・ホスト連携。
- 既存8クレートに convolution / ir / hybrid の3クレートを追加する設計を提案する。

## Capabilities
### New Capabilities
- `convolution-engine`: 畳み込み処理、分割、チャンネル伝達。
- `ir-assets`: IR資産、読み込み、再現可能な状態管理。
- `ir-processing`: IR波形、時間構造、周波数別減衰、モーフィング。
- `ir-generation`: 手続き的生成、幾何モデル、DSPレンダリング。
- `hybrid-routing`: 2 IRスロット、既存エンジンとの接続、レイテンシとFreeze。
- `convolution-realtime`: 構築・遷移・メモリ・負荷・休止。
- `hybrid-editor`: UI、オートメーション、プリセット互換性。
- `hybrid-validation`: 数値・音響・性能・ホストの検証。

### Modified Capabilities
- `plugin-interface`: 初期8クレート構成を維持した履歴の上に、新たな3クレートを追加する。既存ホスト境界・ライセンス・依存ロックを維持する。

## Impact
- 対象はAmbiMorph。Rust Stable、Windows x64 / VST3、nice-plug、egui、CPU Float32、MIT、既存クラスIDを維持する。
- `add-modular-reverb` の全要件は明示したWorkspace拡張以外維持する。Phase 5の終了はユーザー報告であり、この提案は旧タスクの検証やアーカイブを代行しない。旧Changeが未アーカイブの場合は、その完了状態を確認し、基底仕様の確定後にこのChangeを適用・アーカイブする。
- FFTは追加エンジンに隔離する。既存基本DSPはFFT/IRを要求しない。コンボリューション無効時は演算・FFT専用実行資源を保持しない（安全な遷移期間を除く）。
- 実装コード、製品バージョン変更、外部素材の同梱はこの仕様パッチに含めない。
- コンボリューションのFDN帰還内部配置、相互フィードバック、IRからの自動FDN推定、GPU、外部プラグインの読込は本Changeの対象外。将来別途検討する。
- 直前のハイブリッド化提案を実装対象の草案とする。詳細値・追加アルゴリズム・運用ポリシーはdesign.mdの承認ゲートで確定する。
