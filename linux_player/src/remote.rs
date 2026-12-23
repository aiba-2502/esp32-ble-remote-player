//! リモコンの押下と再接続を検出し、再生を要求する。

mod bluez;
mod input;
mod press_trigger;

use input::Inputs;
use press_trigger::PressTrigger;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const POLL_INTERVAL: Duration = Duration::from_millis(10);
const SCAN_INTERVAL: Duration = Duration::from_millis(500);

fn name_matches(name: &str, expected: &str) -> bool {
    name.to_lowercase().starts_with(&expected.to_lowercase())
}

pub fn run(name: &str, request: &AtomicBool) {
    let (sender, connections) = mpsc::channel();
    let watched_name = name.to_string();
    std::thread::spawn(move || bluez::watch(&watched_name, &sender));

    println!("リモコンを待っています ({name})");
    let mut inputs = Inputs::new();
    let mut trigger = PressTrigger::default();
    let mut last_scan: Option<Instant> = None;
    loop {
        if last_scan.is_none_or(|at| at.elapsed() >= SCAN_INTERVAL) {
            input::open_new(name, &mut inputs);
            last_scan = Some(Instant::now());
        }

        if input::read_presses(&mut inputs) {
            if trigger.press(Instant::now()) {
                println!("再生");
                request.store(true, Ordering::Relaxed);
            } else {
                println!("起こした押下は再生済みなので無視");
            }
        }

        for connected in connections.try_iter() {
            println!("リモコン{}", if connected { "接続" } else { "切断" });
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

    #[test]
    fn name_is_case_insensitive_prefix() {
        assert!(name_matches("VYVIYON Consumer Control", "vyviyon"));
        assert!(!name_matches("my vyviyon", "vyviyon"));
    }
}
