//! Offline procedural cat sound synthesizer (zero external audio assets or crates).
//! Synthesizes soft 16-bit PCM WAV buffers in memory and plays them asynchronously via winmm.

use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundKind {
    Meow,
    Purr,
    Tap,
}

const SAMPLE_RATE: u32 = 22_050;

/// Encode mono 16-bit PCM samples into a standard RIFF/WAVE byte buffer.
pub fn encode_wav(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // Byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // Block align
    out.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Synthesize a soft cat sound into an in-memory WAV buffer.
pub fn synthesize(kind: SoundKind) -> Vec<u8> {
    let dur = match kind {
        SoundKind::Meow => 0.42f32,
        SoundKind::Purr => 0.95f32,
        SoundKind::Tap => 0.09f32,
    };
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    let mut phase2 = 0.0f32;

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = t / dur;
        let v = match kind {
            SoundKind::Meow => {
                // Rising-then-falling feline formant glide (~520 Hz -> 760 Hz -> 430 Hz)
                let freq = if u < 0.35 {
                    520.0 + (760.0 - 520.0) * (u / 0.35)
                } else {
                    760.0 - (760.0 - 430.0) * ((u - 0.35) / 0.65)
                };
                let env = (u / 0.12).min(1.0) * ((1.0 - u) / 0.35).min(1.0);
                phase += 2.0 * PI * freq / SAMPLE_RATE as f32;
                phase2 += 2.0 * PI * (freq * 2.01) / SAMPLE_RATE as f32;
                let tone = 0.62 * phase.sin() + 0.28 * phase2.sin() + 0.10 * (phase * 3.0).sin();
                tone * env * 0.26
            }
            SoundKind::Purr => {
                // Soft ~25 Hz amplitude-modulated low rumble
                let carrier = (2.0 * PI * 68.0 * t).sin() * 0.65 + (2.0 * PI * 136.0 * t).sin() * 0.35;
                let mod_lfo = 0.5 + 0.5 * (2.0 * PI * 25.0 * t).sin();
                let env = (u / 0.15).min(1.0) * ((1.0 - u) / 0.25).min(1.0);
                carrier * (0.35 + 0.65 * mod_lfo) * env * 0.22
            }
            SoundKind::Tap => {
                // Gentle paw thump
                let freq = 240.0 * (-t * 28.0).exp() + 85.0;
                phase += 2.0 * PI * freq / SAMPLE_RATE as f32;
                let env = (-t * 36.0).exp();
                phase.sin() * env * 0.24
            }
        };
        let clamped = v.clamp(-0.95, 0.95);
        samples.push((clamped * i16::MAX as f32) as i16);
    }

    encode_wav(&samples, SAMPLE_RATE)
}

pub struct SoundBank {
    pub enabled: bool,
    meow: Vec<u8>,
    purr: Vec<u8>,
    tap: Vec<u8>,
}

impl SoundBank {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            meow: synthesize(SoundKind::Meow),
            purr: synthesize(SoundKind::Purr),
            tap: synthesize(SoundKind::Tap),
        }
    }

    pub fn wav_bytes(&self, kind: SoundKind) -> &[u8] {
        match kind {
            SoundKind::Meow => &self.meow,
            SoundKind::Purr => &self.purr,
            SoundKind::Tap => &self.tap,
        }
    }

    #[cfg(windows)]
    pub fn play(&self, kind: SoundKind) {
        if !self.enabled {
            return;
        }
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
        const SND_NOWAIT: u32 = 0x2000;

        #[link(name = "winmm")]
        extern "system" {
            fn PlaySoundW(sound: *const u8, hmod: *mut std::ffi::c_void, flags: u32) -> i32;
        }

        let buf = self.wav_bytes(kind);
        unsafe {
            PlaySoundW(
                buf.as_ptr(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT | SND_NOWAIT,
            );
        }
    }

    #[cfg(not(windows))]
    pub fn play(&self, _kind: SoundKind) {}
}
