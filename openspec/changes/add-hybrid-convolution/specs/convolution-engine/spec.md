## ADDED Requirements

### Requirement: 低遅延分割畳み込み
コンボリューション SHALL 長い有限IRを低遅延の分割FFTで処理し、直接畳み込みの参照結果と合意済み誤差内で一致させる。非均一分割と先頭直接処理を評価し、対応する追加アルゴリズム遅延を明示する。

#### Scenario: 数値一致
- **WHEN** 固定IRと既知入力を処理する
- **THEN** 報告対象遅延を補正した結果が直接畳み込みと一致する

#### Scenario: ブロック境界
- **WHEN** 不規則なブロック長で長いIRを処理する
- **THEN** 欠落・重複・不連続なく全応答を出力する

### Requirement: チャンネル伝達
エンジン SHALL Mono-to-Stereo、Stereo-to-Stereoおよび4経路True Stereoを提供し、チャンネル割当を検証する。2ch IRを黙って4経路測定とみなさない。

#### Scenario: 交差応答
- **WHEN** True Stereoで左入力だけにインパルスを入れる
- **THEN** 左出力にh_LL、右出力にh_RLが現れ、右入力由来成分は生じない

#### Scenario: 右側応答
- **WHEN** 右入力のみを励起する
- **THEN** h_LRとh_RRが対応する出力に現れる

### Requirement: 独立した2 IRスロット
IR A/B SHALL 独立のIR、処理状態、バイパス、レベルを持ち、単独・並列・排他的な正逆直列を提供する。非選択スロットの定常演算を省略する。

#### Scenario: 独立編集
- **WHEN** 並列でIR Aだけを変更する
- **THEN** 互換なIR Bの処理履歴を維持する

#### Scenario: 直列伝達
- **WHEN** 線形設定でAからBへ直列処理する
- **THEN** チャンネル行列の畳み込み合成に一致する
