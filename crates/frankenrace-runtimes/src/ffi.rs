//! Safe Rust FFI wrappers over the natively compiled C, C++, Assembly, Zig,
//! Swift, Go, and Fortran static libraries linked by `build.rs`.

#[cfg(not(target_arch = "wasm32"))]
use std::ffi::{CStr, CString};
#[cfg(not(target_arch = "wasm32"))]
use std::os::raw::c_char;

pub const TRACK_N: usize = 320;
pub const MAX_KERBS: usize = 640;
const MAX_COLLISION_EVENTS: usize = 16;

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
    pub ang_vel: f64,
    pub speed: f64,
    /// Half extents in world units.
    pub half_length: f64,
    pub half_width: f64,
    /// Signed distance forward from the CG to the box center, in world units.
    pub center_offset: f64,
    pub mass_kg: f64,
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
    pub fn franken_synth_set_tires_only(slip_norm: f32);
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
    let mut events = [CollisionSparkEvent::default(); MAX_COLLISION_EVENTS];
    let n = unsafe {
        c_resolve_car_collisions(
            cars.as_mut_ptr(),
            cars.len() as i32,
            events.as_mut_ptr(),
            MAX_COLLISION_EVENTS as i32,
        )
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
pub fn zig_synth_set_tires_only(slip_norm: f32) {
    unsafe { franken_synth_set_tires_only(slip_norm) };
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
#[cfg(any(target_arch = "wasm32", test))]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[path = "wasm_fallbacks.rs"]
mod wasm_fallbacks;
#[cfg(target_arch = "wasm32")]
pub use wasm_fallbacks::*;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod collision_tests {
    use super::*;

    fn body(x: f64, y: f64, mass_kg: f64) -> CarCollisionBody {
        CarCollisionBody {
            x,
            y,
            half_length: 25.0,
            half_width: 10.0,
            mass_kg,
            ..CarCollisionBody::default()
        }
    }

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
    }

    fn documented_c4(x: f64, y: f64, offset: f64) -> CarCollisionBody {
        // Chevrolet L101/L104/L105, with the project's 0.52 modeled front fraction.
        CarCollisionBody {
            x, y, mass_kg: 1460.0, half_length: 4.535 / 2.0,
            half_width: 1.796 / 2.0, center_offset: offset,
            ..CarCollisionBody::default()
        }
    }

    #[test]
    fn offset_box_bumper_front_rear_and_portable_agreement() {
        let c = (0.5 - 0.52) * 2.444 + (1.056 - 1.035) / 2.0;
        let (front, rear) = ((1.0 - 0.52) * 2.444 + 1.056, 0.52 * 2.444 + 1.035);
        close(front, 4.535 / 2.0 + c);
        close(rear, 4.535 / 2.0 - c);
        for (facing, gap, offset, expected) in [
            (0.0, 4.50, 0.0, true),
            (0.0, 4.50, c, false),
            (0.0, 2.0 * front - 0.01, c, true),
            (std::f64::consts::PI, 4.58, 0.0, false),
            (std::f64::consts::PI, 4.58, c, true),
            (std::f64::consts::PI, 2.0 * rear + 0.01, c, false),
        ] {
            let mut cars = [documented_c4(0.0, 0.0, offset), documented_c4(gap, 0.0, offset)];
            cars[0].angle = facing;
            cars[1].angle = facing + std::f64::consts::PI;
            cars[0].vx = 2.0;
            solve_with_parity(&mut cars);
            assert_eq!(cars[1].vx > 0.0, expected);
            close(cars[0].vx + cars[1].vx, 2.0);
            close(cars[0].ang_vel, 0.0);
            close(cars[1].ang_vel, 0.0);
        }

        // Same model and direction: its front and the other's rear sum to L.
        let mut cars = [documented_c4(0.0, 0.0, c), documented_c4(4.52, 0.0, c)];
        cars[0].vx = 2.0;
        solve_with_parity(&mut cars);
        assert!(cars[1].vx > 0.0);
    }

    #[test]
    fn offset_boxes_do_not_spin_in_a_symmetric_side_impact() {
        let c = (0.5 - 0.52) * 2.444 + (1.056 - 1.035) / 2.0;
        let m = 1460.0;
        let inertia = m * (4.535_f64.powi(2) + 1.796_f64.powi(2)) / 12.0;
        let j = (1.0 + 0.45) * 2.0 / (2.0 / m);
        for side in [-1.0, 1.0] {
            let mut cars = [documented_c4(0.0, 0.0, c), documented_c4(0.0, side * 1.78, c)];
            cars[0].vy = side * 2.0;
            solve_with_parity(&mut cars);
            close(cars[0].ang_vel, 0.0);
            close(cars[1].ang_vel, 0.0);
            close(cars[1].vy, side * j / m);
            close(cars[0].vy + cars[1].vy, side * 2.0);
            close(cars[0].ang_vel + cars[1].ang_vel, 0.0);
            let energy: f64 = cars.iter().map(|car| 0.5 * (m * (car.vx.powi(2) + car.vy.powi(2))
                + inertia * car.ang_vel.powi(2))).sum();
            assert!(energy <= 0.5 * m * 4.0);
        }
    }

    fn solve_with_parity(cars: &mut [CarCollisionBody]) -> Vec<CollisionSparkEvent> {
        let mut portable_cars = cars.to_vec();
        let portable_events = wasm_fallbacks::resolve_car_collisions(&mut portable_cars);
        let native_events = resolve_car_collisions(cars);
        for (native, portable) in cars.iter().zip(portable_cars) {
            close(native.x, portable.x);
            close(native.y, portable.y);
            close(native.vx, portable.vx);
            close(native.vy, portable.vy);
            close(native.speed, portable.speed);
            close(native.ang_vel, portable.ang_vel);
        }
        assert_eq!(native_events.len(), portable_events.len());
        for (native, portable) in native_events.iter().zip(portable_events) {
            close(native.hit_x, portable.hit_x);
            close(native.hit_y, portable.hit_y);
            close(native.strength, portable.strength);
            assert_eq!(native.involves_player, portable.involves_player);
        }
        native_events
    }

    #[test]
    fn car_collision_conserves_pair_momentum_and_ignores_remote_mass() {
        let mut a = body(-24.0, 0.0, 1000.0);
        let mut b = body(24.0, 0.0, 3000.0);
        a.vx = 80.0;
        a.vy = 5.0;
        b.vx = -20.0;
        b.vy = 5.0;
        a.is_player = 1;
        let mut pair = [a, b];
        let mut grid = [a, b, body(0.0, 1000.0, 100_000.0)];
        let events = solve_with_parity(&mut pair);
        solve_with_parity(&mut grid);
        let [a_after, b_after] = pair;
        close(
            a_after.mass_kg * a_after.vx + b_after.mass_kg * b_after.vx,
            20_000.0,
        );
        close(b_after.vx - a_after.vx, 45.0);
        close(a_after.vx, -28.75);
        close(b_after.vx, 16.25);
        close(a_after.vy, 5.0);
        close(b_after.vy, 5.0);
        close(a_after.speed, a_after.vx.hypot(5.0));
        close(b_after.speed, b_after.vx.hypot(5.0));
        close(a_after.ang_vel, 0.0);
        close(b_after.ang_vel, 0.0);
        close(a_after.x, -25.5);
        close(b_after.x, 24.5);
        close(a_after.vx, grid[0].vx);
        close(b_after.vx, grid[1].vx);
        close(grid[2].y, 1000.0);
        assert_eq!(events.len(), 1);
        close(events[0].hit_x, 0.0);
        close(events[0].hit_y, 0.0);
        close(events[0].strength, 100.0 / 280.0);
        assert_eq!(events[0].involves_player, 1);
    }

    fn momentum_and_energy(cars: &[CarCollisionBody]) -> (f64, f64, f64, f64) {
        let (mut px, mut py, mut angular, mut energy) = (0.0, 0.0, 0.0, 0.0);
        for car in cars {
            let mass = car.mass_kg;
            let inertia = mass * (car.half_length.powi(2) + car.half_width.powi(2)) / 3.0;
            px += mass * car.vx;
            py += mass * car.vy;
            angular += mass * (car.x * car.vy - car.y * car.vx) + inertia * car.ang_vel;
            energy +=
                0.5 * (mass * (car.vx.powi(2) + car.vy.powi(2)) + inertia * car.ang_vel.powi(2));
        }
        (px, py, angular, energy)
    }

    #[test]
    fn off_center_car_contact_spins_and_conserves_momentum() {
        let mut a = body(-24.0, 0.0, 1000.0);
        let mut b = body(24.0, 8.0, 2100.0);
        a.vx = 80.0;
        b.vx = -20.0;
        let (px, py, angular, energy) = momentum_and_energy(&[a, b]);
        let mut pair = [a, b];
        let events = solve_with_parity(&mut pair);
        let (final_px, final_py, final_angular, final_energy) = momentum_and_energy(&pair);
        close(final_px, px);
        close(final_py, py);
        close(final_angular, angular);
        assert!(final_energy < energy);
        assert!(pair.iter().all(|car| car.ang_vel > 0.0));
        assert_eq!(events.len(), 1);
        // Both faces rebound at the same rate, so both cars have the same
        // yaw rate. Equal torque/I fixes the resultant point across the face.
        close(pair[0].ang_vel, pair[1].ang_vel);
        close(events[0].hit_y, b.y * a.mass_kg / (a.mass_kg + b.mass_kg));
        for endpoint_y in [-2.0, 10.0] {
            let separation = pair[1].vx - pair[0].vx
                - pair[1].ang_vel * (endpoint_y - b.y)
                + pair[0].ang_vel * (endpoint_y - a.y);
            close(separation, 45.0);
        }

        let mut reversed = [b, a];
        solve_with_parity(&mut reversed);
        close(pair[0].ang_vel, reversed[1].ang_vel);
        close(pair[1].ang_vel, reversed[0].ang_vel);

        b.y = -b.y;
        let mut reflected = [a, b];
        solve_with_parity(&mut reflected);
        close(pair[0].ang_vel, -reflected[0].ang_vel);
        close(pair[1].ang_vel, -reflected[1].ang_vel);
    }

    #[test]
    fn yaw_can_close_contact_without_approaching_centers() {
        let mut a = body(-24.0, 0.0, 1000.0);
        let b = body(24.0, 8.0, 2100.0);
        a.ang_vel = -10.0;
        let (_, _, initial_angular, initial_energy) = momentum_and_energy(&[a, b]);
        let mut pair = [a, b];
        let events = solve_with_parity(&mut pair);
        assert_eq!(events.len(), 1);
        close(events[0].strength, 100.0 / 280.0);
        assert!(pair[0].vx < 0.0 && pair[1].vx > 0.0);
        let (px, py, angular, energy) = momentum_and_energy(&pair);
        close(px, 0.0);
        close(py, 0.0);
        close(angular, initial_angular);
        assert!(energy < initial_energy);
    }

    #[test]
    fn approaching_end_resolves_when_offset_face_midpoint_is_separating() {
        let mut a = CarCollisionBody {
            mass_kg: 1460.0,
            half_length: 2.15,
            half_width: 0.9,
            center_offset: -0.20,
            ang_vel: 1.0,
            ..CarCollisionBody::default()
        };
        let b = CarCollisionBody {
            y: 1.77,
            vy: -0.06,
            mass_kg: 1500.0,
            half_length: 2.20,
            center_offset: -0.16,
            ang_vel: 0.0,
            ..a
        };
        // Shared side face spans x=-2.35 to 1.95 m and midpoint x=-0.20.
        close(b.vy - a.vy + a.ang_vel * 0.20, 0.14);
        close(b.vy - a.vy - a.ang_vel * 1.95, -2.01);
        let (px, py, angular, energy) = momentum_and_energy(&[a, b]);
        let mut pair = [a, b];
        solve_with_parity(&mut pair);
        assert!(pair[0].ang_vel < a.ang_vel);
        assert!(pair[1].vy > b.vy);
        for x in [-2.35, 1.95] {
            let separation = pair[1].vy - pair[0].vy
                + x * (pair[1].ang_vel - pair[0].ang_vel);
            assert!(separation >= -1e-12);
        }
        let (after_px, after_py, after_angular, after_energy) = momentum_and_energy(&pair);
        close(after_px, px);
        close(after_py, py);
        close(after_angular, angular);
        assert!(after_energy < energy);

        a.center_offset = 0.0;
        let mut centered_pair = [
            a,
            CarCollisionBody {
                center_offset: 0.0,
                ..b
            },
        ];
        solve_with_parity(&mut centered_pair);
        assert!(centered_pair[1].vy > b.vy);
    }

    #[test]
    fn world_unit_contact_yields_si_angular_impulse() {
        let scale = 10.11;
        // Parallel 5 m by 2 m bodies overlap by 0.2 m in x. Simultaneous
        // rebound at both ends makes the yaw rates equal, placing the
        // resultant normal impulse at the inertia-weighted lateral point.
        let mut a = body(-2.4 * scale, 0.0, 1000.0);
        let mut b = body(2.4 * scale, 0.8 * scale, 2100.0);
        for body in [&mut a, &mut b] {
            body.half_length = 2.5 * scale;
            body.half_width = scale;
        }
        a.vx = 8.0 * scale;
        b.vx = -2.0 * scale;
        let mut pair = [a, b];
        solve_with_parity(&mut pair);

        let mut total_spin_impulse = 0.0;
        for (index, (after, before)) in pair.iter().zip([a, b]).enumerate() {
            let momentum_change_x_ns = before.mass_kg * (after.vx - before.vx) / scale;
            let center_of_pressure_y_m = 0.8 * a.mass_kg / (a.mass_kg + b.mass_kg);
            let car_y_m = if index == 0 { 0.0 } else { 0.8 };
            let contact_arm_y_m = center_of_pressure_y_m - car_y_m;
            let torque_impulse_nms = -contact_arm_y_m * momentum_change_x_ns;
            let inertia_kg_m2 = before.mass_kg * (25.0 + 4.0) / 12.0;
            let spin_impulse_nms = inertia_kg_m2 * (after.ang_vel - before.ang_vel);
            close(spin_impulse_nms, torque_impulse_nms);
            total_spin_impulse += spin_impulse_nms;
        }
        assert!(total_spin_impulse > 0.0);
    }

    #[test]
    fn angled_contact_clips_against_the_second_cars_face() {
        let mut a = body(0.0, 0.0, 1000.0);
        let mut b = body(35.0, 30.0, 1600.0);
        b.angle = std::f64::consts::FRAC_PI_4;
        a.vx = 40.0;
        a.vy = 40.0;
        let (_, _, initial_angular, initial_energy) = momentum_and_energy(&[a, b]);
        let mut pair = [a, b];
        let events = solve_with_parity(&mut pair);
        assert_eq!(events.len(), 1);
        assert!((20.0..30.0).contains(&events[0].hit_x));
        assert!((5.0..16.0).contains(&events[0].hit_y));
        assert!(pair[0].ang_vel < 0.0 && pair[1].ang_vel > 0.0);
        let (px, py, angular, energy) = momentum_and_energy(&pair);
        close(px, 40_000.0);
        close(py, 40_000.0);
        close(angular, initial_angular);
        assert!(energy < initial_energy);
    }

    #[test]
    fn car_collision_uses_length_width_and_heading() {
        let a = body(0.0, 0.0, 1000.0);
        let mut b = body(53.0, 0.0, 1000.0);
        b.half_length = 30.0;
        let mut long_pair = [a, b];
        solve_with_parity(&mut long_pair);
        close(long_pair[1].x - long_pair[0].x, 55.0);
        b.half_length = 12.0;
        let mut short_pair = [a, b];
        solve_with_parity(&mut short_pair);
        close(short_pair[1].x, 53.0);

        b.half_length = 25.0;
        b.half_width = 4.0;
        b.x = 0.0;
        b.y = 16.0;
        let mut narrow_pair = [a, b];
        solve_with_parity(&mut narrow_pair);
        close(narrow_pair[1].y, 16.0);
        b.angle = std::f64::consts::FRAC_PI_3;
        let mut angled_pair = [a, b];
        solve_with_parity(&mut angled_pair);
        assert!(angled_pair[1].y > 16.0);
        let separated = angled_pair;
        solve_with_parity(&mut angled_pair);
        close(angled_pair[0].x, separated[0].x);
        close(angled_pair[0].y, separated[0].y);
    }

    #[test]
    fn car_collision_separates_without_bounce_and_respects_pit_exclusion() {
        let mut a = body(0.0, 0.0, 1000.0);
        let mut b = body(0.0, 14.0, 1000.0);
        a.vy = -20.0;
        b.vy = 20.0;
        let mut separating_pair = [a, b];
        assert!(solve_with_parity(&mut separating_pair).is_empty());
        close(separating_pair[1].y - separating_pair[0].y, 20.0);
        close(separating_pair[0].vy, -20.0);
        close(separating_pair[1].vy, 20.0);

        b.y = 0.0;
        b.pit_phase = 2;
        let mut pit_pair = [a, b];
        assert!(solve_with_parity(&mut pit_pair).is_empty());
        close(pit_pair[0].y, 0.0);
        close(pit_pair[1].y, 0.0);
        close(pit_pair[0].vy, -20.0);
        close(pit_pair[1].vy, 20.0);
    }
}
