// Frankenrace Audio DSP Synthesizer (Language #30: Zig)
// Pure C-ABI real-time PCM mixer: dual-oscillator engine + biquad lowpass,
// bandpass white-noise tire screech, crash impact burst, and polyphonic tones
// (countdown beeps, lap chimes, Rockstar victory riff).

const std = @import("std");
const math = std.math;

const MAX_VOICES = 32;
const PI: f32 = 3.14159265358979323846;
const TAU: f32 = 6.28318530717958647692;

const Biquad = struct {
    b0: f32 = 1.0,
    b1: f32 = 0.0,
    b2: f32 = 0.0,
    a1: f32 = 0.0,
    a2: f32 = 0.0,
    z1: f32 = 0.0,
    z2: f32 = 0.0,

    fn setLowpass(self: *Biquad, sr: f32, freq: f32, q: f32) void {
        const f = clampF(freq, 20.0, sr * 0.45);
        const w0 = TAU * f / sr;
        const c = @cos(w0);
        const alpha = @sin(w0) / (2.0 * q);
        const a0 = 1.0 + alpha;
        self.b0 = ((1.0 - c) * 0.5) / a0;
        self.b1 = (1.0 - c) / a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn setBandpass(self: *Biquad, sr: f32, freq: f32, q: f32) void {
        const f = clampF(freq, 40.0, sr * 0.45);
        const w0 = TAU * f / sr;
        const c = @cos(w0);
        const alpha = @sin(w0) / (2.0 * q);
        const a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn process(self: *Biquad, x: f32) f32 {
        const y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        return y;
    }
};

const Voice = struct {
    active: bool = false,
    waveform: u8 = 1, // 0 = sine, 1 = triangle, 2 = sawtooth
    freq: f32 = 440.0,
    phase: f32 = 0.0,
    delay: f32 = 0.0,
    age: f32 = 0.0,
    dur: f32 = 0.2,
    gain: f32 = 0.2,
};

const Crash = struct {
    active: bool = false,
    age: f32 = 0.0,
    vol: f32 = 0.0,
    phase: f32 = 0.0,
    noise_lp: Biquad = .{},
};

const SynthState = struct {
    sr: f32 = 48000.0,
    muted: bool = false,
    master_gain: f32 = 0.30,
    target_master: f32 = 0.30,

    eng_phase1: f32 = 0.0,
    eng_phase2: f32 = 0.0,
    eng_freq: f32 = 58.0,
    target_eng_freq: f32 = 58.0,
    eng_cutoff: f32 = 320.0,
    target_eng_cutoff: f32 = 320.0,
    eng_gain: f32 = 0.0,
    target_eng_gain: f32 = 0.0,
    eng_filter: Biquad = .{},

    screech_freq: f32 = 1350.0,
    target_screech_freq: f32 = 1350.0,
    screech_gain: f32 = 0.0,
    target_screech_gain: f32 = 0.0,
    screech_filter: Biquad = .{},

    rng: u32 = 0x1234_5678,
    filter_tick: u32 = 0,
    crash: Crash = .{},
    voices: [MAX_VOICES]Voice = @splat(.{}),
};

var g: SynthState = .{};

inline fn clampF(v: f32, lo: f32, hi: f32) f32 {
    return if (v < lo) lo else if (v > hi) hi else v;
}

inline fn nextNoise() f32 {
    var x = g.rng;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    g.rng = x;
    const signed: i32 = @bitCast(x);
    return @as(f32, @floatFromInt(signed)) / 2147483648.0;
}

inline fn waveSample(waveform: u8, phase: f32) f32 {
    return switch (waveform) {
        0 => @sin(phase * TAU),
        2 => 2.0 * phase - 1.0,
        else => 1.0 - 4.0 * @abs(phase - 0.5),
    };
}

export fn franken_synth_init(sample_rate: f32) callconv(.c) void {
    g = .{};
    g.sr = if (sample_rate >= 8000.0 and sample_rate <= 192000.0) sample_rate else 48000.0;
    g.eng_filter.setLowpass(g.sr, g.eng_cutoff, 2.2);
    g.screech_filter.setBandpass(g.sr, g.screech_freq, 7.0);
    g.crash.noise_lp.setLowpass(g.sr, 680.0, 0.707);
}

export fn franken_synth_set_muted(muted: u8) callconv(.c) void {
    g.muted = muted != 0;
    g.target_master = if (g.muted) 0.0 else 0.30;
}

export fn franken_synth_is_muted() callconv(.c) u8 {
    return if (g.muted) 1 else 0;
}

export fn franken_synth_set_engine(speed_norm: f32, throttle_on: u8, slip_norm: f32) callconv(.c) void {
    const spd = clampF(speed_norm, 0.0, 1.0);
    const load: f32 = if (throttle_on != 0) 1.0 else 0.35;
    const thr_bonus: f32 = if (throttle_on != 0) 12.0 else 0.0;
    g.target_eng_freq = 52.0 + spd * 145.0 + thr_bonus;
    g.target_eng_cutoff = 240.0 + spd * 620.0 + load * 190.0;
    g.target_eng_gain = 0.11 + load * 0.11 + spd * 0.06;

    setTireScreech(slip_norm);
}

export fn franken_synth_set_tires_only(slip_norm: f32) callconv(.c) void {
    g.target_eng_gain = 0.0;
    setTireScreech(slip_norm);
}

fn setTireScreech(slip_norm: f32) void {
    const screech = clampF(slip_norm, 0.0, 1.0);
    g.target_screech_gain = screech * 0.22;
    g.target_screech_freq = 1150.0 + screech * 520.0;
}

export fn franken_synth_silence() callconv(.c) void {
    g.target_eng_gain = 0.0;
    g.target_screech_gain = 0.0;
}

export fn franken_synth_crash(intensity: f32) callconv(.c) void {
    if (g.muted) return;
    if (g.crash.active and g.crash.age < 0.095) return;
    g.crash.active = true;
    g.crash.age = 0.0;
    g.crash.vol = clampF(intensity, 0.15, 1.0);
    g.crash.phase = 0.0;
    g.crash.noise_lp.setLowpass(g.sr, 680.0, 0.707);
}

export fn franken_synth_tone(freq: f32, dur: f32, waveform: u8, delay: f32, gain: f32) callconv(.c) void {
    if (g.muted or dur <= 0.001 or freq <= 10.0) return;
    for (&g.voices) |*v| {
        if (!v.active) {
            v.* = .{
                .active = true,
                .waveform = waveform,
                .freq = freq,
                .phase = 0.0,
                .delay = if (delay > 0.0) delay else 0.0,
                .age = 0.0,
                .dur = dur,
                .gain = clampF(gain, 0.01, 0.6),
            };
            return;
        }
    }
}

export fn franken_synth_mix(out_ptr: [*]f32, frames: usize, channels: usize) callconv(.c) void {
    if (channels == 0) return;
    const inv_sr = 1.0 / g.sr;
    const slew_fast = 1.0 - @exp(-inv_sr / 0.04);
    const slew_med = 1.0 - @exp(-inv_sr / 0.05);

    var i: usize = 0;
    while (i < frames) : (i += 1) {
        g.master_gain += (g.target_master - g.master_gain) * slew_fast;
        g.eng_freq += (g.target_eng_freq - g.eng_freq) * slew_fast;
        g.eng_cutoff += (g.target_eng_cutoff - g.eng_cutoff) * slew_med;
        g.eng_gain += (g.target_eng_gain - g.eng_gain) * slew_med;
        g.screech_freq += (g.target_screech_freq - g.screech_freq) * slew_fast;
        g.screech_gain += (g.target_screech_gain - g.screech_gain) * slew_fast;

        if ((g.filter_tick & 31) == 0) {
            g.eng_filter.setLowpass(g.sr, g.eng_cutoff, 2.2);
            g.screech_filter.setBandpass(g.sr, g.screech_freq, 7.0);
        }
        g.filter_tick +%= 1;

        var mix: f32 = 0.0;

        // Engine dual oscillator (sawtooth + sub triangle)
        g.eng_phase1 += g.eng_freq * inv_sr;
        if (g.eng_phase1 >= 1.0) g.eng_phase1 -= 1.0;
        g.eng_phase2 += (g.eng_freq * 0.5) * inv_sr;
        if (g.eng_phase2 >= 1.0) g.eng_phase2 -= 1.0;
        if (g.eng_gain > 0.0001) {
            const raw_eng = 0.5 * (waveSample(2, g.eng_phase1) + waveSample(1, g.eng_phase2));
            mix += g.eng_filter.process(raw_eng) * g.eng_gain;
        }

        // Tire screech bandpass noise
        const noise = nextNoise();
        if (g.screech_gain > 0.0001) {
            mix += g.screech_filter.process(noise) * g.screech_gain;
        }

        // Crash thump + filtered noise burst
        if (g.crash.active) {
            const t = g.crash.age;
            if (t >= 0.19) {
                g.crash.active = false;
            } else {
                const frac = clampF(t / 0.17, 0.0, 1.0);
                const cf = 145.0 * @exp(frac * @log(36.0 / 145.0));
                g.crash.phase += cf * inv_sr;
                if (g.crash.phase >= 1.0) g.crash.phase -= 1.0;
                const env = @exp(-t * 32.0);
                mix += waveSample(1, g.crash.phase) * 0.45 * g.crash.vol * env;
                if (t < 0.12) {
                    const nenv = @exp(-t * 48.0);
                    mix += g.crash.noise_lp.process(noise) * 0.28 * g.crash.vol * nenv;
                }
                g.crash.age += inv_sr;
            }
        }

        // Polyphonic tone voices (beeps, lap chimes, Rockstar riff)
        for (&g.voices) |*v| {
            if (!v.active) continue;
            if (v.delay > 0.0) {
                v.delay -= inv_sr;
                continue;
            }
            if (v.age >= v.dur) {
                v.active = false;
                continue;
            }
            v.phase += v.freq * inv_sr;
            if (v.phase >= 1.0) v.phase -= 1.0;
            const decay = @exp(-5.3 * (v.age / v.dur));
            mix += waveSample(v.waveform, v.phase) * v.gain * decay;
            v.age += inv_sr;
        }

        const sample = math.tanh(mix * g.master_gain);
        var ch: usize = 0;
        while (ch < channels) : (ch += 1) {
            out_ptr[i * channels + ch] = sample;
        }
    }
}
