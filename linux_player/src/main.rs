//! BLE シャッターリモコンのボタンで、Linux の既定の出力先から音を鳴らす。

mod playback;
mod remote;
mod sound;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn main() {
    // 空の名前は全ての入力デバイスに一致し、キーボードまで占有してしまう。
    let remote_name = std::env::var("REMOTE_NAME")
        .ok()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "vyviyon".to_string());

    let sound = sound::load();
    println!(
        "音源 {} フレーム / 約 {:.1} 秒",
        sound.samples.len(),
        sound.samples.len() as f32 / sound.rate as f32
    );

    let play_request = Arc::new(AtomicBool::new(false));
    let request = play_request.clone();
    std::thread::spawn(move || remote::run(&remote_name, &request));
    playback::run(&sound, &play_request);
}
