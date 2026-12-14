//! Real-time native audio engine backed by `cpal` and the Zig DSP synthesizer
//! (`languages/zig/synth.zig`).

use frankenrace_runtimes::ffi;
use std::sync::{Arc, Mutex};

pub struct AudioEngine {
    _stream: Option<cpal::Stream>,
    muted: Arc<Mutex<bool>>,
}

impl AudioEngine {
    /// Start a live `cpal` output stream backed by `languages/zig/synth.zig`.
    /// Falls back cleanly to a silent no-op output if no audio device is available (e.g. headless CI).
    pub fn start() -> Self {
        let muted = Arc::new(Mutex::new(false));
        let stream = start_cpal_stream();
        Self {
            _stream: stream,
            muted,
        }
    }

    /// Headless audio engine for automated tests (initializes Zig synth without opening OS audio).
    pub fn headless() -> Self {
        ffi::zig_synth_init(48000.0);
        Self {
            _stream: None,
            muted: Arc::new(Mutex::new(false)),
        }
    }

    pub fn is_muted(&self) -> bool {
        *self.muted.lock().unwrap()
    }

    pub fn toggle_mute(&self) {
        let mut m = self.muted.lock().unwrap();
        *m = !*m;
        ffi::zig_synth_set_muted(*m);
    }

    pub fn set_engine(&self, speed_norm: f32, throttle_on: bool, slip_norm: f32) {
        ffi::zig_synth_set_engine(speed_norm, throttle_on, slip_norm);
    }

    pub fn set_tires_only(&self, slip_norm: f32) {
        ffi::zig_synth_set_tires_only(slip_norm);
    }

    pub fn silence_engine(&self) {
        ffi::zig_synth_silence();
    }

    pub fn play_crash(&self, intensity: f32) {
        ffi::zig_synth_crash(intensity);
    }

    pub fn play_countdown_beep(&self, is_go: bool) {
        if is_go {
            ffi::zig_synth_tone(880.0, 0.30, 1, 0.0, 0.26);
            ffi::zig_synth_tone(1318.5, 0.34, 0, 0.02, 0.20);
        } else {
            ffi::zig_synth_tone(440.0, 0.15, 1, 0.0, 0.22);
        }
    }

    pub fn play_selection(&self) {
        ffi::zig_synth_tone(780., 0.048, 0, 0., 0.095);
    }

    pub fn play_panel(&self, opening: bool) {
        let (first, second) = if opening { (523., 784.) } else { (659., 392.) };
        ffi::zig_synth_tone(first, 0.075, 0, 0., 0.105);
        ffi::zig_synth_tone(second, 0.105, 0, 0.052, 0.105);
    }

    pub fn play_warning(&self) {
        for delay in [0., 0.17] {
            ffi::zig_synth_tone(1175., 0.115, 1, delay, 0.22);
        }
    }

    pub fn play_lap_chime(&self) {
        ffi::zig_synth_tone(587.33, 0.14, 1, 0.0, 0.22);
        ffi::zig_synth_tone(880.0, 0.26, 1, 0.11, 0.24);
    }

    pub fn play_podium_notes(&self, midi_notes: &[i32]) {
        for (i, &note) in midi_notes.iter().enumerate() {
            let freq = 440.0 * 2.0f32.powf((note as f32 - 69.0) / 12.0);
            let dur = if i + 1 == midi_notes.len() { 0.46 } else { 0.17 };
            ffi::zig_synth_tone(freq, dur, 1, i as f32 * 0.135, 0.22);
        }
    }

    pub fn play_finish_chime(&self) {
        ffi::zig_synth_tone(659.25, 0.18, 1, 0.0, 0.16);
    }
}

fn start_cpal_stream() -> Option<cpal::Stream> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let supported = device.default_output_config().ok()?;
    let sample_rate = supported.sample_rate() as f32;
    let channels = supported.channels() as usize;
    ffi::zig_synth_init(sample_rate);

    let config: cpal::StreamConfig = supported.into();
    let err_fn = |_err| {};
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device
            .build_output_stream(
                config,
                move |data: &mut [f32], _| {
                    ffi::zig_synth_mix(data, channels);
                },
                err_fn,
                None,
            )
            .ok()?,
        cpal::SampleFormat::I16 => device
            .build_output_stream(
                config,
                move |data: &mut [i16], _| {
                    let mut tmp = vec![0.0f32; data.len()];
                    ffi::zig_synth_mix(&mut tmp, channels);
                    for (dst, src) in data.iter_mut().zip(tmp.iter()) {
                        *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                    }
                },
                err_fn,
                None,
            )
            .ok()?,
        _ => return None,
    };
    stream.play().ok()?;
    Some(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zig_synth_produces_clean_audio_and_silences_cleanly() {
        let audio = AudioEngine::headless();
        audio.set_engine(0.8, true, 0.4);
        audio.play_countdown_beep(true);
        let mut active_buf = vec![0.0f32; 2048];
        ffi::zig_synth_mix(&mut active_buf, 2);
        assert!(active_buf.iter().all(|s| s.is_finite()));
        assert!(active_buf.iter().any(|&s| s.abs() > 0.01));

        audio.silence_engine();
        let mut decay = vec![0.0f32; 48000 * 2];
        ffi::zig_synth_mix(&mut decay, 2);
        let tail_peak = decay[decay.len() - 256..]
            .iter()
            .map(|s| s.abs())
            .fold(0.0f32, f32::max);
        assert!(tail_peak < 0.005, "expected silence tail, got {tail_peak}");

        audio.set_tires_only(1.0);
        ffi::zig_synth_mix(&mut active_buf, 2);
        assert!(active_buf.iter().all(|s| s.is_finite()));
        assert!(active_buf.iter().any(|s| s.abs() > 0.0001));

        audio.set_tires_only(0.0);
        ffi::zig_synth_mix(&mut decay, 2);
        assert!(decay[decay.len() - 256..].iter().all(|s| s.abs() < 0.005));
    }
}
