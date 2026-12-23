//! ESP32 版と共用する `sound.h` から PCM データを読み取る。

const SOUND_H: &str = include_str!("../../esp32_player/sound.h");

pub struct Sound {
    pub rate: u32,
    pub samples: Vec<i16>,
}

pub fn load() -> Sound {
    parse(SOUND_H).expect("sound.h の形式が wav2header.py の出力と違う")
}

fn parse(header: &str) -> Option<Sound> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_sound_is_valid() {
        let sound = load();
        assert_eq!(sound.rate, 44100);
        assert_eq!(sound.samples[..3], [203, 144, -55]);
    }

    #[test]
    fn rejects_truncated_sound() {
        let header = "SOUND_SAMPLE_RATE = 44100; SOUND_FRAMES = 3; \
                      soundData[SOUND_FRAMES] = { 1,2, };";
        assert!(parse(header).is_none());
    }
}
