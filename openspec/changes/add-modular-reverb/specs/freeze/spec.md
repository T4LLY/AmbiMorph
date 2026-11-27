## ADDED Requirements

### Requirement: 二種類のFreeze
Freeze SHALL StaticとDynamicを提供する。Staticは音色の変化を極力抑え、Dynamicは許可された内部FXの変化を継続する。両方式とも専用のエネルギー管理を用い、安全保護を維持する。

#### Scenario: 静的保持
- **WHEN** 残響が存在する状態でStatic Freezeに入る
- **THEN** 新規入力を遮断し残響を保持する

#### Scenario: 動的保持
- **WHEN** 対応する変調FXを含む状態でDynamic Freezeに入る
- **THEN** エネルギーを制限しつつ許可された音色変化を継続する

#### Scenario: 解除
- **WHEN** Freezeを解除する
- **THEN** 通常の減衰へ連続的に復帰する

### Requirement: Freezeの制御と安全条件
Freeze SHALL Evolution、Input Blend、Leakage、Transitionを制御可能とし、各モードに非対応の設定は明示する。無音からエネルギーを生成するための無制限増幅を行ってはならない。安全な保持ができない構成では理由を示す。

#### Scenario: 無音での保持
- **WHEN** 内部状態が無音でFreezeを有効化する
- **THEN** 異常増幅や非有限値が生じない

#### Scenario: 非対応FX
- **WHEN** Static Freezeと両立しないFXが存在する
- **THEN** 承認済みの遷移又は拒否方針に従い、黙って通常設定を破棄しない
