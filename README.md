# BLE シャッターリモコンで音を鳴らす

BLE シャッターリモコン `vyviyon` のボタンを押すと、スピーカーから音が鳴る。
動かす場所に合わせて 2 つの版がある。

| 版 | 動く場所 | 音の出力先 | 言語 |
|---|---|---|---|
| [`esp32_player/`](esp32_player/README.md) | ESP32 開発ボード | Bluetooth スピーカー `C06` | C++ (Arduino) |
| [`linux_player/`](linux_player/README.md) | Linux PC (Docker) | OS の既定の出力先 (有線、Bluetooth) | Rust |

音源は `esp32_player/sound.h` を両方の版で共用する。使う版を変える時は、
もう一方を止めてからリモコンを繋ぐ。
