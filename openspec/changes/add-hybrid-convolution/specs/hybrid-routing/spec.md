## ADDED Requirements

### Requirement: 独立Wetエンジンとルート
統合エンジン SHALL FDN単独、IR単独、並列、IRからFDN、FDNからIR、ER/Tailを選択可能とする。排他的な有向非循環接続とし、各Wet経路へのDryの重複投入及びFDN帰還内部へのコンボリューション挿入を行わない。

#### Scenario: FDN単独互換
- **WHEN** 旧FDN設定を単独ルートで実行する
- **THEN** 既存の全9構成の結果が合意済み回帰誤差内で一致する

#### Scenario: 正逆直列
- **WHEN** 直列方向を変更する
- **THEN** 両方向が同時に有効にならず指定方向にのみ音が流れる

#### Scenario: 並列
- **WHEN** 独立した両Wet経路を混合する
- **THEN** 指定したゲインで各出力が合成される

### Requirement: 初期IRと後期FDNの整合
ER/Tail SHALL 初期IRの抽出、開始時刻、接続窓、レベル・帯域別減衰を調整可能とし、既存初期反射との重複を制御する。直接音の有無を明示し自動推定を必須としない。

#### Scenario: 初期反射の重複防止
- **WHEN** 初期IRをER/Tailへ割り当てる
- **THEN** 承認された設定に従い既存の重複初期反射を生成しない

### Requirement: 共通出力と遅延補償
統合エンジン SHALL 共通Wet処理、独立Dry、Dry/Wet、Outputを維持し、実際の追加アルゴリズム遅延だけを整合・ホスト報告する。直列経路の追加遅延は合計し、並列経路は最大に揃える。意図したPre-delay/IR到達を消去しない。

#### Scenario: Dryのみ
- **WHEN** Mixを0%にする
- **THEN** 定義済みチャンネル変換・出力ゲイン・PDC以外の変更を加えない

#### Scenario: 異なる遅延
- **WHEN** 追加遅延の異なる経路を並列化する
- **THEN** 補償対象の遅延が整合し音響上の遅れは維持される

#### Scenario: ホスト通知不可
- **WHEN** ホストが安全なPDC変更を受け付けない
- **THEN** 有効構成を維持し理由を通知する

### Requirement: Freezeの適用範囲
統合エンジン SHALL 既存Static/Dynamic Freezeを維持し、各ルートの入力遮断とIR有限残響の扱いを明示する。有限IRに無限保持を保証せず、エネルギー保護を維持する。

#### Scenario: IR単独Freeze
- **WHEN** FDNを用いないルートでFreezeを要求する
- **THEN** 非対応又は承認済みの有限応答方針を示し無限保持を偽装しない

#### Scenario: 混合Freeze
- **WHEN** FDNを含むルートでFreezeを操作する
- **THEN** 承認された経路別入力と残響保持を実行する
