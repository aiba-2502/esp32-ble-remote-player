# BLE シャッターリモコンで音を鳴らす (Linux PC)

ESP32 版と同じリモコン `vyviyon` を押すと、Linux の既定の出力先から音が鳴る。
有線のスピーカーでも Bluetooth スピーカーでもよい。Rust 製で、開発も本番も
Docker で動かす。

リモコンとスピーカーの Bluetooth 接続はホストの BlueZ、音の出力先の選択は
ホストの PipeWire / PulseAudio に任せる。

## 必要なもの

- Linux ホスト (BLE 対応の Bluetooth アダプター付き)
- BlueZ と、PipeWire (`pipewire-pulse`) または PulseAudio
- Docker Engine と Docker Compose

macOS や Windows の Docker Desktop では、ビルドとテストはできるがリモコンと
スピーカーには繋がらない。

## 準備 (ホスト側、最初の 1 回)

リモコンを ESP32 やスマホから外し、ペアリングモードにして登録する。

```sh
bluetoothctl
scan on                 # vyviyon が出るまでボタンを押す
pair <リモコンのアドレス>
trust <リモコンのアドレス>
connect <リモコンのアドレス>
```

Bluetooth スピーカーも同じ手順で登録する。使うスピーカーを OS の既定の出力先に
しておく。

デスクトップにログインせずに使う場合は、音声サーバーを起動時から動かす。

```sh
sudo loginctl enable-linger "$USER"
```

## 起動

`linux_player` で、音を鳴らすユーザーとして実行する。

```sh
printf 'HOST_UID=%s\nHOST_GID=%s\nINPUT_GID=%s\n' \
  "$(id -u)" "$(id -g)" "$(getent group input | cut -d: -f3)" > .env
docker compose up -d --build
docker compose logs -f
```

リモコン名を変える場合は `.env` に `REMOTE_NAME=名前` を足す。前方一致で、
大文字小文字は無視する。

## 開発

```sh
docker compose run --rm --build dev cargo test
docker compose run --rm dev cargo clippy --all-targets -- -D warnings
docker compose run --rm dev cargo fmt
```

## ESP32 版と同じ動作

- 再生中に押すと頭から鳴らし直す
- 一度切れたリモコンの再接続を押下とみなす。起動後最初の接続では鳴らさない
- 待機中も 30 Hz の微小な信号を流し、スピーカーの無音ミュートを防ぐ。値は
  `src/playback.rs` の `KEEPALIVE_AMPLITUDE`
- 音源は `../esp32_player/sound.h` を共用する。差し替えたら `--build` を
  付けて起動し直す

音量はアプリでは変えない。OS かスピーカー側で調整する。リモコンのキー入力は
このアプリが占有するので、押してもホストの音量は変わらない。

## 鳴らない時

| ログ | 確認すること |
|---|---|
| `リモコン入力` が出ない | `bluetoothctl info <アドレス>` が `Connected: yes` か |
| `を開けない: Permission denied` | `.env` の `INPUT_GID`。接続直後に 1 回だけなら問題ない |
| `音声出力 失敗` が続く | `.env` の `HOST_UID` と、ホストで `pactl info` が通るか |
| `BlueZ の接続状態を取れない` | `systemctl status bluetooth`。押下では鳴るが、再接続では鳴らない |
| `再生` は出るが聞こえない | OS の既定の出力先と音量 |

コンテナは `apparmor=unconfined` で動かしている。Ubuntu などの既定プロファイルが
BlueZ との D-Bus 通信を拒否するため。代わりに root を使わず、全ケーパビリティと
ネットワークを外している。
