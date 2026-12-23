//! リモコンの押下を evdev で、再接続を BlueZ の D-Bus で検出する。

use evdev::{Device, EventSummary};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, fdo::ObjectManagerProxy};

const POLL_INTERVAL: Duration = Duration::from_millis(10);
const SCAN_INTERVAL: Duration = Duration::from_millis(500);

// 眠りから起こした 1 回の押下が、再接続と入力の両方で届いた時の二重発火を防ぐ。
const WAKE_PRESS_GUARD: Duration = Duration::from_millis(1000);

fn name_matches(name: &str, expected: &str) -> bool {
    name.to_lowercase().starts_with(&expected.to_lowercase())
}

#[derive(Default)]
struct Trigger {
    connected: bool,
    connected_before: bool,
    last_press: Option<Instant>,
    last_wake: Option<Instant>,
}

impl Trigger {
    /// 長く眠ったリモコンは起こした押下を送らないので、再接続を押下とみなす。
    /// 最初の接続は、押さなくても起きていた可能性があるので鳴らさない。
    fn connection(&mut self, connected: bool, now: Instant) -> bool {
        let opened = connected && !self.connected;
        self.connected = connected;
        if !opened {
            return false;
        }
        let reconnected = std::mem::replace(&mut self.connected_before, true);
        if !reconnected || within_guard(self.last_press, now) {
            return false;
        }
        self.last_wake = Some(now);
        true
    }

    fn press(&mut self, now: Instant) -> bool {
        self.last_press = Some(now);
        !within_guard(self.last_wake, now)
    }
}

fn within_guard(at: Option<Instant>, now: Instant) -> bool {
    at.is_some_and(|at| now.duration_since(at) < WAKE_PRESS_GUARD)
}

/// 名前が一致する入力デバイスを開く。1 台のリモコンが複数に分かれることもある。
fn open_new_inputs(name: &str, inputs: &mut HashMap<String, Device>) {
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
fn read_presses(inputs: &mut HashMap<String, Device>) -> bool {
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

// キーボード型のリモコンは、切断後も BlueZ が入力デバイスを残すことがある。
// そのため接続状態は入力デバイスの有無ではなく BlueZ に尋ねる。
fn is_connected(bus: &Connection, name: &str) -> zbus::Result<bool> {
    let objects = ObjectManagerProxy::builder(bus)
        .destination("org.bluez")?
        .path("/")?
        .build()?
        .get_managed_objects()?;
    Ok(objects
        .values()
        .filter_map(|interfaces| interfaces.get("org.bluez.Device1"))
        .any(|device| {
            let matches = device
                .get("Name")
                .and_then(|value| value.downcast_ref::<&str>().ok())
                .is_some_and(|value| name_matches(value, name));
            let connected = device
                .get("Connected")
                .and_then(|value| value.downcast_ref::<bool>().ok());
            matches && connected == Some(true)
        }))
}

/// 接続状態を定期的に送る。D-Bus の応答待ちで押下の処理を止めないよう別スレッドで動く。
fn watch_connection(name: String, sender: std::sync::mpsc::Sender<bool>) {
    let mut bus = None;
    let mut failing = false;
    loop {
        let result = (|| {
            if bus.is_none() {
                bus = Some(Connection::system()?);
            }
            is_connected(bus.as_ref().unwrap(), &name)
        })();
        match result {
            Ok(connected) => {
                failing = false;
                if sender.send(connected).is_err() {
                    return;
                }
            }
            Err(error) => {
                if !failing {
                    eprintln!("BlueZ の接続状態を取れない (押下の検出は続ける): {error}");
                }
                failing = true;
                bus = None;
            }
        }
        std::thread::sleep(SCAN_INTERVAL);
    }
}

pub fn run(name: &str, request: &AtomicBool) {
    let (sender, connections) = std::sync::mpsc::channel();
    let watched_name = name.to_string();
    std::thread::spawn(move || watch_connection(watched_name, sender));

    println!("リモコンを待っています ({name})");
    let mut inputs = HashMap::new();
    let mut trigger = Trigger::default();
    let mut last_scan: Option<Instant> = None;
    loop {
        if last_scan.is_none_or(|at| at.elapsed() >= SCAN_INTERVAL) {
            open_new_inputs(name, &mut inputs);
            last_scan = Some(Instant::now());
        }

        if read_presses(&mut inputs) {
            if trigger.press(Instant::now()) {
                println!("再生");
                request.store(true, Ordering::Relaxed);
            } else {
                println!("起こした押下は再生済みなので無視");
            }
        }

        for connected in connections.try_iter() {
            if connected != trigger.connected {
                println!("リモコン{}", if connected { "接続" } else { "切断" });
            }
            if trigger.connection(connected, Instant::now()) {
                println!("再接続を押下とみなして再生");
                request.store(true, Ordering::Relaxed);
            }
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn name_is_case_insensitive_prefix() {
        assert!(name_matches("VYVIYON Consumer Control", "vyviyon"));
        assert!(!name_matches("my vyviyon", "vyviyon"));
    }

    #[test]
    fn only_reconnection_counts_as_press() {
        let now = Instant::now();
        let mut trigger = Trigger::default();
        assert!(!trigger.connection(true, now));
        assert!(!trigger.connection(true, now));
        assert!(!trigger.connection(false, now));
        assert!(trigger.connection(true, now));
    }

    #[test]
    fn wake_press_plays_once_in_either_order() {
        let now = Instant::now();
        let asleep = || Trigger {
            connected_before: true,
            ..Default::default()
        };

        let mut trigger = asleep();
        assert!(trigger.connection(true, now));
        assert!(!trigger.press(now + 300 * MS));
        assert!(trigger.press(now + 1000 * MS));

        let mut trigger = asleep();
        assert!(trigger.press(now));
        assert!(!trigger.connection(true, now + 300 * MS));
        assert!(trigger.press(now + 400 * MS));
    }
}
