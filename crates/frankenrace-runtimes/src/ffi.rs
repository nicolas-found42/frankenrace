//! Safe Rust FFI wrappers over the natively compiled C, C++, Assembly, Zig,
//! Swift, Go, and Fortran static libraries linked by `build.rs`.

#[cfg(not(target_arch = "wasm32"))]
use std::ffi::{CStr, CString};
#[cfg(not(target_arch = "wasm32"))]
use std::os::raw::c_char;

pub const TRACK_N: usize = 320;
pub const MAX_KERBS: usize = 640;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct KerbSegment {
    pub idx: i32,
    pub side: i32,
}

#[repr(C)]
#[derive(Debug, Clone)]
pub struct TrackData {
    pub pts_x: [f64; TRACK_N],
    pub pts_y: [f64; TRACK_N],
    pub tan_x: [f64; TRACK_N],
    pub tan_y: [f64; TRACK_N],
    pub norm_x: [f64; TRACK_N],
    pub norm_y: [f64; TRACK_N],
    pub curv: [f64; TRACK_N],
    pub target_speed: [f64; TRACK_N],
    pub total_len: f64,
    pub seg_len: f64,
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
    pub kerbs: [KerbSegment; MAX_KERBS],
    pub kerb_count: i32,
}

impl Default for TrackData {
    fn default() -> Self {
        Self {
            pts_x: [0.0; TRACK_N],
            pts_y: [0.0; TRACK_N],
            tan_x: [0.0; TRACK_N],
            tan_y: [0.0; TRACK_N],
            norm_x: [0.0; TRACK_N],
            norm_y: [0.0; TRACK_N],
            curv: [0.0; TRACK_N],
            target_speed: [0.0; TRACK_N],
            total_len: 0.0,
            seg_len: 20.0,
            min_x: 0.0,
            max_x: 0.0,
            min_y: 0.0,
            max_y: 0.0,
            kerbs: [KerbSegment::default(); MAX_KERBS],
            kerb_count: 0,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TrackQuery {
    pub seg_idx: i32,
    pub s: f64,
    pub cx: f64,
    pub cy: f64,
    pub tx: f64,
    pub ty: f64,
    pub nx: f64,
    pub ny: f64,
    pub lat: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CarCollisionBody {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub angle: f64,
    pub speed: f64,
    pub pit_phase: i32,
    pub is_player: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CollisionSparkEvent {
    pub hit_x: f64,
    pub hit_y: f64,
    pub strength: f64,
    pub involves_player: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CarRankEntry {
    pub s: f64,
    pub lap: i32,
    pub next_cp: i32,
    pub finished: i32,
    pub finish_rank: i32,
    pub progress: f64,
    pub rank: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SkidMark {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub alpha: f32,
    pub age: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
    pub color_id: f32,
}

#[cfg(not(target_arch = "wasm32"))]
unsafe extern "C" {
    // C: languages/c/track.c
    fn c_track_build(out: *mut TrackData, corner_fn: extern "C" fn(f64) -> f64);
    fn c_track_query(tr: *const TrackData, x: f64, y: f64, hint_idx: i32, out: *mut TrackQuery);
    fn c_track_sample_at_s(
        tr: *const TrackData,
        s: f64,
        lane_offset: f64,
        x: *mut f64,
        y: *mut f64,
        angle: *mut f64,
    );
    fn c_resolve_car_collisions(
        cars: *mut CarCollisionBody,
        count: i32,
        events: *mut CollisionSparkEvent,
        max_events: i32,
    ) -> i32;
    fn c_update_rankings(cars: *mut CarRankEntry, count: i32);

    // C++: languages/cpp/tires.cpp
    fn wearStep(wear: f64, speed: f64, steer: f64, water: f64, wet: i32, dt: f64) -> f64;
    fn tireGrip(water: f64, wear: f64, wet: i32) -> f64;

    // Assembly: languages/asm/gantry_fx_{aarch64,x86_64}.S
    fn asm_pack_gantry_lamps(red_mask: i32, green: i32) -> i32;
    fn asm_ordinal_suffix_idx(rank: i32) -> i32;
    fn asm_step_skids(skids: *mut SkidMark, count: i32, dt: f32);
    fn asm_step_particle(particle: *mut Particle, dt: f32, drag_mul: f32) -> i32;

    // Swift: languages/swift/Lane.swift
    fn laneOffset(s: f64) -> f64;
    fn stallStation(slot: i32) -> f64;
    fn serviceOffset(s: f64, slot: i32) -> f64;

    // Fortran: languages/fortran/engineer.f
    fn corner_(kappa: *const f64) -> f64;

    // Go: languages/go/replay.go
    fn franken_replay_reset();
    fn franken_replay_record(
        ms: i32,
        water: i32,
        flags: i32,
        raw_ptr: *const f64,
        force: i32,
    ) -> i32;
    fn franken_replay_seek(ms: i32, out_ptr: *mut f64) -> i32;
    fn franken_replay_mark(ms: i32, text: *const c_char) -> i32;
    fn franken_replay_event_count() -> i32;
    fn franken_replay_event_get(
        index: i32,
        ms_out: *mut i32,
        buf: *mut c_char,
        buf_cap: i32,
    ) -> i32;

    // Zig: languages/zig/synth.zig
    pub fn franken_synth_init(sample_rate: f32);
    pub fn franken_synth_set_muted(muted: u8);
    pub fn franken_synth_is_muted() -> u8;
    pub fn franken_synth_set_engine(speed_norm: f32, throttle_on: u8, slip_norm: f32);
    pub fn franken_synth_silence();
    pub fn franken_synth_crash(intensity: f32);
    pub fn franken_synth_tone(freq: f32, dur: f32, waveform: u8, delay: f32, gain: f32);
    pub fn franken_synth_mix(out_ptr: *mut f32, frames: usize, channels: usize);
}

#[cfg(not(target_arch = "wasm32"))]
extern "C" fn fortran_corner_trampoline(kappa: f64) -> f64 {
    fortran_corner_speed(kappa)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn fortran_corner_speed(kappa: f64) -> f64 {
    unsafe { corner_(&kappa) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn c_build_track() -> TrackData {
    let mut data = TrackData::default();
    unsafe { c_track_build(&mut data, fortran_corner_trampoline) };
    data
}

#[cfg(not(target_arch = "wasm32"))]
pub fn track_query(track: &TrackData, x: f64, y: f64, hint_idx: i32) -> TrackQuery {
    let mut q = TrackQuery::default();
    unsafe { c_track_query(track, x, y, hint_idx, &mut q) };
    q
}

#[cfg(not(target_arch = "wasm32"))]
pub fn track_sample_at_s(track: &TrackData, s: f64, lane_offset: f64) -> (f64, f64, f64) {
    let (mut x, mut y, mut angle) = (0.0, 0.0, 0.0);
    unsafe { c_track_sample_at_s(track, s, lane_offset, &mut x, &mut y, &mut angle) };
    (x, y, angle)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn resolve_car_collisions(cars: &mut [CarCollisionBody]) -> Vec<CollisionSparkEvent> {
    let mut events = [CollisionSparkEvent::default(); 16];
    let n = unsafe {
        c_resolve_car_collisions(cars.as_mut_ptr(), cars.len() as i32, events.as_mut_ptr(), 16)
    };
    events[..n.max(0) as usize].to_vec()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn update_rankings(cars: &mut [CarRankEntry]) {
    unsafe { c_update_rankings(cars.as_mut_ptr(), cars.len() as i32) };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn cpp_wear_step(wear: f64, speed: f64, steer: f64, water: f64, wet: bool, dt: f64) -> f64 {
    unsafe { wearStep(wear, speed, steer, water, i32::from(wet), dt) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn cpp_tire_grip(water: f64, wear: f64, wet: bool) -> f64 {
    unsafe { tireGrip(water, wear, i32::from(wet)) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn asm_pack_gantry(red_mask: i32, green: bool) -> (i32, bool) {
    let packed = unsafe { asm_pack_gantry_lamps(red_mask, i32::from(green)) };
    (packed & 7, (packed & 8) != 0)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn asm_ordinal(rank: i32) -> String {
    let suffix = match unsafe { asm_ordinal_suffix_idx(rank) } {
        0 => "st",
        1 => "nd",
        2 => "rd",
        _ => "th",
    };
    format!("{rank}{suffix}")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn asm_advance_skids(skids: &mut [SkidMark], dt: f32) {
    if !skids.is_empty() {
        unsafe { asm_step_skids(skids.as_mut_ptr(), skids.len() as i32, dt) };
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn asm_advance_particle(p: &mut Particle, dt: f32, drag_mul: f32) -> bool {
    unsafe { asm_step_particle(p, dt, drag_mul) != 0 }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn swift_lane_offset(s: f64) -> f64 {
    unsafe { laneOffset(s) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn swift_stall_station(slot: i32) -> f64 {
    unsafe { stallStation(slot) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn swift_service_offset(s: f64, slot: i32) -> f64 {
    unsafe { serviceOffset(s, slot) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn go_replay_reset() {
    unsafe { franken_replay_reset() };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn go_replay_record(ms: i32, water: i32, flags: i32, raw: &[f64; 16], force: bool) -> i32 {
    unsafe { franken_replay_record(ms, water, flags, raw.as_ptr(), i32::from(force)) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn go_replay_seek(ms: i32) -> Option<[f64; 19]> {
    let mut out = [0.0f64; 19];
    let ok = unsafe { franken_replay_seek(ms, out.as_mut_ptr()) };
    (ok != 0).then_some(out)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn go_replay_mark(ms: i32, text: &str) -> i32 {
    let cstr = CString::new(text).unwrap_or_else(|_| CString::new("").unwrap());
    unsafe { franken_replay_mark(ms, cstr.as_ptr()) }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn go_replay_events() -> Vec<(i32, String)> {
    let count = unsafe { franken_replay_event_count() }.max(0);
    let mut out = Vec::with_capacity(count as usize);
    let mut buf = [0u8; 256];
    for i in 0..count {
        let mut ms = 0i32;
        let len = unsafe {
            franken_replay_event_get(i, &mut ms, buf.as_mut_ptr().cast::<c_char>(), buf.len() as i32)
        };
        if len >= 0 {
            let text = unsafe { CStr::from_ptr(buf.as_ptr().cast::<c_char>()) }
                .to_string_lossy()
                .into_owned();
            out.push((ms, text));
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zig_synth_init(sample_rate: f32) {
    unsafe { franken_synth_init(sample_rate) };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zig_synth_set_muted(muted: bool) {
    unsafe { franken_synth_set_muted(u8::from(muted)) };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zig_synth_is_muted() -> bool {
    unsafe { franken_synth_is_muted() != 0 }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zig_synth_set_engine(speed_norm: f32, throttle_on: bool, slip_norm: f32) {
    unsafe { franken_synth_set_engine(speed_norm, u8::from(throttle_on), slip_norm) };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zig_synth_silence() {
    unsafe { franken_synth_silence() };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zig_synth_crash(intensity: f32) {
    unsafe { franken_synth_crash(intensity) };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zig_synth_tone(freq: f32, dur: f32, waveform: u8, delay: f32, gain: f32) {
    unsafe { franken_synth_tone(freq, dur, waveform, delay, gain) };
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zig_synth_mix(buf: &mut [f32], channels: usize) {
    if channels == 0 {
        return;
    }
    let frames = buf.len() / channels;
    unsafe { franken_synth_mix(buf.as_mut_ptr(), frames, channels) };
}

// Portable wasm32 fallback implementations (keeps secondary GH Pages build working cleanly)
#[cfg(target_arch = "wasm32")]
#[path = "wasm_fallbacks.rs"]
mod wasm_fallbacks;
#[cfg(target_arch = "wasm32")]
pub use wasm_fallbacks::*;
