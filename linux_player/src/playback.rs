//! 音源と待機信号を ALSA へ流し続ける。

use alsa::pcm::{Access, Format, HwParams, PCM};
use alsa::{Direction, ValueOr};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

// ESP32 版と同じ音源を使う。
const SOUND_H: &str = include_str!("../../esp32_player/sound.h");

// 無音が続くとアンプをミュートするスピーカー (C06) で、再生の頭が消えるのを防ぐ。
const KEEPALIVE_HZ: u32 = 30;
const KEEPALIVE_AMPLITUDE: f32 = 100.0; // 約 -50 dBFS。0 で完全な無音

const BUFFER_US: u32 = 100_000;
const PERIOD_US: u32 = 20_000;
const REOPEN_DELAY: Duration = Duration::from_secs(2);

pub struct Sound {
    pub rate: u32,
    pub samples: Vec<i16>,
}

pub fn load_sound() -> Sound {
    parse_sound(SOUND_H).expect("sound.h の形式が wav2header.py の出力と違う")
}

fn parse_sound(header: &str) -> Option<Sound> {
    let number = |name: &str| -> Option<u32> {
        let (_, rest) = header.split_once(&format!("{name} = "))?;
        rest.split_once(';')?.0.trim().parse().ok()
    };
    let (_, body) = header.split_once("soundData[SOUND_FRAMES] = {")?;
    let samples = body
        .split_once('}')?
        .0
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.parse().ok())
        .collect::<Option<Vec<i16>>>()?;

    let rate = number("SOUND_SAMPLE_RATE")?;
    let valid = rate > 0 && samples.len() == number("SOUND_FRAMES")? as usize;
    valid.then_some(Sound { rate, samples })
}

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

fn open(device: &str, rate: u32) -> alsa::Result<PCM> {
    let pcm = PCM::new(device, Direction::Playback, false)?;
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

fn stream(device: &str, playback: &mut Playback, request: &AtomicBool) -> alsa::Result<()> {
    let pcm = open(device, playback.sound.rate)?;
    let io = pcm.io_i16()?;
    println!("音声出力 開始 ({device})");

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

pub fn run(device: &str, sound: &Sound, request: &AtomicBool) {
    let mut playback = Playback::new(sound);
    loop {
        if let Err(error) = stream(device, &mut playback, request) {
            eprintln!("音声出力 失敗、再接続する: {error}");
        }
        std::thread::sleep(REOPEN_DELAY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_sound_is_valid() {
        let sound = load_sound();
        assert_eq!(sound.rate, 44100);
        assert_eq!(sound.samples[..3], [203, 144, -55]);
    }

    #[test]
    fn rejects_truncated_sound() {
        let header = "SOUND_SAMPLE_RATE = 44100; SOUND_FRAMES = 3; \
                      soundData[SOUND_FRAMES] = { 1,2, };";
        assert!(parse_sound(header).is_none());
    }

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
