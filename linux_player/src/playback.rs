//! 音源と待機信号を生成し、ALSA へ流し続ける。

use crate::sound::Sound;
use alsa::pcm::{Access, Format, HwParams, PCM};
use alsa::{Direction, ValueOr};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

// 無音が続くとアンプをミュートするスピーカー (C06) で、再生の頭が消えるのを防ぐ。
const KEEPALIVE_HZ: u32 = 30;
const KEEPALIVE_AMPLITUDE: f32 = 100.0; // 約 -50 dBFS。0 で完全な無音

const BUFFER_US: u32 = 100_000;
const PERIOD_US: u32 = 20_000;
// ホストの PipeWire / PulseAudio へ流す ALSA デバイス。
const DEVICE: &str = "pulse";
const REOPEN_DELAY: Duration = Duration::from_secs(2);

struct Playback<'a> {
    sound: &'a Sound,
    position: usize,
    phase: u32,
}

impl<'a> Playback<'a> {
    fn new(sound: &'a Sound) -> Self {
        Self {
            sound,
            position: sound.samples.len(),
            phase: 0,
        }
    }

    fn restart(&mut self) {
        self.position = 0;
    }

    fn fill(&mut self, frames: &mut [i16]) {
        for frame in frames {
            *frame = if let Some(&sample) = self.sound.samples.get(self.position) {
                self.position += 1;
                sample
            } else {
                let turn = self.phase as f32 / self.sound.rate as f32;
                self.phase = (self.phase + KEEPALIVE_HZ) % self.sound.rate;
                (KEEPALIVE_AMPLITUDE * (TAU * turn).sin()) as i16
            };
        }
    }
}

fn open(rate: u32) -> alsa::Result<PCM> {
    let pcm = PCM::new(DEVICE, Direction::Playback, false)?;
    {
        let params = HwParams::any(&pcm)?;
        params.set_access(Access::RWInterleaved)?;
        params.set_format(Format::s16())?;
        params.set_channels(1)?;
        params.set_rate(rate, ValueOr::Nearest)?;
        // 押してから鳴るまでの遅れを抑える。
        params.set_buffer_time_near(BUFFER_US, ValueOr::Nearest)?;
        params.set_period_time_near(PERIOD_US, ValueOr::Nearest)?;
        pcm.hw_params(&params)?;
    }
    Ok(pcm)
}

fn stream(playback: &mut Playback, request: &AtomicBool) -> alsa::Result<()> {
    let pcm = open(playback.sound.rate)?;
    let io = pcm.io_i16()?;
    println!("音声出力 開始");

    let mut frames = vec![0; playback.sound.rate as usize / 100];
    loop {
        if request.swap(false, Ordering::Relaxed) {
            playback.restart();
        }
        playback.fill(&mut frames);

        let mut rest = &frames[..];
        while !rest.is_empty() {
            match io.writei(rest) {
                Ok(written) => rest = &rest[written..],
                Err(error) => pcm.try_recover(error, true)?,
            }
        }
    }
}

pub fn run(sound: &Sound, request: &AtomicBool) {
    let mut playback = Playback::new(sound);
    loop {
        if let Err(error) = stream(&mut playback, request) {
            eprintln!("音声出力 失敗、再接続する: {error}");
        }
        std::thread::sleep(REOPEN_DELAY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_once_and_restarts_from_the_top() {
        let sound = Sound {
            rate: 44100,
            samples: vec![1000, 2000, 3000],
        };
        let mut playback = Playback::new(&sound);
        let mut frames = [0; 2];

        playback.fill(&mut frames);
        assert!(frames.iter().all(|value| value.abs() <= 100));

        playback.restart();
        playback.fill(&mut frames);
        assert_eq!(frames, [1000, 2000]);

        playback.restart();
        let mut frames = [0; 5];
        playback.fill(&mut frames);
        assert_eq!(frames[..3], [1000, 2000, 3000]);
        assert!(frames[3..].iter().all(|value| value.abs() <= 100));
    }
}
