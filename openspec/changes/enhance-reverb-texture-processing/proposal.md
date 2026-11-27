## Why
既存FXの効きが弱く、柔らかな高密度拡散・膨らみ・有機的変調・粒子／スペクトル質感を作りにくい。高負荷FXも試験使用できるようにする。

## What Changes
- 既存チェーンライブラリにPre/Post/Parallel割当を追加する。既存帰還経路は維持する。
- 12種のTexture FX、既存6種のブロックFXを試験提供する。帰還適用の認証は行わない。
- 初期値と遅い時変ディレイのゲイン評価を改善する。
- GUI・プリセット・準備処理・テストに接続する。

## Impact
- Affected specs: texture-processing, effects-editor (同時進行Changeの矛盾を解消)
- Affected code: reverb-effects, reverb-engine, reverb-presets, reverb-gui, reverb-plugin
- 旧設定は新規割当の欠落をNoneとして読み込む。既存のWetグラフ遷移を用いるため、編集時には旧残響がクロスフェードされる。
