//! リモコンの接続状態を BlueZ の D-Bus で調べる。

use super::name_matches;
use std::sync::mpsc::Sender;
use std::time::Duration;
use zbus::blocking::{Connection, fdo::ObjectManagerProxy};

const POLL_INTERVAL: Duration = Duration::from_millis(500);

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

/// 未接続から始め、接続状態が変わるたびに送る。D-Bus の応答待ちで止まるので専用のスレッドで呼ぶ。
pub fn watch(name: &str, sender: &Sender<bool>) {
    let mut last = false;
    let mut failing = false;
    loop {
        if let Err(error) = poll(name, sender, &mut last, &mut failing)
            && !failing
        {
            eprintln!("BlueZ の接続状態を取れない (押下の検出は続ける): {error}");
            failing = true;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

fn poll(
    name: &str,
    sender: &Sender<bool>,
    last: &mut bool,
    failing: &mut bool,
) -> zbus::Result<()> {
    let bus = Connection::system()?;
    loop {
        let connected = is_connected(&bus, name)?;
        *failing = false;
        if connected != *last {
            *last = connected;
            // 受け手がなくなるのはプロセスの終了時だけ。
            let _ = sender.send(connected);
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}
