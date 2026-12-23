//! リモコンの接続と押下から、鳴らすかどうかだけを決める。

use std::time::{Duration, Instant};

// 眠りから起こした 1 回の押下が、再接続と入力の両方で届いた時の二重発火を防ぐ。
const WAKE_PRESS_GUARD: Duration = Duration::from_millis(1000);

#[derive(Default)]
pub struct PressTrigger {
    connected: bool,
    connected_before: bool,
    last_press: Option<Instant>,
    last_wake: Option<Instant>,
}

impl PressTrigger {
    /// 長く眠ったリモコンは起こした押下を送らないので、再接続を押下とみなす。
    /// 最初の接続は、押さなくても起きていた可能性があるので鳴らさない。
    pub fn connection(&mut self, connected: bool, now: Instant) -> bool {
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

    pub fn press(&mut self, now: Instant) -> bool {
        self.last_press = Some(now);
        !within_guard(self.last_wake, now)
    }
}

fn within_guard(at: Option<Instant>, now: Instant) -> bool {
    at.is_some_and(|at| now.duration_since(at) < WAKE_PRESS_GUARD)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn only_reconnection_counts_as_press() {
        let now = Instant::now();
        let mut trigger = PressTrigger::default();
        assert!(!trigger.connection(true, now));
        assert!(!trigger.connection(true, now));
        assert!(!trigger.connection(false, now));
        assert!(trigger.connection(true, now));
    }

    #[test]
    fn wake_press_plays_once_in_either_order() {
        let now = Instant::now();
        let asleep = || PressTrigger {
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
