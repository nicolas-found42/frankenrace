//! Portable `wasm32-unknown-unknown` fallbacks for FFI symbols so the secondary
//! GitHub Pages Wasm build compiles cleanly alongside the native desktop build.

use super::{
    CarCollisionBody, CarRankEntry, CollisionSparkEvent, KerbSegment, MAX_COLLISION_EVENTS,
    MAX_KERBS, Particle, SkidMark, TRACK_N, TrackData, TrackQuery,
};
use std::cell::RefCell;
use std::f64::consts::{PI, TAU};

const CTRL_PTS: [[f64; 2]; 15] = [
    [80.0, 640.0],
    [560.0, 640.0],
    [980.0, 480.0],
    [1160.0, 100.0],
    [960.0, -240.0],
    [920.0, -580.0],
    [660.0, -850.0],
    [180.0, -880.0],
    [-140.0, -620.0],
    [-430.0, -480.0],
    [-820.0, -560.0],
    [-1120.0, -260.0],
    [-1120.0, 220.0],
    [-860.0, 560.0],
    [-460.0, 640.0],
];
const CP_INDICES: [i32; 6] = [0, 53, 107, 160, 213, 267];

fn norm_angle(mut a: f64) -> f64 {
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

pub fn fortran_corner_speed(kappa: f64) -> f64 {
    (610.0 / (1.0 + 155.0 * kappa.abs())).clamp(315.0, 595.0)
}

pub fn c_build_track() -> TrackData {
    let mut out = TrackData::default();
    let mut raw = Vec::with_capacity(600);
    for i in 0..15 {
        let p0 = CTRL_PTS[(i + 14) % 15];
        let p1 = CTRL_PTS[i];
        let p2 = CTRL_PTS[(i + 1) % 15];
        let p3 = CTRL_PTS[(i + 2) % 15];
        for s in 0..40 {
            let t = s as f64 / 40.0;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * (2.0 * p1[0]
                    + (-p0[0] + p2[0]) * t
                    + (2.0 * p0[0] - 5.0 * p1[0] + 4.0 * p2[0] - p3[0]) * t2
                    + (-p0[0] + 3.0 * p1[0] - 3.0 * p2[0] + p3[0]) * t3);
            let y = 0.5
                * (2.0 * p1[1]
                    + (-p0[1] + p2[1]) * t
                    + (2.0 * p0[1] - 5.0 * p1[1] + 4.0 * p2[1] - p3[1]) * t2
                    + (-p0[1] + 3.0 * p1[1] - 3.0 * p2[1] + p3[1]) * t3);
            raw.push([x, y]);
        }
    }
    let mut cum = vec![0.0; raw.len() + 1];
    for i in 0..raw.len() {
        let b = raw[(i + 1) % raw.len()];
        cum[i + 1] = cum[i] + (b[0] - raw[i][0]).hypot(b[1] - raw[i][1]);
    }
    out.total_len = cum[raw.len()];
    out.seg_len = out.total_len / TRACK_N as f64;
    let mut j = 0usize;
    for k in 0..TRACK_N {
        let target = (k as f64 / TRACK_N as f64) * out.total_len;
        while j < raw.len() - 1 && cum[j + 1] < target {
            j += 1;
        }
        let sl = cum[j + 1] - cum[j];
        let t = if sl > 0.0 { (target - cum[j]) / sl } else { 0.0 };
        let b = raw[(j + 1) % raw.len()];
        out.pts_x[k] = raw[j][0] + (b[0] - raw[j][0]) * t;
        out.pts_y[k] = raw[j][1] + (b[1] - raw[j][1]) * t;
    }
    for i in 0..TRACK_N {
        let prev = (i + TRACK_N - 1) % TRACK_N;
        let next = (i + 1) % TRACK_N;
        let dx = out.pts_x[next] - out.pts_x[prev];
        let dy = out.pts_y[next] - out.pts_y[prev];
        let len = dx.hypot(dy).max(1e-9);
        out.tan_x[i] = dx / len;
        out.tan_y[i] = dy / len;
        out.norm_x[i] = -out.tan_y[i];
        out.norm_y[i] = out.tan_x[i];
    }
    for i in 0..TRACK_N {
        let p = (i + TRACK_N - 2) % TRACK_N;
        let n = (i + 2) % TRACK_N;
        let da = norm_angle(
            out.tan_y[n].atan2(out.tan_x[n]) - out.tan_y[p].atan2(out.tan_x[p]),
        );
        out.curv[i] = da / (4.0 * out.seg_len);
    }
    for i in 0..TRACK_N {
        let mut max_c = 0.0f64;
        for k in -2isize..=6 {
            let idx = (i as isize + k).rem_euclid(TRACK_N as isize) as usize;
            max_c = max_c.max(out.curv[idx].abs());
        }
        out.target_speed[i] = fortran_corner_speed(max_c);
    }
    for _ in 0..2 {
        for i in (0..TRACK_N).rev() {
            let v = out.target_speed[(i + 1) % TRACK_N];
            out.target_speed[i] = out.target_speed[i].min((v * v + 2.0 * 520.0 * out.seg_len).sqrt());
        }
    }
    out.min_x = 1e9;
    out.max_x = -1e9;
    out.min_y = 1e9;
    out.max_y = -1e9;
    for i in 0..TRACK_N {
        out.min_x = out.min_x.min(out.pts_x[i]);
        out.max_x = out.max_x.max(out.pts_x[i]);
        out.min_y = out.min_y.min(out.pts_y[i]);
        out.max_y = out.max_y.max(out.pts_y[i]);
        if out.curv[i].abs() > 0.0017 && (out.kerb_count as usize) < MAX_KERBS {
            out.kerbs[out.kerb_count as usize] = KerbSegment {
                idx: i as i32,
                side: if out.curv[i] > 0.0 { 1 } else { -1 },
            };
            out.kerb_count += 1;
        }
        let cb = out.curv[(i + TRACK_N - 5) % TRACK_N];
        if cb.abs() > 0.0023 && (out.kerb_count as usize) < MAX_KERBS {
            out.kerbs[out.kerb_count as usize] = KerbSegment {
                idx: i as i32,
                side: if cb > 0.0 { -1 } else { 1 },
            };
            out.kerb_count += 1;
        }
    }
    out
}

pub fn track_query(tr: &TrackData, x: f64, y: f64, hint_idx: i32) -> TrackQuery {
    let mut best_i = 0usize;
    let mut best_t = 0.0;
    let mut best_d2 = 1e18;
    let search = |start: i32,
                  count: i32,
                  best_i: &mut usize,
                  best_t: &mut f64,
                  best_d2: &mut f64| {
        for step in 0..count {
            let i = (start + step).rem_euclid(TRACK_N as i32) as usize;
            let n = (i + 1) % TRACK_N;
            let abx = tr.pts_x[n] - tr.pts_x[i];
            let aby = tr.pts_y[n] - tr.pts_y[i];
            let ab2 = (abx * abx + aby * aby).max(1e-9);
            let t = (((x - tr.pts_x[i]) * abx + (y - tr.pts_y[i]) * aby) / ab2).clamp(0.0, 1.0);
            let cx = tr.pts_x[i] + abx * t;
            let cy = tr.pts_y[i] + aby * t;
            let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
            if d2 < *best_d2 {
                *best_d2 = d2;
                *best_i = i;
                *best_t = t;
            }
        }
    };
    if hint_idx >= 0 {
        search(hint_idx - 24, 49, &mut best_i, &mut best_t, &mut best_d2);
    }
    if best_d2 > 240.0 * 240.0 {
        search(0, TRACK_N as i32, &mut best_i, &mut best_t, &mut best_d2);
    }
    let n = (best_i + 1) % TRACK_N;
    let cx = tr.pts_x[best_i] + (tr.pts_x[n] - tr.pts_x[best_i]) * best_t;
    let cy = tr.pts_y[best_i] + (tr.pts_y[n] - tr.pts_y[best_i]) * best_t;
    let mut nx = tr.norm_x[best_i] + (tr.norm_x[n] - tr.norm_x[best_i]) * best_t;
    let mut ny = tr.norm_y[best_i] + (tr.norm_y[n] - tr.norm_y[best_i]) * best_t;
    let nl = nx.hypot(ny).max(1e-9);
    nx /= nl;
    ny /= nl;
    let mut s = best_i as f64 + best_t;
    if s >= TRACK_N as f64 {
        s -= TRACK_N as f64;
    }
    TrackQuery {
        seg_idx: best_i as i32,
        s,
        cx,
        cy,
        tx: ny,
        ty: -nx,
        nx,
        ny,
        lat: (x - cx) * nx + (y - cy) * ny,
    }
}

pub fn track_sample_at_s(tr: &TrackData, s: f64, lane_offset: f64) -> (f64, f64, f64) {
    let ws = s.rem_euclid(TRACK_N as f64);
    let i = (ws.floor() as usize) % TRACK_N;
    let t = ws - ws.floor();
    let i2 = (i + 1) % TRACK_N;
    let cx = tr.pts_x[i] + (tr.pts_x[i2] - tr.pts_x[i]) * t;
    let cy = tr.pts_y[i] + (tr.pts_y[i2] - tr.pts_y[i]) * t;
    let mut nx = tr.norm_x[i] + (tr.norm_x[i2] - tr.norm_x[i]) * t;
    let mut ny = tr.norm_y[i] + (tr.norm_y[i2] - tr.norm_y[i]) * t;
    let nl = nx.hypot(ny).max(1e-9);
    nx /= nl;
    ny /= nl;
    (cx + nx * lane_offset, cy + ny * lane_offset, (-nx).atan2(ny))
}

fn dot_axis(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn perpendicular_axis([x, y]: [f64; 2]) -> [f64; 2] {
    [-y, x]
}

fn projected_radius(body: &CarCollisionBody, forward: [f64; 2], axis: [f64; 2]) -> f64 {
    body.half_length * dot_axis(forward, axis).abs()
        + body.half_width * dot_axis(perpendicular_axis(forward), axis).abs()
}

fn clip_face(v0: f64, v1: f64, limit: f64, lo: &mut f64, hi: &mut f64) -> bool {
    if v0 <= limit && v1 <= limit {
        return true;
    }
    if v0 > limit && v1 > limit {
        return false;
    }
    let u = (limit - v0) / (v1 - v0);
    if v0 > limit {
        *lo = lo.max(u);
    } else {
        *hi = hi.min(u);
    }
    *lo <= *hi
}

// Match the midpoint of the clipped contact face in track.c.
fn contact_offset(
    reference: &CarCollisionBody,
    ref_forward: [f64; 2],
    incident: &CarCollisionBody,
    inc_forward: [f64; 2],
    delta: [f64; 2],
    normal: [f64; 2],
) -> [f64; 2] {
    let tangent = perpendicular_axis(normal);
    let inc_side = perpendicular_axis(inc_forward);
    let f_dot = dot_axis(inc_forward, normal);
    let s_dot = dot_axis(inc_side, normal);
    let (face_axis, edge, reach, edge_half, toward) = if f_dot.abs() >= s_dot.abs() {
        (
            inc_forward,
            inc_side,
            incident.half_length,
            incident.half_width,
            f_dot,
        )
    } else {
        (
            inc_side,
            inc_forward,
            incident.half_width,
            incident.half_length,
            s_dot,
        )
    };
    let reach = if toward > 0.0 { -reach } else { reach };
    let center = [
        delta[0] + reach * face_axis[0],
        delta[1] + reach * face_axis[1],
    ];
    let front = projected_radius(reference, ref_forward, normal);
    let side = projected_radius(reference, ref_forward, tangent);
    let center_n = dot_axis(center, normal);
    let edge_n = edge_half * dot_axis(edge, normal);
    let center_t = dot_axis(center, tangent);
    let edge_t = edge_half * dot_axis(edge, tangent);
    let (mut lo, mut hi) = (0.0, 1.0);
    let (hit_n, hit_t) = if clip_face(center_t - edge_t, center_t + edge_t, side, &mut lo, &mut hi)
        && clip_face(
            -center_t + edge_t,
            -center_t - edge_t,
            side,
            &mut lo,
            &mut hi,
        )
        && clip_face(
            center_n - edge_n,
            center_n + edge_n,
            front,
            &mut lo,
            &mut hi,
        ) {
        let u = lo + hi - 1.0;
        (0.5 * (front + center_n + u * edge_n), center_t + u * edge_t)
    } else {
        let t = dot_axis(delta, tangent);
        let span = projected_radius(incident, inc_forward, tangent);
        (
            0.5 * (front + dot_axis(delta, normal)
                - projected_radius(incident, inc_forward, normal)),
            0.5 * ((-side).max(t - span) + side.min(t + span)),
        )
    };
    [
        hit_n * normal[0] + hit_t * tangent[0],
        hit_n * normal[1] + hit_t * tangent[1],
    ]
}

fn inverse_inertia(body: &CarCollisionBody, inv_mass: f64) -> f64 {
    3.0 * inv_mass / (body.half_length.powi(2) + body.half_width.powi(2))
}

fn collidable(body: &CarCollisionBody) -> bool {
    body.pit_phase <= 1
        && body.half_length > 0.0
        && body.half_width > 0.0
        && body.mass_kg > 0.0
        && body.mass_kg.is_finite()
}

pub fn resolve_car_collisions(cars: &mut [CarCollisionBody]) -> Vec<CollisionSparkEvent> {
    let mut out = Vec::new();
    for i in 0..cars.len() {
        let (processed, remaining) = cars.split_at_mut(i + 1);
        let a = &mut processed[i];
        if !collidable(a) {
            continue;
        }
        let af = [a.angle.cos(), a.angle.sin()];
        for b in remaining {
            if !collidable(b) {
                continue;
            }
            let delta = [b.x - a.x, b.y - a.y];
            let reach = a.half_length + a.half_width + b.half_length + b.half_width;
            if delta[0].abs() >= reach || delta[1].abs() >= reach {
                continue;
            }

            let bf = [b.angle.cos(), b.angle.sin()];
            let axes = [af, perpendicular_axis(af), bf, perpendicular_axis(bf)];
            let mut normal = af;
            let rel_v = [b.vx - a.vx, b.vy - a.vy];
            let mut depth = f64::INFINITY;
            let mut reference_a = true;
            // Match the four face normals and minimum translation in track.c.
            for (k, axis) in axes.into_iter().enumerate() {
                let d = dot_axis(delta, axis);
                let a_radius = projected_radius(a, af, axis);
                let b_radius = projected_radius(b, bf, axis);
                let overlap = a_radius + b_radius - d.abs();
                if overlap < depth {
                    depth = overlap;
                    reference_a = k < 2;
                    normal = if d < 0.0 || (d == 0.0 && dot_axis(rel_v, axis) > 0.0) {
                        [-axis[0], -axis[1]]
                    } else {
                        axis
                    };
                }
                if depth <= 0.0 {
                    break;
                }
            }
            if depth <= 0.0 || !depth.is_finite() {
                continue;
            }

            let a_inv_mass = 1.0 / a.mass_kg;
            let b_inv_mass = 1.0 / b.mass_kg;
            let inv_mass_sum = a_inv_mass + b_inv_mass;
            let [nx, ny] = normal;
            let r_a = if reference_a {
                contact_offset(a, af, b, bf, delta, normal)
            } else {
                let r = contact_offset(b, bf, a, af, [-delta[0], -delta[1]], [-nx, -ny]);
                [delta[0] + r[0], delta[1] + r[1]]
            };
            let r_b = [r_a[0] - delta[0], r_a[1] - delta[1]];
            let lever_a = dot_axis(perpendicular_axis(r_a), normal);
            let lever_b = dot_axis(perpendicular_axis(r_b), normal);
            let rel_vn = dot_axis(rel_v, normal) + b.ang_vel * lever_b - a.ang_vel * lever_a;
            let strength = (-rel_vn / 280.0).clamp(0.0, 1.0);
            if strength > 0.12 && out.len() < MAX_COLLISION_EVENTS {
                out.push(CollisionSparkEvent {
                    hit_x: a.x + r_a[0],
                    hit_y: a.y + r_a[1],
                    strength,
                    involves_player: i32::from(a.is_player != 0 || b.is_player != 0),
                });
            }

            let correction = depth / inv_mass_sum;
            a.x -= nx * (correction * a_inv_mass);
            a.y -= ny * (correction * a_inv_mass);
            b.x += nx * (correction * b_inv_mass);
            b.y += ny * (correction * b_inv_mass);

            if rel_vn >= 0.0 {
                continue;
            }
            const RESTITUTION: f64 = 0.45;
            let a_inv_inertia = inverse_inertia(a, a_inv_mass);
            let b_inv_inertia = inverse_inertia(b, b_inv_mass);
            let inv_effective_mass =
                inv_mass_sum + lever_a.powi(2) * a_inv_inertia + lever_b.powi(2) * b_inv_inertia;
            let impulse = -(1.0 + RESTITUTION) * rel_vn / inv_effective_mass;
            a.ang_vel -= impulse * lever_a * a_inv_inertia;
            b.ang_vel += impulse * lever_b * b_inv_inertia;
            a.vx -= nx * (impulse * a_inv_mass);
            a.vy -= ny * (impulse * a_inv_mass);
            b.vx += nx * (impulse * b_inv_mass);
            b.vy += ny * (impulse * b_inv_mass);
            a.speed = a.vx.hypot(a.vy);
            b.speed = b.vx.hypot(b.vy);
        }
    }
    out
}

pub fn update_rankings(cars: &mut [CarRankEntry]) {
    for c in cars.iter_mut() {
        if c.finished != 0 {
            c.progress = 10000.0 - c.finish_rank as f64;
        } else {
            let cleared = (c.lap - 1) * 6 + (if c.next_cp == 0 { 6 } else { c.next_cp } - 1);
            let prev = CP_INDICES[((c.next_cp + 5) % 6) as usize];
            let next = CP_INDICES[(c.next_cp % 6) as usize];
            let mut span = (next - prev + TRACK_N as i32) % TRACK_N as i32;
            if span == 0 {
                span = 53;
            }
            let mut d = (c.s - prev as f64).rem_euclid(TRACK_N as f64);
            if d > TRACK_N as f64 * 0.65 {
                d -= TRACK_N as f64;
            }
            c.progress = cleared as f64 + (d / span as f64).clamp(-0.49, 0.999);
        }
    }
    let mut order: Vec<usize> = (0..cars.len()).collect();
    order.sort_by(|&a, &b| cars[b].progress.total_cmp(&cars[a].progress));
    for (r, idx) in order.into_iter().enumerate() {
        cars[idx].rank = (r + 1) as i32;
    }
}

pub fn cpp_wear_step(wear: f64, speed: f64, steer: f64, water: f64, wet: bool, dt: f64) -> f64 {
    (wear
        + dt * speed / 620.0
            * (0.003 + 0.003 * steer.abs())
            * if wet { 1.8 - water } else { 1.0 })
    .clamp(0.0, 1.0)
}

pub fn cpp_tire_grip(water: f64, wear: f64, wet: bool) -> f64 {
    let comp = if wet {
        0.90 + 0.095 * water
    } else {
        1.0 - 0.39 * water
    };
    (comp * (1.0 - 0.13 * wear)).clamp(0.53, 1.02)
}

pub fn asm_pack_gantry(red_mask: i32, green: bool) -> (i32, bool) {
    ((red_mask & 7).count_ones() as i32, green)
}

pub fn asm_ordinal(rank: i32) -> String {
    let s = match rank {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    };
    format!("{rank}{s}")
}

pub fn asm_advance_skids(skids: &mut [SkidMark], dt: f32) {
    for s in skids {
        if s.alpha > 0.0 {
            s.age += dt;
            if s.age > 5.0 {
                s.alpha = (s.alpha - dt * 0.11).max(0.0);
            }
        }
    }
}

pub fn asm_advance_particle(p: &mut Particle, dt: f32, drag_mul: f32) -> bool {
    p.life -= dt;
    if p.life <= 0.0 {
        return false;
    }
    p.x += p.vx * dt;
    p.y += p.vy * dt;
    p.vx *= drag_mul;
    p.vy *= drag_mul;
    p.size += dt * 7.0;
    true
}

fn smooth(x: f64) -> f64 {
    let u = x.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

pub fn swift_lane_offset(s: f64) -> f64 {
    let t = if s < 12.0 { s + 320.0 } else { s };
    153.0 * smooth((t - 260.0) / 24.0) * smooth((330.0 - t) / 25.0)
}

pub fn swift_stall_station(slot: i32) -> f64 {
    285.25 + 5.7 * slot as f64
}

pub fn swift_service_offset(s: f64, slot: i32) -> f64 {
    let bx = swift_stall_station(slot);
    swift_lane_offset(s) + 64.0 * smooth((s - bx + 4.8) / 4.8) * smooth((bx + 4.5 - s) / 4.5)
}

type ReplayFrames = Vec<(i32, i32, i32, [f64; 16])>;
type ReplayEvents = Vec<(i32, String)>;

thread_local! {
    static REPLAY: RefCell<(ReplayFrames, ReplayEvents)> = const { RefCell::new((Vec::new(), Vec::new())) };
    static MUTED: RefCell<bool> = const { RefCell::new(false) };
}

pub fn go_replay_reset() {
    REPLAY.with(|r| {
        let mut r = r.borrow_mut();
        r.0.clear();
        r.1.clear();
    });
}

pub fn go_replay_record(ms: i32, water: i32, flags: i32, raw: &[f64; 16], _force: bool) -> i32 {
    REPLAY.with(|r| {
        let mut r = r.borrow_mut();
        r.0.push((ms, water, flags, *raw));
        r.0.len() as i32
    })
}

pub fn go_replay_seek(ms: i32) -> Option<[f64; 19]> {
    REPLAY.with(|r| {
        let r = r.borrow();
        let f = r.0.iter().rfind(|x| x.0 <= ms).or_else(|| r.0.first())?;
        let mut out = [0.0; 19];
        out[0] = f.0 as f64;
        out[1] = f.1 as f64;
        out[2] = f.2 as f64;
        out[3..19].copy_from_slice(&f.3);
        Some(out)
    })
}

pub fn go_replay_mark(ms: i32, text: &str) -> i32 {
    REPLAY.with(|r| {
        let mut r = r.borrow_mut();
        r.1.push((ms, text.to_string()));
        r.1.len() as i32
    })
}

pub fn go_replay_events() -> Vec<(i32, String)> {
    REPLAY.with(|r| r.borrow().1.clone())
}

pub fn zig_synth_init(_sr: f32) {}
pub fn zig_synth_set_muted(m: bool) {
    MUTED.with(|x| *x.borrow_mut() = m);
}
pub fn zig_synth_is_muted() -> bool {
    MUTED.with(|x| *x.borrow())
}
pub fn zig_synth_set_engine(_s: f32, _t: bool, _sl: f32) {}
pub fn zig_synth_set_tires_only(_sl: f32) {}
pub fn zig_synth_silence() {}
pub fn zig_synth_crash(_i: f32) {}
pub fn zig_synth_tone(_f: f32, _d: f32, _w: u8, _dl: f32, _g: f32) {}
pub fn zig_synth_mix(buf: &mut [f32], _channels: usize) {
    buf.fill(0.0);
}
