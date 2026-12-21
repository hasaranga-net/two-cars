//! Procedural WAV sound synthesizer (zero external audio asset files needed).

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

const SAMPLE_RATE: u32 = 22_050;

pub struct SoundBank {
    pub swoosh_left: Option<Sound>,
    pub swoosh_right: Option<Sound>,
    pub collect: Vec<Sound>,
    pub crash: Option<Sound>,
    pub miss: Option<Sound>,
    pub click: Option<Sound>,
    pub new_best: Option<Sound>,
    pub muted: bool,
}

impl SoundBank {
    pub async fn generate(muted: bool) -> Self {
        let swoosh_left = load_wav(&gen_swoosh(310.0, 195.0)).await;
        let swoosh_right = load_wav(&gen_swoosh(370.0, 235.0)).await;

        // Pentatonic scale chimes for satisfying streaks.
        let notes = [523.25, 587.33, 659.25, 783.99, 880.00, 1046.50, 1174.66, 1318.51];
        let mut collect = Vec::with_capacity(notes.len());
        for &freq in &notes {
            if let Some(s) = load_wav(&gen_chime(freq)).await {
                collect.push(s);
            }
        }

        let crash = load_wav(&gen_crash()).await;
        let miss = load_wav(&gen_miss()).await;
        let click = load_wav(&gen_click()).await;
        let new_best = load_wav(&gen_new_best()).await;

        Self {
            swoosh_left,
            swoosh_right,
            collect,
            crash,
            miss,
            click,
            new_best,
            muted,
        }
    }

    pub fn play_switch(&self, left: bool) {
        if self.muted {
            return;
        }
        let sound = if left {
            &self.swoosh_left
        } else {
            &self.swoosh_right
        };
        if let Some(s) = sound {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume: 0.30,
                },
            );
        }
    }

    pub fn play_collect(&self, combo: u32) {
        if self.muted || self.collect.is_empty() {
            return;
        }
        let idx = ((combo.saturating_sub(1)) as usize) % self.collect.len();
        play_sound(
            &self.collect[idx],
            PlaySoundParams {
                looped: false,
                volume: 0.42,
            },
        );
    }

    pub fn play_crash(&self) {
        if self.muted {
            return;
        }
        if let Some(s) = &self.crash {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume: 0.65,
                },
            );
        }
    }

    pub fn play_miss(&self) {
        if self.muted {
            return;
        }
        if let Some(s) = &self.miss {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume: 0.55,
                },
            );
        }
    }

    pub fn play_click(&self) {
        if self.muted {
            return;
        }
        if let Some(s) = &self.click {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume: 0.38,
                },
            );
        }
    }

    pub fn play_new_best(&self) {
        if self.muted {
            return;
        }
        if let Some(s) = &self.new_best {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume: 0.50,
                },
            );
        }
    }
}

async fn load_wav(bytes: &[u8]) -> Option<Sound> {
    load_sound_from_bytes(bytes).await.ok()
}

fn encode_wav_i16(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let file_len = 36 + data_len;
    let mut out = Vec::with_capacity((44 + data_len) as usize);

    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // Byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // Block align
    out.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample

    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * 32767.0) as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

fn noise(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

fn gen_swoosh(f_start: f32, f_end: f32) -> Vec<u8> {
    let dur = 0.085;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    let mut rng = 0xCAFE_BABEu32;

    for i in 0..n {
        let t = i as f32 / n as f32;
        let freq = f_start + (f_end - f_start) * t;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let env = (t * std::f32::consts::PI).sin().powf(0.8);
        let tone = phase.sin() * 0.45 + noise(&mut rng) * 0.14;
        samples.push(tone * env * 0.7);
    }
    encode_wav_i16(&samples)
}

fn gen_chime(freq: f32) -> Vec<u8> {
    let dur = 0.22;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.008).min(1.0);
        let decay = (-t * 14.0).exp();
        let w1 = (std::f32::consts::TAU * freq * t).sin();
        let w2 = (std::f32::consts::TAU * freq * 2.0 * t).sin() * 0.30 * (-t * 22.0).exp();
        let w3 = (std::f32::consts::TAU * freq * 3.0 * t).sin() * 0.12 * (-t * 30.0).exp();
        samples.push((w1 + w2 + w3) * attack * decay * 0.55);
    }
    encode_wav_i16(&samples)
}

fn gen_crash() -> Vec<u8> {
    let dur = 0.46;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    let mut rng = 0xDEAD_BEEFu32;
    let mut lp = 0.0f32;

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = 145.0 * (-t * 6.5).exp() + 36.0;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let thump = phase.sin() * (-t * 7.5).exp() * 0.75;

        let raw_n = noise(&mut rng);
        lp += (raw_n - lp) * 0.22;
        let crackle = (raw_n * 0.45 + lp * 0.55) * (-t * 8.0).exp() * 0.65;

        let mixed = (thump + crackle).tanh();
        samples.push(mixed * 0.85);
    }
    encode_wav_i16(&samples)
}

fn gen_miss() -> Vec<u8> {
    let dur = 0.38;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f32;

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = if t < 0.16 { 330.0 } else { 220.0 - (t - 0.16) * 140.0 };
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let seg_t = if t < 0.16 { t } else { t - 0.16 };
        let env = (seg_t / 0.01).min(1.0) * (-seg_t * 10.5).exp();
        let wave = phase.sin() * 0.65 + (phase * 2.0).sin() * 0.2;
        samples.push(wave * env * 0.62);
    }
    encode_wav_i16(&samples)
}

fn gen_click() -> Vec<u8> {
    let dur = 0.055;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 70.0).exp();
        let w = (std::f32::consts::TAU * 680.0 * t).sin();
        samples.push(w * env * 0.45);
    }
    encode_wav_i16(&samples)
}

fn gen_new_best() -> Vec<u8> {
    let freqs = [523.25f32, 659.25, 783.99, 1046.50];
    let step = 0.085;
    let total_dur = step * freqs.len() as f32 + 0.25;
    let n = (SAMPLE_RATE as f32 * total_dur) as usize;
    let mut samples = vec![0.0f32; n];

    for (idx, &freq) in freqs.iter().enumerate() {
        let start = (idx as f32 * step * SAMPLE_RATE as f32) as usize;
        let note_n = (0.34 * SAMPLE_RATE as f32) as usize;
        for j in 0..note_n {
            if start + j >= n {
                break;
            }
            let t = j as f32 / SAMPLE_RATE as f32;
            let env = (t / 0.008).min(1.0) * (-t * 8.0).exp();
            let w = (std::f32::consts::TAU * freq * t).sin()
                + 0.28 * (std::f32::consts::TAU * freq * 2.0 * t).sin();
            samples[start + j] += w * env * 0.30;
        }
    }
    encode_wav_i16(&samples)
}
