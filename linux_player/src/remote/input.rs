//! リモコンの押下を evdev で読む。

use super::name_matches;
use evdev::{Device, EventSummary};
use std::collections::HashMap;
use std::io::ErrorKind;

/// 開いている入力デバイス。キーは `event3` のようなノード名。
pub type Inputs = HashMap<String, Device>;

/// 名前が一致する入力デバイスを開く。1 台のリモコンが複数に分かれることもある。
pub fn open_new(name: &str, inputs: &mut Inputs) {
    let Ok(entries) = std::fs::read_dir("/sys/class/input") else {
        return;
    };
    for entry in entries.flatten() {
        let node = entry.file_name().to_string_lossy().into_owned();
        if !node.starts_with("event") || inputs.contains_key(&node) {
            continue;
        }
        let device_name =
            std::fs::read_to_string(entry.path().join("device/name")).unwrap_or_default();
        if !name_matches(device_name.trim(), name) {
            continue;
        }

        let opened = Device::open(format!("/dev/input/{node}")).and_then(|device| {
            device.set_nonblocking(true)?;
            Ok(device)
        });
        match opened {
            Ok(mut device) => {
                // 占有しないと、音量アップのキーでホストの音量まで変わる。
                if let Err(error) = device.grab() {
                    eprintln!("{node} を占有できない: {error}");
                }
                println!("リモコン入力 {} ({node})", device_name.trim());
                inputs.insert(node, device);
            }
            Err(error) => eprintln!("{node} を開けない: {error}"),
        }
    }
}

/// 押下があったかを返す。離した時 (0) と長押しの繰り返し (2) は数えない。
pub fn read_presses(inputs: &mut Inputs) -> bool {
    let mut pressed = false;
    inputs.retain(|node, device| match device.fetch_events() {
        Ok(events) => {
            for event in events {
                if let EventSummary::Key(_, key, 1) = event.destructure() {
                    println!("押下 {key:?}");
                    pressed = true;
                }
            }
            true
        }
        Err(error) if error.kind() == ErrorKind::WouldBlock => true,
        Err(error) => {
            println!("リモコン入力 終了 ({node}): {error}");
            false
        }
    });
    pressed
}
