//! BLE シャッターリモコンのボタンで、Linux の既定の出力先から音を鳴らす。

mod playback;
mod remote;
mod sound;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn main() {
    let remote_name = env_or("REMOTE_NAME", "vyviyon");
    let audio_device = env_or("AUDIO_DEVICE", "pulse");

    let sound = sound::load();
    println!(
        "音源 {} フレーム / 約 {:.1} 秒",
        sound.samples.len(),
        sound.samples.len() as f32 / sound.rate as f32
    );

    let play_request = Arc::new(AtomicBool::new(false));
    let request = play_request.clone();
    std::thread::spawn(move || {
        remote::run(&remote_name, &request);
        // 入力側だけ止まったまま動き続けず、コンテナの再起動に任せる。
        std::process::exit(1);
    });
    playback::run(&audio_device, &sound, &play_request);
}
