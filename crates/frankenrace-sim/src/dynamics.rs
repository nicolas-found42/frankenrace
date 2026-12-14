use crate::car_catalog::WORLD_UNITS_PER_METER;
use crate::chassis_suspension::{
    BodyAttitude, FL, FR, RL, RR, wheel_body_positions,
    wheel_dynamic_camber_rad, wheel_steer_angles,
};
use crate::driveline::{
    WHEEL_SLIP_SOFT_SPEED, split_axle_torque, step_awd_front_fraction, step_turbo_boost,
    step_wheel_with_compound,
};
use crate::motorcycle::step_lean;
use crate::tire::{OPTIMAL_TIRE_TEMP_C, step_tire_temp, wet_weather_grip_factor};
use crate::types::CarState;
use crate::vehicle::{CvtRange, RunningGear};
use std::f64::consts::{PI, TAU};

const GRAVITY: f64 = 9.81;
const AIR_DENSITY: f64 = 1.225;
const MAX_SUBSTEP_S: f64 = 1.0 / 240.0;

pub(crate) fn chassis_substeps(dt: f64) -> usize {
    (dt / MAX_SUBSTEP_S).next_down().ceil().max(1.0) as usize
}
pub(crate) fn vehicle_substeps(dt: f64, spec: &RunningGear) -> usize {
    spec.forza.map_or_else(
        || chassis_substeps(dt),
        |f| (dt * f.hz).next_down().ceil().max(1.) as usize,
    )
}
const SLIP_SOFT_SPEED: f64 = 2.0;
/// Default maximum virtual axle-center steering angle.
pub const STEER_LIMIT_RAD: f64 = 0.46;
const FRONT_BRAKE_FRACTION: f64 = 0.63;
const IDLE_RPM: f64 = 850.0;

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct AxleForces {
    /// Normal force on both tires of this axle, in newtons.
    pub load_n: f64,
    /// Aerodynamic contribution before the tire-contact constraint, positive down.
    pub aero_load_n: f64,
    /// Realized tire forces along the steered wheel axes, in newtons.
    pub longitudinal_n: f64,
    pub lateral_n: f64,
}

/// Per-corner 4-wheel contact patch state and forces (`FL`, `FR`, `RL`, `RR`).
#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct WheelForces {
    pub load_n: f64,
    pub longitudinal_n: f64,
    pub lateral_n: f64,
    pub slip_angle_rad: f64,
    pub slip_ratio: f64,
    pub omega_rad_s: f64,
    pub camber_rad: f64,
    pub steer_rad: f64,
    pub temp_c: f64,
    pub susp_travel_m: f64,
    pub abs_active: bool,
    pub locked: bool,
    pub on_grass: bool,
    pub on_curb: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DynamicsState {
    pub rpm: f64,
    pub gear: usize,
    /// Active Drive variator input/output ratio, before final drive. Dimensionless.
    pub cvt_ratio: Option<f64>,
    /// Selected shaft-to-wheel reduction, including the final drive.
    pub selected_overall_ratio: Option<f64>,
    /// Shaft speed the wheels imply with the clutch locked, before RPM limiting.
    pub wheel_implied_input_rpm: Option<f64>,
    pub reverse_selected: bool,
    pub ax_mps2: f64,
    pub ay_mps2: f64,
    /// Grade gravity projected along the horizontal body-forward axis (m/s²).
    pub gravity_body_long_mps2: f64,
    /// Track station used for the most recent chassis step, before motion and contacts.
    pub road_station: Option<f64>,
    pub lean_rad: f64,
    pub front_slip_rad: f64,
    pub rear_slip_rad: f64,
    /// Active rear-axle steer angle in radians (positive turns left, matching front `wheel_angle`).
    pub rear_wheel_angle_rad: f64,
    pub front_axle: AxleForces,
    pub rear_axle: AxleForces,
    /// Four-corner wheel forces and rotational/thermal states `[FL, FR, RL, RR]`.
    pub wheels: [WheelForces; 4],
    /// Sprung-body dynamic roll, pitch, and heave state.
    pub attitude: BodyAttitude,
    /// Normalized turbocharger boost buildup (`0.0..=1.0`).
    pub turbo_boost: f64,
    /// Active front axle torque share (`front_drive_fraction`, updated by dynamic AWD).
    pub active_front_drive_fraction: f64,
    /// Net LSD/AYC torque transferred from left to right wheel `[front_nm, rear_nm]`.
    pub lsd_transfer_nm: [f64; 2],
    /// True while player Traction Control System is trimming driven-wheel torque.
    pub tcs_active: bool,
    /// True while player Active Stability Management is stabilizing oversteer.
    pub asm_active: bool,
    /// Longitudinal force requested by the driveline before tire limits or brakes.
    pub drive_request_n: f64,
    /// World X/Y velocity (m/s) and yaw rate (rad/s) immediately before contact resolution.
    pub pre_contact_velocity: [f64; 3],
    /// Frame sum of contact-only world Δv (m/s) and Δyaw rate (rad/s).
    pub frame_contact_velocity_delta: Option<[f64; 3]>,
    pub(crate) wall_strike: Option<crate::barrier_impact::WallStrike>,
    shift_remaining_s: f64,
    shift_cooldown_s: f64,
    load_acceleration: f64,
    load_lat_acceleration: f64,
    prev_road_heights_m: [f64; 4],
    prev_road_velocities_mps: [f64; 4],
    road_heights_initialized: bool,
    wheels_initialized: bool,
}

impl DynamicsState {
    /// Seeds stationary grid tires to ambient track/weather temperature while marking wheels initialized.
    pub fn seed_ambient_tires(&mut self, temp_c: f64, front_drive_fraction: f64) {
        for w in &mut self.wheels {
            w.temp_c = temp_c;
            w.omega_rad_s = 0.0;
        }
        self.active_front_drive_fraction = front_drive_fraction;
        self.wheels_initialized = true;
    }
}

/// Advances the chassis in SI units while keeping CarState in track world units.
pub fn advance(
    car: &mut CarState,
    spec: &RunningGear,
    grip: f64,
    on_grass: bool,
    draft: f64,
    speed_limit_mps: f64,
    dt: f64,
) {
    advance_on_road(car, spec, Road::new(grip, on_grass, draft, speed_limit_mps, [0.0; 2]), dt);
}

/// Record each solver step on the same dry, level surface used for offline replays.
pub fn trace_flat_road(
    car: &mut CarState,
    spec: &RunningGear,
    dt: f64,
) -> Vec<crate::SubstepTrace> {
    let mut steps = Vec::new();
    let road = Road::new(1., false, 0., f64::INFINITY, [0.; 2]);
    advance_on_road_with_trace(
        car,
        spec,
        road,
        dt,
        ShiftPolicy::Automatic,
        Some(&mut steps),
    );
    steps
}

/// Advances a named-gear rolling test with an already engaged conventional clutch.
/// Returns false when the car cannot enter or continue the test above modeled idle.
pub fn advance_recovery(car: &mut CarState, spec: &RunningGear, dt: f64) -> bool {
    let gear = car.dynamics.gear;
    if !dt.is_finite()
        || dt <= 0.0
        || spec.cvt.is_some()
        || spec.hybrid.is_some()
        || spec.electric_drive
        || spec.is_motorcycle
        || car.dynamics.reverse_selected
        || !(1..=spec.gear_count.min(spec.gears.len())).contains(&gear)
    {
        return false;
    }
    let (sin, cos) = car.angle.sin_cos();
    let speed_mps = (car.vx * cos + car.vy * sin) / WORLD_UNITS_PER_METER;
    let wheel_implied_rpm =
        60.0 * speed_mps * spec.fixed_drive_ratio(gear - 1) / (TAU * spec.tire_radius_m);
    if !wheel_implied_rpm.is_finite() || wheel_implied_rpm < idle_rpm(spec) {
        return false;
    }
    advance_on_road_with_policy(
        car,
        spec,
        Road::new(1.0, false, 0.0, f64::INFINITY, [0.0; 2]),
        dt,
        ShiftPolicy::LimitOnly,
    );
    true
}

pub(crate) fn advance_on_road(
    car: &mut CarState,
    spec: &RunningGear,
    road: Road,
    dt: f64,
) {
    advance_on_road_with_trace(car, spec, road, dt, ShiftPolicy::Automatic, None);
}

pub(crate) fn advance_on_road_with_trace(
    car: &mut CarState,
    spec: &RunningGear,
    road: Road,
    dt: f64,
    shift_policy: ShiftPolicy,
    mut trace_out: Option<&mut Vec<crate::lab_trace::SubstepTrace>>,
) {
    if dt <= 0.0 || !dt.is_finite() {
        return;
    }

    let steps = vehicle_substeps(dt, spec);
    let step_s = dt / steps as f64;
    let mut motion = Motion {
        vx: car.vx / WORLD_UNITS_PER_METER,
        vy: car.vy / WORLD_UNITS_PER_METER,
        heading: car.angle,
        yaw_rate: car.ang_vel,
    };
    let mut state = car.dynamics;
    let reverse_blocked = !spec.has_powered_reverse() && state.reverse_selected;
    if reverse_blocked {
        state.reverse_selected = false;
    }
    if !spec.is_motorcycle {
        state.lean_rad = 0.0;
    }
    let pedals = Pedals {
        throttle: if reverse_blocked {
            0.0
        } else {
            car.throttle.clamp(0.0, 1.0)
        },
        brake: car.brake.clamp(0.0, 1.0),
        handbrake: car.handbrake,
        shift_policy,
    };
    let steer_target = car.steer.clamp(-1.0, 1.0) * spec.steering_lock_rad;
    for substep_idx in 0..steps {
        let delta = steer_target - car.wheel_angle;
        car.wheel_angle += if let Some(rate) = spec.forza.and_then(|f| f.steer_rate) {
            let max = rate * step_s;
            delta.clamp(-max, max)
        } else {
            delta * -(-15.0 * step_s).exp_m1()
        };
        let mut sub_trace = crate::lab_trace::SubstepTrace {
            substep_idx: substep_idx as u32,
            dt_s: step_s,
            ..Default::default()
        };
        step_chassis_with_trace(
            &mut motion,
            &mut state,
            spec,
            car.wheel_angle,
            pedals,
            road,
            step_s,
            trace_out.as_ref().map(|_| &mut sub_trace),
        );
        if let Some(vec) = trace_out.as_deref_mut() {
            vec.push(sub_trace);
        }
        if spec.is_motorcycle {
            state.lean_rad = step_lean(state.lean_rad, state.ay_mps2, GRAVITY, step_s);
        }
        car.x += motion.vx * WORLD_UNITS_PER_METER * step_s;
        car.y += motion.vy * WORLD_UNITS_PER_METER * step_s;
    }

    state.pre_contact_velocity = [motion.vx, motion.vy, motion.yaw_rate];
    state.frame_contact_velocity_delta = None;
    car.dynamics = state;
    car.angle = motion.heading;
    car.ang_vel = motion.yaw_rate;
    car.vx = motion.vx * WORLD_UNITS_PER_METER;
    car.vy = motion.vy * WORLD_UNITS_PER_METER;
    car.speed = car.vx.hypot(car.vy);
    let (sin, cos) = car.angle.sin_cos();
    car.v_fwd = car.vx * cos + car.vy * sin;
    car.v_lat = -car.vx * sin + car.vy * cos;
    car.braking_visual = pedals.brake > 0.0 || pedals.handbrake;
}

#[derive(Clone, Copy, Default)]
pub(crate) enum ShiftPolicy {
    #[default]
    Automatic,
    LimitOnly,
}

fn advance_on_road_with_policy(
    car: &mut CarState,
    spec: &RunningGear,
    road: Road,
    dt: f64,
    shift_policy: ShiftPolicy,
) {
    advance_on_road_with_trace(car, spec, road, dt, shift_policy, None);
}

struct Motion {
    vx: f64,
    vy: f64,
    heading: f64,
    yaw_rate: f64,
}

#[derive(Clone, Copy, Default)]
struct Pedals {
    throttle: f64,
    brake: f64,
    handbrake: bool,
    shift_policy: ShiftPolicy,
}

/// Per-corner track surface sample `[FL, FR, RL, RR]` enabling split-μ braking yaw
/// and single-side curb strikes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CornerSurface {
    pub on_grass: bool,
    pub on_curb: bool,
    /// Surface friction multiplier relative to dry tarmac (`1.0` tarmac, `~0.90` curb, `grass_grip_scale` grass).
    pub grip_multiplier: f64,
    /// Rolling resistance multiplier (`1.0` tarmac, `1.25` curb, `3.0` grass).
    pub rolling_multiplier: f64,
    /// Vertical curb-rumble excitation acceleration (m/s²).
    pub curb_bump_mps2: f64,
    /// Per-wheel ground vertical displacement relative to car-center elevation (m, +up).
    pub road_height_m: f64,
    pub surface_id: u32,
    pub water_depth_mm: f64,
}

impl Default for CornerSurface {
    fn default() -> Self {
        Self {
            on_grass: false,
            on_curb: false,
            grip_multiplier: 1.0,
            rolling_multiplier: 1.0,
            curb_bump_mps2: 0.0,
            road_height_m: 0.0,
            surface_id: 17,
            water_depth_mm: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Road {
    grip: f64,
    base_grip: f64,
    on_grass: bool,
    rolling_multiplier: f64,
    draft: crate::forza::aero::Draft,
    speed_limit_mps: f64,
    gradient: [f64; 2],
    water: f64,
    wet_compound: bool,
    corners: Option<[CornerSurface; 4]>,
    pub(crate) water_depth_mm: f64,
    pub(crate) crosswind_world_mps: [f64; 2],
}

impl Road {
    /// `gradient` is signed rise per horizontal meter on the world X/Y axes.
    pub(crate) fn new(
        grip: f64,
        on_grass: bool,
        draft: impl Into<crate::forza::aero::Draft>,
        speed_limit_mps: f64,
        gradient: [f64; 2],
    ) -> Self {
        let base_grip = grip.max(0.0);
        Self {
            grip: base_grip * if on_grass { 0.53 } else { 1.0 },
            base_grip,
            on_grass,
            rolling_multiplier: if on_grass { 3.0 } else { 1.0 },
            draft: draft.into(),
            speed_limit_mps,
            gradient,
            water: 0.0,
            wet_compound: false,
            corners: None,
            water_depth_mm: 0.0,
            crosswind_world_mps: [0.0; 2],
        }
    }

    pub(crate) fn with_weather(mut self, water: f64, wet_compound: bool) -> Self {
        self.water = water.clamp(0.0, 1.0);
        self.wet_compound = wet_compound;
        self
    }

    pub(crate) fn with_corners(mut self, corners: [CornerSurface; 4]) -> Self {
        self.corners = Some(corners);
        self
    }

    pub(crate) fn with_wind_and_depth(mut self, wind_world_mps: [f64; 2], water_depth_mm: f64) -> Self {
        self.crosswind_world_mps = wind_world_mps;
        self.water_depth_mm = water_depth_mm.max(0.0);
        self
    }
}

fn scale_along_grade([x, y]: [f64; 2], [grade_x, grade_y]: [f64; 2], factor: f64) -> [f64; 2] {
    let along_grade = (x * grade_x + y * grade_y) * factor;
    [x + grade_x * along_grade, y + grade_y * along_grade]
}

#[cfg(test)]
fn step_chassis(
    motion: &mut Motion,
    state: &mut DynamicsState,
    spec: &RunningGear,
    steer: f64,
    pedals: Pedals,
    road: Road,
    dt: f64,
) {
    step_chassis_with_trace(motion, state, spec, steer, pedals, road, dt, None);
}

#[allow(clippy::too_many_arguments)]
fn step_chassis_with_trace(
    motion: &mut Motion,
    state: &mut DynamicsState,
    spec: &RunningGear,
    steer: f64,
    pedals: Pedals,
    road: Road,
    dt: f64,
    trace_out: Option<&mut crate::lab_trace::SubstepTrace>,
) {
    let mass = spec.operating_mass_kg();
    let weight = mass * GRAVITY;
    let [grade_x, grade_y] = road.gradient;
    let normal_fraction = 1.0 / (1.0 + grade_x * grade_x + grade_y * grade_y).sqrt();
    // Project gravity onto the road plane, keeping horizontal components for
    // world-space integration. Its normal component supplies static tire load.
    let gravity_x = -GRAVITY * grade_x * normal_fraction.powi(2);
    let gravity_y = -GRAVITY * grade_y * normal_fraction.powi(2);
    let front_arm = spec.wheelbase_m * (1.0 - spec.front_weight);
    let rear_arm = spec.wheelbase_m * spec.front_weight;
    let inertia = spec.yaw_inertia_kg_m2();
    let (sin, cos) = motion.heading.sin_cos();
    let gravity_u = cos * gravity_x + sin * gravity_y;
    let gravity_v = -sin * gravity_x + cos * gravity_y;
    // Speed along the slope runs on the road plane. The perpendicular speed is
    // already horizontal. Stretch along grade before evaluating tire slip.
    let [road_vx, road_vy] = scale_along_grade(
        [motion.vx, motion.vy], road.gradient, normal_fraction / (1.0 + normal_fraction),
    );
    let u = cos * road_vx + sin * road_vy;
    let v = -sin * road_vx + cos * road_vy;
    let (steer_sin, steer_cos) = steer.sin_cos();
    let speed = u.hypot(v);
    let brake_mu = spec.service_brake_mu.unwrap_or(spec.tire_mu);
    let service_grip = spec
        .forza
        .and_then(|f| f.high_speed_brake_mu)
        .map_or(brake_mu, |high| {
            crate::forza::service_grip(brake_mu, high, speed)
        });
    let rear_steer = spec
        .rear_steering
        .map_or(0.0, |law| law.rear_angle_rad(steer, spec.steering_lock_rad, speed));
    state.rear_wheel_angle_rad = rear_steer;
    let (rear_sin, rear_cos) = if rear_steer == 0.0 {
        (0.0, 1.0)
    } else {
        rear_steer.sin_cos()
    };
    let front_v = v + front_arm * motion.yaw_rate;
    let rear_v = v - rear_arm * motion.yaw_rate;
    let front_long = u * steer_cos + front_v * steer_sin;
    let front_lat = -u * steer_sin + front_v * steer_cos;
    let front_slip = front_lat.atan2(front_long.hypot(SLIP_SOFT_SPEED));
    let rear_long = u * rear_cos + rear_v * rear_sin;
    let rear_lat = -u * rear_sin + rear_v * rear_cos;
    let rear_slip = rear_lat.atan2(rear_long.hypot(SLIP_SOFT_SPEED));
    let direction = if state.reverse_selected { -1.0 } else { 1.0 };
    let forward_speed = direction * (cos * motion.vx + sin * motion.vy);

    let limiter = if road.speed_limit_mps.is_finite() {
        ((road.speed_limit_mps - forward_speed) / 2.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let throttle = pedals.throttle * limiter;
    let active_front_share = if state.wheels_initialized {
        state.active_front_drive_fraction
    } else {
        spec.front_drive_fraction
    };
    let driven_speed = rear_long + active_front_share * (front_long - rear_long);
    let (engine_force, mut driveline_trace) = drive_force_with_policy_detailed(
        state, spec, driven_speed, throttle, dt, u, pedals.shift_policy,
    );
    let limiter_brake = ((forward_speed - road.speed_limit_mps) * 0.16).clamp(0.0, 1.0);
    driveline_trace.limiter_throttle = limiter;
    driveline_trace.limiter_brake = limiter_brake;
    let (front_brake, rear_brake) =
        brake_force_limits(pedals, limiter_brake, weight, spec.brake_force_caps_n);
    let static_load = weight * normal_fraction;
    let active_wing_deploy = if spec.active_wing_rear_area_m2 > 0.0 {
        ((speed - 27.78) / 8.33).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let eff_susp = spec.effective_suspension();
    let nominal_rh = 0.5 * (eff_susp.ride_height_front_m + eff_susp.ride_height_rear_m);
    let dynamic_rh = (nominal_rh - state.attitude.heave_m).max(0.025);
    let ground_effect = if nominal_rh < 0.12 && nominal_rh > 0.02 {
        (nominal_rh / dynamic_rh).sqrt().clamp(0.92, 1.25)
    } else {
        1.0
    };
    let active_rear_aero =
        aero_load(spec.active_wing_rear_area_m2 * active_wing_deploy, speed) * ground_effect;
    let fan_front = 0.45 * spec.fan_downforce_n;
    let fan_rear = spec.fan_downforce_n - fan_front;
    let base_aero = aero_load(spec.lift_area_m2, speed) * ground_effect;
    let (front_aero, rear_aero) = if let Some([front_area, rear_area]) = spec.axle_lift_area_m2 {
        (
            aero_load(front_area, speed) * ground_effect,
            aero_load(rear_area, speed) * ground_effect + active_rear_aero,
        )
    } else {
        (
            base_aero * spec.front_weight,
            base_aero * (1.0 - spec.front_weight) + active_rear_aero,
        )
    };
    let front_aero = front_aero * road.draft.front + fan_front;
    let rear_aero = rear_aero * road.draft.rear + fan_rear;
    let total_aero = front_aero + rear_aero;
    let tyre_load = (static_load + total_aero).max(0.0);

    // Motorcycles stay on the dedicated two-wheel lean chassis model.
    if spec.is_motorcycle {
        let front_drive = engine_force * spec.front_drive_fraction;
        let rear_drive = engine_force - front_drive;
        let front_base_load = static_load * spec.front_weight + front_aero;
        let front_load = (front_base_load
            - mass * state.load_acceleration * spec.operating_cg_height_m() / spec.wheelbase_m)
            .clamp(0.0, tyre_load);
        let rear_load = tyre_load - front_load;
        let wet_mult = wet_weather_grip_factor(
            road.water,
            road.wet_compound,
            spec.tire_mu,
            spec.effective_tires().wet_grip_scale,
            speed,
        );
        let longitudinal_mu = spec.tire_mu * road.grip * wet_mult;
        let lateral_mu = spec.lateral_mu.unwrap_or(spec.tire_mu) * road.grip * wet_mult;
        let front_target = front_drive
            - braking_force(
                front_long,
                front_drive
                    + (gravity_u * steer_cos + gravity_v * steer_sin) / normal_fraction
                        * mass
                        * FRONT_BRAKE_FRACTION,
                front_brake,
                mass * FRONT_BRAKE_FRACTION,
                dt,
            );
        let rear_target = rear_drive
            - braking_force(
                rear_long,
                rear_drive
                    + (gravity_u * rear_cos + gravity_v * rear_sin) / normal_fraction
                        * mass
                        * (1.0 - FRONT_BRAKE_FRACTION),
                rear_brake,
                mass * (1.0 - FRONT_BRAKE_FRACTION),
                dt,
            );
        let service_mu = if !road.on_grass
            && !pedals.handbrake
            && pedals.brake > 0.0
            && pedals.brake >= limiter_brake
        {
            service_grip * road.grip
        } else {
            longitudinal_mu
        };
        let (front_fx, front_fy) = axle_force(
            front_target,
            front_slip,
            front_load,
            if front_target * front_long < 0.0 { service_mu } else { longitudinal_mu },
            lateral_mu,
            spec.cornering_stiffness_per_load[0],
        );
        let (rear_fx, rear_fy) = axle_force(
            rear_target,
            rear_slip,
            rear_load,
            if rear_target * rear_long < 0.0 { service_mu } else { longitudinal_mu },
            lateral_mu,
            spec.cornering_stiffness_per_load[1],
        );
        let front_body_x = front_fx * steer_cos - front_fy * steer_sin;
        let front_body_y = front_fx * steer_sin + front_fy * steer_cos;
        let rear_body_x = rear_fx * rear_cos - rear_fy * rear_sin;
        let rear_body_y = rear_fx * rear_sin + rear_fy * rear_cos;
        let (resistance_x, resistance_y) = road_resistance(spec, road, tyre_load, u, v, speed);
        let body_ax = (front_body_x + rear_body_x + resistance_x) / mass;
        let body_ay = (front_body_y + rear_body_y + resistance_y) / mass;
        let yaw_acc = (front_arm * front_body_y - rear_arm * rear_body_y) / inertia;
        let [force_ax, force_ay] = scale_along_grade(
            [body_ax * cos - body_ay * sin, body_ax * sin + body_ay * cos],
            road.gradient,
            -normal_fraction.powi(2) / (1.0 + normal_fraction),
        );
        motion.vx += (force_ax + gravity_x) * dt;
        motion.vy += (force_ay + gravity_y) * dt;
        motion.yaw_rate += yaw_acc * dt;
        motion.heading = (motion.heading + motion.yaw_rate * dt + PI).rem_euclid(TAU) - PI;
        let [horizontal_ax, horizontal_ay] = if road.gradient == [0.0; 2] {
            [body_ax, body_ay]
        } else {
            [force_ax * cos + force_ay * sin, -force_ax * sin + force_ay * cos]
        };
        state.ax_mps2 = horizontal_ax + gravity_u;
        state.ay_mps2 = horizontal_ay + gravity_v;
        state.gravity_body_long_mps2 = gravity_u;
        state.front_slip_rad = front_slip;
        state.rear_slip_rad = rear_slip;
        state.front_axle = AxleForces {
            aero_load_n: front_aero,
            load_n: front_load,
            longitudinal_n: front_fx,
            lateral_n: front_fy,
        };
        state.rear_axle = AxleForces {
            aero_load_n: rear_aero,
            load_n: rear_load,
            longitudinal_n: rear_fx,
            lateral_n: rear_fy,
        };
        state.tcs_active = false;
        state.asm_active = false;
        state.drive_request_n = engine_force;
        let ground_ax = (front_body_x + rear_body_x) / mass;
        state.load_acceleration += (ground_ax - state.load_acceleration) * -(-25.0 * dt).exp_m1();
        return;
    }

    state.tcs_active = false;
    state.asm_active = false;

    // Four-wheel 6-DOF sprung-body suspension, Pacejka load-sensitive staggered tires,
    // implicit wheel rotation, per-axle ABS, LSD/AYC, and dynamic AWD solver.
    let susp = spec.effective_suspension();
    let tires = spec.effective_tires();
    let dr_inertia = spec.effective_drivetrain_inertia();
    let front_track = spec.effective_front_track_m();
    let rear_track = spec.rear_track_m.max(0.5);
    let wheel_pos = wheel_body_positions(spec.wheelbase_m, spec.front_weight, front_track, rear_track);
    let wheel_steers = wheel_steer_angles(
        steer,
        rear_steer,
        spec.wheelbase_m,
        front_track,
        rear_track,
        susp.toe_front_rad,
        susp.toe_rear_rad,
    );
    let wheel_radii = tires.wheel_radii();
    let ref_loads = tires.corner_reference_loads(weight);
    let width_c_scales = tires.cornering_stiffness_scales();

    // Per-wheel contact patch velocity and slip angle in each wheel's steered frame.
    let mut wheel_v_long = [0.0; 4];
    let mut wheel_slip_angle = [0.0; 4];
    for i in 0..4 {
        let [wx, wy] = wheel_pos[i];
        let v_bx = u - motion.yaw_rate * wy;
        let v_by = v + motion.yaw_rate * wx;
        let (ws, wc) = wheel_steers[i].sin_cos();
        let v_l = v_bx * wc + v_by * ws;
        let v_t = -v_bx * ws + v_by * wc;
        wheel_v_long[i] = v_l;
        wheel_slip_angle[i] = v_t.atan2(v_l.hypot(WHEEL_SLIP_SOFT_SPEED));
    }

    // Initialize rolling wheel speeds & warm operating tread temperatures cleanly on step 1
    // (critical when tests/replays start moving with `DynamicsState::default()`).
    if !state.wheels_initialized {
        for i in 0..4 {
            state.wheels[i].omega_rad_s = wheel_v_long[i] / wheel_radii[i];
            state.wheels[i].temp_c = OPTIMAL_TIRE_TEMP_C;
        }
        state.active_front_drive_fraction = spec.front_drive_fraction;
        state.wheels_initialized = true;
    }

    // Optional curb-rumble & 4-wheel road-height excitation across corners.
    let (curb_pitch_ax, curb_roll_ay, road_heights_m) = if let Some(corners) = road.corners {
        let front_bump = 0.5 * (corners[FL].curb_bump_mps2 + corners[FR].curb_bump_mps2);
        let rear_bump = 0.5 * (corners[RL].curb_bump_mps2 + corners[RR].curb_bump_mps2);
        let left_bump = 0.5 * (corners[FL].curb_bump_mps2 + corners[RL].curb_bump_mps2);
        let right_bump = 0.5 * (corners[FR].curb_bump_mps2 + corners[RR].curb_bump_mps2);
        let heights = [
            corners[FL].road_height_m,
            corners[FR].road_height_m,
            corners[RL].road_height_m,
            corners[RR].road_height_m,
        ];
        (front_bump - rear_bump, right_bump - left_bump, heights)
    } else {
        (0.0, 0.0, [0.0; 4])
    };
    let road_velocities_mps = if state.road_heights_initialized && dt > 0.0 {
        let alpha = 1.0 - (-std::f64::consts::TAU * 30.0 * dt).exp();
        std::array::from_fn(|i| {
            let raw = (road_heights_m[i] - state.prev_road_heights_m[i]) / dt;
            let filtered = state.prev_road_velocities_mps[i]
                + alpha * (raw - state.prev_road_velocities_mps[i]);
            filtered.clamp(-4.0, 4.0)
        })
    } else {
        [0.0; 4]
    };
    state.prev_road_heights_m = road_heights_m;
    state.prev_road_velocities_mps = road_velocities_mps;
    state.road_heights_initialized = true;

    // Advance 6-DOF body roll/pitch/heave and compute exact 4-corner vertical loads.
    let (corner_loads, susp_diag) = crate::chassis_suspension::step_suspension_and_loads_detailed(
        &mut state.attitude,
        &susp,
        mass,
        spec.length_m,
        spec.width_m,
        spec.effective_height_m(),
        spec.wheelbase_m,
        spec.front_weight,
        spec.operating_cg_height_m(),
        front_track,
        rear_track,
        static_load,
        front_aero,
        rear_aero,
        state.load_acceleration + curb_pitch_ax,
        state.load_lat_acceleration + curb_roll_ay,
        road_heights_m,
        road_velocities_mps,
        dt,
    );
    let wheel_susp_travel: [f64; 4] = std::array::from_fn(|i| {
        let [wx, wy] = wheel_pos[i];
        state.attitude.heave_m + state.attitude.pitch_rad * wx - state.attitude.roll_rad * wy
            + road_heights_m[i]
    });
    let front_load = corner_loads[FL] + corner_loads[FR];
    let rear_load = corner_loads[RL] + corner_loads[RR];
    let wheel_cambers = wheel_dynamic_camber_rad(&susp, state.attitude.roll_rad);

    // Dynamic AWD center differential (ATTESA E-TS, ACD, VCD).
    let front_slip_mean = 0.5 * (state.wheels[FL].slip_ratio + state.wheels[FR].slip_ratio);
    let rear_slip_mean = 0.5 * (state.wheels[RL].slip_ratio + state.wheels[RR].slip_ratio);
    let front_drive_share = step_awd_front_fraction(
        state.active_front_drive_fraction,
        spec.awd_control,
        spec.front_drive_fraction,
        front_slip_mean,
        rear_slip_mean,
        throttle,
        dt,
    );
    state.active_front_drive_fraction = front_drive_share;

    // Player-selectable Traction Control System (TCS 1..=5) & Active Stability Management (ASM).
    let mut drive_force = engine_force;
    let tcs_level = spec.assists.tcs_clamped();
    let mut tcs_cut_n = 0.0;
    if tcs_level > 0 && throttle > 0.05 && drive_force > 0.0 && !state.reverse_selected {
        let mut driven_slip: f64 = 0.0;
        if front_drive_share > 0.05 {
            driven_slip = driven_slip
                .max(state.wheels[FL].slip_ratio)
                .max(state.wheels[FR].slip_ratio);
        }
        if 1.0 - front_drive_share > 0.05 {
            driven_slip = driven_slip
                .max(state.wheels[RL].slip_ratio)
                .max(state.wheels[RR].slip_ratio);
        }
        let slip_thresh = (0.14 - 0.015 * f64::from(tcs_level)).max(0.05);
        if driven_slip > slip_thresh {
            let excess = (driven_slip - slip_thresh) / 0.14;
            let gain = 0.45 + 0.11 * f64::from(tcs_level);
            let cut = (1.0 - excess * gain).clamp(0.18, 1.0);
            tcs_cut_n = drive_force * (1.0 - cut);
            drive_force *= cut;
            state.tcs_active = true;
        }
    }

    let mut asm_front_brake_nm = [0.0; 2];
    let mut asm_drive_trim = 1.0;
    if spec.assists.asm_enabled && speed > 7.0 && !state.reverse_selected && !pedals.handbrake {
        let raw_target_yaw = u * steer.tan() / spec.wheelbase_m.max(1.0);
        let max_grip_yaw =
            (spec.lateral_mu.unwrap_or(spec.tire_mu) * road.grip.max(0.25) * GRAVITY)
                / speed.max(4.0);
        let target_yaw = raw_target_yaw.clamp(-max_grip_yaw, max_grip_yaw);
        let yaw_excess = motion.yaw_rate - target_yaw;
        let rear_slip_mean_angle = 0.5 * (wheel_slip_angle[RL] + wheel_slip_angle[RR]);
        let oversteer_yaw = yaw_excess.abs() > 0.16
            && (motion.yaw_rate * yaw_excess > 0.0 || yaw_excess.abs() > 0.30);
        let oversteer_angle = rear_slip_mean_angle.abs() > 0.20 && motion.yaw_rate.abs() > 0.14;
        if oversteer_yaw || oversteer_angle {
            let yaw_sev = ((yaw_excess.abs() - 0.14) / 0.45).clamp(0.0, 1.0);
            let angle_sev = ((rear_slip_mean_angle.abs() - 0.18) / 0.30).clamp(0.0, 1.0);
            let severity = yaw_sev.max(angle_sev);
            if severity > 0.02 {
                // Positive yaw_rate turns toward +y (FL side), so braking the outside front wheel (FR, wy < 0)
                // generates a negative counter-yaw moment (-wy * Fx < 0); negative yaw_rate brakes FL.
                let outside_idx = if motion.yaw_rate >= 0.0 { FR } else { FL };
                let brake_force = (0.75 * corner_loads[outside_idx] * severity).max(0.0);
                asm_front_brake_nm[outside_idx] = brake_force * wheel_radii[outside_idx];
                if drive_force > 0.0 {
                    asm_drive_trim = 1.0 - 0.55 * severity;
                    drive_force *= asm_drive_trim;
                }
                state.asm_active = true;
            }
        }
    }

    // Account for reflected engine flywheel rotational inertia under positive drive
    // (Gillespie rotational mass factor) once clutch is engaged past launch, without
    // turning wheels into an unbraked flywheel during coasting, governor cuts, or braking.
    let overall_ratio = state.selected_overall_ratio.unwrap_or(0.0);
    let flywheel_accel_scale = if drive_force > 0.0 && state.shift_remaining_s == 0.0 && speed >= 5.0 {
        let reflected_mass =
            0.35 * dr_inertia.flywheel_kg_m2 * overall_ratio * overall_ratio / spec.tire_radius_m.powi(2);
        mass / (mass + reflected_mass)
    } else {
        1.0
    };
    driveline_trace.engine_force_raw_n = engine_force;
    driveline_trace.engine_force_after_assists_n = drive_force;
    driveline_trace.tcs_torque_cut_nm = tcs_cut_n * spec.tire_radius_m;
    driveline_trace.asm_front_brake_nm = asm_front_brake_nm;
    driveline_trace.asm_drive_trim = asm_drive_trim;
    driveline_trace.flywheel_accel_scale = flywheel_accel_scale;
    let total_drive_torque_nm = drive_force * flywheel_accel_scale * spec.tire_radius_m;
    let mut front_axle_torque_nm = total_drive_torque_nm * front_drive_share;
    if let Some(center) = spec.forza.and_then(|f| f.center)
        && !state.reverse_selected
        && total_drive_torque_nm > 0.0
    {
        // Correct for the different rolling radii on staggered tires.
        let axle_speed =
            |i: usize| state.wheels[i].omega_rad_s * wheel_radii[i] / spec.tire_radius_m;
        let delta = (axle_speed(FL) + axle_speed(FR) - axle_speed(RL) - axle_speed(RR)) * 0.5;
        front_axle_torque_nm = center.front_torque(
            total_drive_torque_nm,
            front_axle_torque_nm,
            delta,
            spec.final_drive,
            dr_inertia
                .front_wheel_kg_m2
                .min(dr_inertia.rear_wheel_kg_m2),
            dt,
        );
        state.active_front_drive_fraction = front_axle_torque_nm / total_drive_torque_nm;
    }
    let rear_axle_torque_nm = total_drive_torque_nm - front_axle_torque_nm;
    let steer_frac = if spec.steering_lock_rad > 1e-6 {
        (steer / spec.steering_lock_rad).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let (t_fl, t_fr, lsd_f) = split_axle_torque(
        front_axle_torque_nm,
        state.wheels[FL].omega_rad_s,
        state.wheels[FR].omega_rad_s,
        spec.front_diff,
        steer_frac,
        dr_inertia.front_wheel_kg_m2,
        dt,
    );
    let (t_rl, t_rr, lsd_r) = split_axle_torque(
        rear_axle_torque_nm,
        state.wheels[RL].omega_rad_s,
        state.wheels[RR].omega_rad_s,
        spec.rear_diff,
        steer_frac,
        dr_inertia.rear_wheel_kg_m2,
        dt,
    );
    state.lsd_transfer_nm = [lsd_f, lsd_r];
    driveline_trace.lsd_transfer_nm = [lsd_f, lsd_r];
    let wheel_drive_torques = [t_fl, t_fr, t_rl, t_rr];

    let wheel_inertias = [
        dr_inertia.front_wheel_kg_m2,
        dr_inertia.front_wheel_kg_m2,
        dr_inertia.rear_wheel_kg_m2,
        dr_inertia.rear_wheel_kg_m2,
    ];

    // Surface grip including per-car GT4 grass/off-road, wet-weather compound scaling,
    // and optional per-corner split-surface sampling (tarmac / curb / grass).
    let wet_mult = wet_weather_grip_factor(
        road.water,
        road.wet_compound,
        spec.tire_mu,
        tires.wet_grip_scale,
        speed,
    );
    let uniform_surface_grip = if road.on_grass {
        road.grip * (tires.grass_grip_scale / 0.53)
    } else {
        road.grip * wet_mult
    };
    let longitudinal_mu = spec.tire_mu * uniform_surface_grip;
    let lateral_mu = spec.lateral_mu.unwrap_or(spec.tire_mu) * uniform_surface_grip;

    let mut wheel_long_mu = [longitudinal_mu; 4];
    let mut wheel_lat_mu = [lateral_mu; 4];
    let mut wheel_service_mu = [longitudinal_mu; 4];
    let mut wheel_on_grass = [road.on_grass; 4];
    let mut wheel_on_curb = [false; 4];
    let mut wheel_extra_roll_mult = [0.0; 4];
    let service_braking_active =
        !pedals.handbrake && pedals.brake > 0.0 && pedals.brake >= limiter_brake;

    let mut wheel_traces = [crate::lab_trace::WheelSubstepTrace::default(); 4];
    let mut wheel_surface_ids = [17u32; 4];
    let mut wheel_water_depths = [road.water_depth_mm; 4];
    if let Some(corners) = road.corners {
        for i in 0..4 {
            let c = corners[i];
            wheel_surface_ids[i] = c.surface_id;
            wheel_water_depths[i] = c.water_depth_mm.max(road.water_depth_mm);
            let hydro_scale = if wheel_water_depths[i] > 0.5 {
                let depth_frac = (wheel_water_depths[i] / 8.0).clamp(0.0, 1.5);
                let speed_frac = ((speed - 14.0) / 14.0).clamp(0.0, 1.0);
                (1.0 - 0.85 * depth_frac * speed_frac).clamp(0.08, 1.0)
            } else {
                1.0
            };
            wheel_on_grass[i] = c.on_grass;
            wheel_on_curb[i] = c.on_curb;
            let corner_grip = if c.on_grass {
                road.base_grip * c.grip_multiplier
            } else {
                road.base_grip * c.grip_multiplier * wet_mult * hydro_scale
            };
            wheel_long_mu[i] = spec.tire_mu * corner_grip;
            wheel_lat_mu[i] = spec.lateral_mu.unwrap_or(spec.tire_mu) * corner_grip;
            wheel_service_mu[i] = if service_braking_active && !c.on_grass {
                service_grip * corner_grip
            } else {
                wheel_long_mu[i]
            };
            wheel_extra_roll_mult[i] = (c.rolling_multiplier - 1.0).max(0.0);
        }
    } else {
        let hydro_scale = if road.water_depth_mm > 0.5 {
            let depth_frac = (road.water_depth_mm / 8.0).clamp(0.0, 1.5);
            let speed_frac = ((speed - 14.0) / 14.0).clamp(0.0, 1.0);
            (1.0 - 0.85 * depth_frac * speed_frac).clamp(0.08, 1.0)
        } else {
            1.0
        };
        let s_mu = if service_braking_active && !road.on_grass {
            service_grip * uniform_surface_grip * hydro_scale
        } else {
            longitudinal_mu * hydro_scale
        };
        for i in 0..4 {
            wheel_long_mu[i] *= hydro_scale;
            wheel_lat_mu[i] *= hydro_scale;
        }
        wheel_service_mu = [s_mu; 4];
    }

    let wheel_brake_torques = [
        0.5 * front_brake * wheel_radii[FL] + asm_front_brake_nm[FL],
        0.5 * front_brake * wheel_radii[FR] + asm_front_brake_nm[FR],
        0.5 * rear_brake * wheel_radii[RL],
        0.5 * rear_brake * wheel_radii[RR],
    ];
    let abs_axles = spec.assists.abs_mode.resolve(spec.abs_enabled);
    let wheel_abs = [
        abs_axles[0] && !wheel_on_grass[FL],
        abs_axles[0] && !wheel_on_grass[FR],
        abs_axles[1] && !pedals.handbrake && !wheel_on_grass[RL],
        abs_axles[1] && !pedals.handbrake && !wheel_on_grass[RR],
    ];

    // Check near-rest static hold on grades or stationary braking before free-rolling wheels.
    let mut static_held = false;
    let mut front_body_x = 0.0;
    let mut front_body_y = 0.0;
    let mut rear_body_x = 0.0;
    let mut rear_body_y = 0.0;
    let mut yaw_moment = 0.0;

    if throttle == 0.0 && speed < 0.03 && motion.yaw_rate.abs() < 0.025 {
        if road.gradient != [0.0; 2] && pedals.brake.max(limiter_brake) > 0.0 {
            let hold_x = -mass * (u / dt + gravity_u / normal_fraction);
            let hold_y = -mass * (v / dt + gravity_v / normal_fraction);
            let hold_yaw = -inertia * motion.yaw_rate / dt;
            let fx_f = hold_x * FRONT_BRAKE_FRACTION;
            let fy_f = (hold_yaw + rear_arm * hold_y) / spec.wheelbase_m;
            let fl = fx_f * steer_cos + fy_f * steer_sin;
            let ft = -fx_f * steer_sin + fy_f * steer_cos;
            let fx_r = hold_x - fx_f;
            let fy_r = hold_y - fy_f;
            let rl = fx_r * rear_cos + fy_r * rear_sin;
            let rt = -fx_r * rear_sin + fy_r * rear_cos;
            if static_tire_reaction_fits(fl, ft, front_brake, front_load, longitudinal_mu, lateral_mu)
                && static_tire_reaction_fits(rl, rt, rear_brake, rear_load, longitudinal_mu, lateral_mu)
            {
                static_held = true;
                front_body_x = fx_f;
                front_body_y = fy_f;
                rear_body_x = fx_r;
                rear_body_y = fy_r;
                yaw_moment = front_arm * front_body_y - rear_arm * rear_body_y;
                for i in 0..4 {
                    state.wheels[i].load_n = corner_loads[i];
                    state.wheels[i].omega_rad_s = 0.0;
                    state.wheels[i].slip_ratio = 0.0;
                    state.wheels[i].slip_angle_rad = 0.0;
                    state.wheels[i].longitudinal_n = 0.5 * if i < 2 { fl } else { rl };
                    state.wheels[i].lateral_n = 0.5 * if i < 2 { ft } else { rt };
                    state.wheels[i].camber_rad = wheel_cambers[i];
                    state.wheels[i].steer_rad = wheel_steers[i];
                    state.wheels[i].susp_travel_m = wheel_susp_travel[i];
                    state.wheels[i].abs_active = false;
                    state.wheels[i].locked = false;
                    state.wheels[i].on_grass = wheel_on_grass[i];
                    state.wheels[i].on_curb = wheel_on_curb[i];
                }
            }
        } else if road.gradient == [0.0; 2] && speed < 1e-9 && motion.yaw_rate.abs() < 1e-9 {
            // Completely stationary on flat ground with zero throttle: wheels stay at rest
            // so steering at rest cannot propel or yaw the vehicle.
            static_held = true;
            for i in 0..4 {
                state.wheels[i].load_n = corner_loads[i];
                state.wheels[i].omega_rad_s = 0.0;
                state.wheels[i].slip_ratio = 0.0;
                state.wheels[i].slip_angle_rad = 0.0;
                state.wheels[i].longitudinal_n = 0.0;
                state.wheels[i].lateral_n = 0.0;
                state.wheels[i].camber_rad = wheel_cambers[i];
                state.wheels[i].steer_rad = wheel_steers[i];
                state.wheels[i].susp_travel_m = wheel_susp_travel[i];
                state.wheels[i].abs_active = false;
                state.wheels[i].locked = false;
                state.wheels[i].on_grass = wheel_on_grass[i];
                state.wheels[i].on_curb = wheel_on_curb[i];
            }
        }
    }

    if !static_held {
        let shaft_limited = spec.forza.is_some_and(|f| f.spin_up.is_some())
            && state.gear == 1
            && !state.reverse_selected
            && throttle > 0.;
        let max_drive_omega = if overall_ratio > 0.0 && spec.redline_rpm > 0.0 {
            // Allow ~14% tire slip headroom above synchronous redline speed so gears always
            // reach road-speed upshift threshold cleanly without hanging before redline.
            let limit_rpm = torque_limit_rpm(spec, state);
            let headroom = if shaft_limited { 1.02 } else { 1.14 };
            let gear_ceiling = limit_rpm * TAU / (60.0 * overall_ratio) * headroom;
            if let Some(limit) = spec.governed_speed_mps {
                gear_ceiling.min(limit / spec.tire_radius_m.max(0.05) * 1.01)
            } else {
                gear_ceiling
            }
        } else {
            f64::INFINITY
        };
        for i in 0..4 {
            let axle = usize::from(i >= 2);
            let side_sign = if i == FL || i == RL { 1.0 } else { -1.0 };
            let c_alpha = spec.cornering_stiffness_per_load[axle] * width_c_scales[axle];
            let step_out = step_wheel_with_compound(
                spec.forza.map(|f| f.tire),
                shaft_limited,
                state.wheels[i].omega_rad_s,
                wheel_v_long[i],
                wheel_slip_angle[i],
                wheel_radii[i],
                wheel_inertias[i],
                wheel_drive_torques[i],
                max_drive_omega,
                wheel_brake_torques[i],
                wheel_abs[i],
                corner_loads[i],
                ref_loads[i],
                wheel_long_mu[i],
                wheel_service_mu[i],
                wheel_lat_mu[i],
                c_alpha,
                wheel_cambers[i],
                side_sign,
                state.wheels[i].temp_c,
                dt,
            );
            let next_temp = step_tire_temp(state.wheels[i].temp_c, step_out.slip_power_w, speed, dt);
            // Per-corner extra off-track rolling drag (grass/curb) creates real off-track pull yaw.
            let corner_drag = if road.corners.is_some() && wheel_extra_roll_mult[i] > 0.0 {
                -corner_loads[i] * spec.rolling_coeff * wheel_extra_roll_mult[i] * (wheel_v_long[i] / 0.4).tanh()
            } else {
                0.0
            };
            let wheel_fx = step_out.fx_n + corner_drag;
            state.wheels[i] = WheelForces {
                load_n: corner_loads[i],
                longitudinal_n: wheel_fx,
                lateral_n: step_out.fy_n,
                slip_angle_rad: wheel_slip_angle[i],
                slip_ratio: step_out.slip_ratio,
                omega_rad_s: step_out.omega_rad_s,
                camber_rad: wheel_cambers[i],
                steer_rad: wheel_steers[i],
                temp_c: next_temp,
                susp_travel_m: wheel_susp_travel[i],
                abs_active: step_out.abs_active,
                locked: step_out.locked,
                on_grass: wheel_on_grass[i],
                on_curb: wheel_on_curb[i],
            };
            if trace_out.is_some() {
                let mut wt = crate::lab_trace::WheelSubstepTrace::from_step(
                    step_out.tire_detail,
                    corner_loads[i],
                    wheel_v_long[i],
                    wheel_drive_torques[i],
                    wheel_brake_torques[i],
                    step_out.eff_brake_nm,
                    step_out.abs_brake_scale,
                    step_out.rev_limited,
                    step_out.burnout_clamped,
                    step_out.slip_power_w,
                    corner_drag,
                    wheel_susp_travel[i],
                    wheel_long_mu[i],
                    wheel_lat_mu[i],
                    wheel_service_mu[i],
                );
                wt.surface_id = wheel_surface_ids[i];
                wt.water_depth_mm = wheel_water_depths[i];
                wheel_traces[i] = wt;
            }
            let (ws, wc) = wheel_steers[i].sin_cos();
            let f_bx = wheel_fx * wc - step_out.fy_n * ws;
            let f_by = wheel_fx * ws + step_out.fy_n * wc;
            if i < 2 {
                front_body_x += f_bx;
                front_body_y += f_by;
            } else {
                rear_body_x += f_bx;
                rear_body_y += f_by;
            }
            let [wx, wy] = wheel_pos[i];
            yaw_moment += wx * f_by - wy * f_bx;
        }
    }

    // Project summed front/rear body forces into the virtual axle-center steered frames
    // so aggregate axle telemetry reconstructs body acceleration identically.
    let front_fx = front_body_x * steer_cos + front_body_y * steer_sin;
    let front_fy = -front_body_x * steer_sin + front_body_y * steer_cos;
    let rear_fx = rear_body_x * rear_cos + rear_body_y * rear_sin;
    let rear_fy = -rear_body_x * rear_sin + rear_body_y * rear_cos;

    // When per-corner off-track rolling drag was already applied per wheel, avoid double-counting CG grass drag.
    let resistance_road = if road.corners.is_some() {
        Road { rolling_multiplier: 1.0, ..road }
    } else {
        road
    };
    let (resistance_x, resistance_y, aero_drag_x, aero_drag_y, rolling_res_x) =
        road_resistance_split(spec, resistance_road, tyre_load, u, v, speed);
    // Lateral crosswind force & aerodynamic Center-of-Pressure yaw moment (0 when wind is zero).
    let (wind_bx, wind_by, wind_yaw_nm) = if road.crosswind_world_mps != [0.0; 2] {
        let [wx, wy] = road.crosswind_world_mps;
        let wind_u = cos * wx + sin * wy;
        let wind_v = -sin * wx + cos * wy;
        let rel_v = wind_v - v;
        let side_area = 0.72 * spec.length_m * spec.effective_height_m();
        let fy_w = 0.5 * AIR_DENSITY * side_area * rel_v * rel_v.abs();
        let fx_w = 0.5 * AIR_DENSITY * spec.drag_area_m2 * wind_u * wind_u.abs() * 0.25;
        let cop_arm = 0.08 * spec.wheelbase_m;
        (fx_w, fy_w, cop_arm * fy_w)
    } else {
        (0.0, 0.0, 0.0)
    };
    let body_ax = (front_body_x + rear_body_x + resistance_x + wind_bx) / mass;
    let body_ay = (front_body_y + rear_body_y + resistance_y + wind_by) / mass;
    let yaw_acc = (yaw_moment + wind_yaw_nm) / inertia;
    let [force_ax, force_ay] = scale_along_grade(
        [body_ax * cos - body_ay * sin, body_ax * sin + body_ay * cos],
        road.gradient,
        -normal_fraction.powi(2) / (1.0 + normal_fraction),
    );
    motion.vx += (force_ax + gravity_x) * dt;
    motion.vy += (force_ay + gravity_y) * dt;
    motion.yaw_rate += yaw_acc * dt;

    // Finish a straight brake-to-stop without a sign crossing from the other
    // passive forces sharing the same longitudinal degree of freedom.
    let next_u = motion.vx * cos + motion.vy * sin;
    if road.gradient == [0.0; 2]
        && throttle == 0.0
        && (front_brake > 0.0 || rear_brake > 0.0)
        && u.abs() < 0.25
        && next_u * u <= 0.0
        && v.abs() < 0.05
        && motion.yaw_rate.abs() < 0.05
    {
        motion.vx -= next_u * cos;
        motion.vy -= next_u * sin;
        for wheel in &mut state.wheels {
            wheel.omega_rad_s = 0.0;
        }
    }
    motion.heading = (motion.heading + motion.yaw_rate * dt + PI).rem_euclid(TAU) - PI;
    // Preserve the exact body-force basis on the existing flat track.
    let [horizontal_ax, horizontal_ay] = if road.gradient == [0.0; 2] {
        [body_ax, body_ay]
    } else {
        [force_ax * cos + force_ay * sin, -force_ax * sin + force_ay * cos]
    };
    state.ax_mps2 = horizontal_ax + gravity_u;
    state.ay_mps2 = horizontal_ay + gravity_v;
    state.gravity_body_long_mps2 = gravity_u;
    state.front_slip_rad = 0.5 * (wheel_slip_angle[FL] + wheel_slip_angle[FR]);
    state.rear_slip_rad = 0.5 * (wheel_slip_angle[RL] + wheel_slip_angle[RR]);
    state.front_axle = AxleForces {
        aero_load_n: front_aero,
        load_n: front_load,
        longitudinal_n: front_fx,
        lateral_n: front_fy,
    };
    state.rear_axle = AxleForces {
        aero_load_n: rear_aero,
        load_n: rear_load,
        longitudinal_n: rear_fx,
        lateral_n: rear_fy,
    };
    state.drive_request_n = drive_force;
    let ground_ax = (front_body_x + rear_body_x) / mass;
    let ground_ay = (front_body_y + rear_body_y) / mass;
    state.load_acceleration += (ground_ax - state.load_acceleration) * -(-25.0 * dt).exp_m1();
    state.load_lat_acceleration += (ground_ay - state.load_lat_acceleration) * -(-25.0 * dt).exp_m1();

    if let Some(tr) = trace_out {
        let tire_sum_bx = front_body_x + rear_body_x;
        let tire_sum_by = front_body_y + rear_body_y;
        let grav_bx = mass * gravity_u;
        let grav_by = mass * gravity_v;
        let sum_fx = tire_sum_bx + aero_drag_x + rolling_res_x + wind_bx + grav_bx;
        let sum_fy = tire_sum_by + aero_drag_y + wind_by + grav_by;
        let mass_ax = mass * state.ax_mps2;
        let mass_ay = mass * state.ay_mps2;
        let res_x = mass_ax - sum_fx;
        let res_y = mass_ay - sum_fy;

        let mut clamps = 0u32;
        if spec.steering_lock_rad > 1e-6 && steer.abs() >= spec.steering_lock_rad - 1e-4 {
            clamps |= crate::lab_trace::CLAMP_STEER_MAX;
        }
        if limiter < 1.0 {
            clamps |= crate::lab_trace::CLAMP_SPEED_LIMITER;
        }
        if susp_diag.roll_bump_stop {
            clamps |= crate::lab_trace::CLAMP_ROLL_BUMP;
        }
        if susp_diag.pitch_bump_stop {
            clamps |= crate::lab_trace::CLAMP_PITCH_BUMP;
        }
        if susp_diag.heave_bump_stop {
            clamps |= crate::lab_trace::CLAMP_HEAVE_BUMP;
        }
        if susp_diag.load_clamped {
            clamps |= crate::lab_trace::CLAMP_LOAD_ZERO;
        }
        if wheel_traces.iter().any(|w| w.rev_limited) {
            clamps |= crate::lab_trace::CLAMP_REV_LIMIT;
        }
        if wheel_traces.iter().any(|w| w.fy_clamped) {
            clamps |= crate::lab_trace::CLAMP_TIRE_FY;
        }
        if wheel_traces.iter().any(|w| w.burnout_clamped) {
            clamps |= crate::lab_trace::CLAMP_BURNOUT_OMEGA;
        }

        tr.u_mps = u;
        tr.v_mps = v;
        tr.yaw_rate_rad_s = motion.yaw_rate;
        tr.steer_rad = steer;
        tr.rear_steer_rad = rear_steer;
        tr.susp = susp_diag;
        tr.driveline = driveline_trace;
        tr.wheels = wheel_traces;
        tr.clamps_hit_mask = clamps;
        tr.crosswind_mps = road.crosswind_world_mps;
        tr.ledger = crate::lab_trace::ForceLedger {
            tire_sum_bx_n: tire_sum_bx,
            tire_sum_by_n: tire_sum_by,
            tire_yaw_moment_nm: yaw_moment,
            aero_drag_bx_n: aero_drag_x,
            aero_drag_by_n: aero_drag_y,
            rolling_res_bx_n: rolling_res_x,
            front_aero_downforce_n: front_aero,
            rear_aero_downforce_n: rear_aero,
            gravity_bx_n: grav_bx,
            gravity_by_n: grav_by,
            wind_bx_n: wind_bx,
            wind_by_n: wind_by,
            wind_yaw_nm,
            contact_bx_n: 0.0,
            contact_by_n: 0.0,
            free_roam_drag_bx_n: 0.0,
            free_roam_drag_by_n: 0.0,
            mass_ax_n: mass_ax,
            mass_ay_n: mass_ay,
            residual_bx_n: res_x,
            residual_by_n: res_y,
            residual_norm_n: res_x.hypot(res_y),
        };
    }
}

pub(crate) fn aero_load(area_m2: f64, speed: f64) -> f64 {
    0.5 * AIR_DENSITY * area_m2 * speed.powi(2)
}

fn road_resistance(
    spec: &RunningGear,
    road: Road,
    tyre_load: f64,
    u: f64,
    v: f64,
    speed: f64,
) -> (f64, f64) {
    let (rx, ry, _, _, _) = road_resistance_split(spec, road, tyre_load, u, v, speed);
    (rx, ry)
}

fn road_resistance_split(
    spec: &RunningGear,
    road: Road,
    tyre_load: f64,
    u: f64,
    v: f64,
    speed: f64,
) -> (f64, f64, f64, f64, f64) {
    if speed == 0.0 {
        return (0.0, 0.0, 0.0, 0.0, 0.0);
    }

    let drag_multiplier = road.draft.drag
        * spec
            .forza
            .and_then(|f| f.aero)
            .map_or(1., |a| a.drag_at(speed));
    let aero_per_speed = 0.5 * AIR_DENSITY * spec.drag_area_m2 * speed;
    if let Some([constant, linear, quadratic]) = spec.road_load {
        // Measured coastdown A/B/C already includes the clean-air rolling and
        // aero losses. Apply only the change in aero loss.
        let loss = constant * (speed / 0.4).tanh() + linear * speed + quadratic * speed.powi(2);
        let draft_reduction = aero_per_speed * speed * (1.0 - drag_multiplier);
        let baseline_rolling = constant.max(0.0).min(loss.max(0.0));
        let extra_rolling = baseline_rolling * (road.rolling_multiplier - 1.0);
        let loss_per_speed = (loss + extra_rolling - draft_reduction).max(0.0) / speed;
        let rx = -loss_per_speed * u;
        let ry = -loss_per_speed * v;
        let rolling_part = -(baseline_rolling + extra_rolling) * (u / speed);
        let aero_x = rx - rolling_part;
        (rx, ry, aero_x, ry, rolling_part)
    } else {
        let rolling_x =
            -tyre_load * spec.rolling_coeff * road.rolling_multiplier * (u / 0.4).tanh();
        let drag_per_speed = aero_per_speed * drag_multiplier;
        let aero_x = -drag_per_speed * u;
        let aero_y = -drag_per_speed * v;
        (rolling_x + aero_x, aero_y, aero_x, aero_y, rolling_x)
    }
}

fn brake_force_limits(
    pedals: Pedals,
    limiter_brake: f64,
    weight: f64,
    stock_caps: Option<[f64; 3]>,
) -> (f64, f64) {
    let service = pedals.brake.max(limiter_brake) * weight * 1.65;
    let parking = if pedals.handbrake { weight * 0.85 } else { 0.0 };
    let mut front = service * FRONT_BRAKE_FRACTION;
    let mut rear = service * (1.0 - FRONT_BRAKE_FRACTION);
    if let Some([stock_front, stock_rear, stock_parking]) = stock_caps {
        // Keep the existing pedal gain. The donor provides full request limits
        // and a nominal axle split, with the resulting forces still grip-limited.
        if pedals.brake >= limiter_brake {
            let front_fraction = stock_front / (stock_front + stock_rear);
            front = (service * front_fraction).min(stock_front);
            rear = (service * (1.0 - front_fraction)).min(stock_rear);
        }
        return (front, rear + parking.min(stock_parking));
    }
    (front, rear + parking)
}

fn braking_force(speed: f64, drive: f64, capacity: f64, mass_share: f64, dt: f64) -> f64 {
    (mass_share * speed / dt + drive).clamp(-capacity, capacity)
}

fn static_tire_reaction_fits(fx: f64, fy: f64, brake: f64, load: f64, mu_x: f64, mu_y: f64) -> bool {
    let brake_budget = brake.min(mu_x * load);
    let side_budget = mu_y * load;
    // Brake actuation limits longitudinal force independently of the tire ellipse.
    fx.abs() <= brake_budget && load > 0.0 && mu_x > 0.0 && mu_y > 0.0
        && (fx / (mu_x * load)).hypot(fy / side_budget) <= 1.0
}

fn axle_force(
    fx: f64,
    slip: f64,
    load: f64,
    longitudinal_mu: f64,
    lateral_mu: f64,
    cornering_stiffness_per_load: f64,
) -> (f64, f64) {
    let fy = -cornering_stiffness_per_load * load * slip;
    let x_budget = longitudinal_mu * load;
    let y_budget = lateral_mu * load;
    if x_budget <= 0.0 {
        return (0.0, fy.clamp(-y_budget.max(0.0), y_budget.max(0.0)));
    }
    if y_budget <= 0.0 {
        return (fx.clamp(-x_budget, x_budget), 0.0);
    }
    let utilization = (fx / x_budget).hypot(fy / y_budget).max(1.0);
    (fx / utilization, fy / utilization)
}

fn drive_force(
    state: &mut DynamicsState,
    spec: &RunningGear,
    speed: f64,
    throttle: f64,
    dt: f64,
    forward_road_speed_mps: f64,
) -> f64 {
    drive_force_with_policy(
        state, spec, speed, throttle, dt, forward_road_speed_mps, ShiftPolicy::Automatic,
    )
}

fn drive_force_with_policy(
    state: &mut DynamicsState,
    spec: &RunningGear,
    speed: f64,
    throttle: f64,
    dt: f64,
    forward_road_speed_mps: f64,
    policy: ShiftPolicy,
) -> f64 {
    drive_force_with_policy_detailed(state, spec, speed, throttle, dt, forward_road_speed_mps, policy).0
}

fn drive_force_with_policy_detailed(
    state: &mut DynamicsState,
    spec: &RunningGear,
    speed: f64,
    throttle: f64,
    dt: f64,
    forward_road_speed_mps: f64,
    policy: ShiftPolicy,
) -> (f64, crate::lab_trace::DrivelineTrace) {
    let mut dt_trace = crate::lab_trace::DrivelineTrace {
        shift_reason: "hold",
        clutch_factor: 1.0,
        fuel_cut_factor: 1.0,
        turbo_mult: 1.0,
        flywheel_accel_scale: 1.0,
        ..Default::default()
    };
    if let Some(hybrid) = spec.hybrid {
        state.gear = 1;
        state.shift_remaining_s = 0.0;
        state.shift_cooldown_s = 0.0;
        state.cvt_ratio = None;
        state.selected_overall_ratio = None;
        state.wheel_implied_input_rpm = None;
        if state.reverse_selected {
            state.rpm = 0.0;
            let f = hybrid.reverse_force(
                speed,
                throttle,
                spec.tire_radius_m,
                spec.drive_efficiency,
            );
            return (f, dt_trace);
        }
        let (force, rpm) = hybrid.drive(speed, throttle);
        state.rpm = rpm;
        let governed = spec
            .governed_speed_mps
            .is_some_and(|limit| forward_road_speed_mps >= limit);
        return (if governed { 0.0 } else { force }, dt_trace);
    }

    let gear_count = spec.gear_count.clamp(1, spec.gears.len());
    state.gear = state.gear.clamp(1, gear_count);
    state.shift_remaining_s = (state.shift_remaining_s - dt).max(0.0);
    state.shift_cooldown_s = (state.shift_cooldown_s - dt).max(0.0);
    let wheel_rpm = 60.0 * speed.abs() / (TAU * spec.tire_radius_m);

    if let Some(cvt) = spec.cvt {
        state.gear = 1;
        state.shift_remaining_s = 0.0;
        state.shift_cooldown_s = 0.0;
        state.cvt_ratio = if state.reverse_selected {
            None
        } else {
            Some(cvt_drive_ratio(
                cvt,
                state.cvt_ratio,
                wheel_rpm * spec.final_drive,
                spec.power_rpm.min(spec.redline_rpm),
                throttle,
                dt,
            ))
        };
    } else {
        state.cvt_ratio = None;
    }
    if spec.cvt.is_none() && !state.reverse_selected && state.shift_cooldown_s == 0.0 {
        let gear = state.gear - 1;
        let ratio = spec.fixed_drive_ratio(gear);
        let locked_rpm = wheel_rpm * ratio;
        let (upshift, downshift) = match policy {
            ShiftPolicy::LimitOnly => (gear + 1 < gear_count && locked_rpm >= spec.redline_rpm, false),
            ShiftPolicy::Automatic => {
                let current_pull = full_torque(spec, locked_rpm) * ratio;
                let upshift = gear + 1 < gear_count && {
                    let next_ratio = spec.fixed_drive_ratio(gear + 1);
                    let next_pull = full_torque(spec, wheel_rpm * next_ratio) * next_ratio;
                    if throttle >= 0.90 {
                        // At full demand use available wheel force up to the current gear's limit.
                        // Request the shift early enough to leave room for the gear change.
                        // Estimate the remaining revs from longitudinal acceleration instead
                        // of advancing every car's shift by a fixed fraction of redline.
                        let rise = if spec.forza.is_some_and(|f| f.spin_up.is_some()) {
                            (state.ax_mps2.max(0.) * spec.shift_time_s * ratio * 60.
                                / (TAU * spec.tire_radius_m))
                                .min(spec.redline_rpm * 0.08)
                        } else {
                            0.
                        };
                        locked_rpm + rise >= spec.redline_rpm || next_pull > 1.005 * current_pull
                    } else {
                        let coast_limit = if spec.forza.is_some_and(|f| f.spin_up.is_some()) {
                            0.94
                        } else {
                            0.97
                        };
                        locked_rpm > spec.redline_rpm * coast_limit
                            || (locked_rpm > spec.power_rpm && next_pull > 1.03 * current_pull)
                    }
                };
                let downshift = gear > 0 && {
                    let previous_ratio = spec.fixed_drive_ratio(gear - 1);
                    let previous_rpm = wheel_rpm * previous_ratio;
                    let previous_pull = full_torque(spec, previous_rpm) * previous_ratio;
                    locked_rpm < 0.5 * spec.torque_rpm
                        || (throttle > 0.65
                            && locked_rpm < spec.torque_rpm * 0.85
                            && previous_rpm < spec.redline_rpm * 0.89
                            && previous_pull > 1.12 * current_pull)
                };
                (upshift, downshift)
            }
        };
        if upshift || downshift {
            state.gear = if upshift {
                dt_trace.shift_event = 1;
                dt_trace.shift_reason = "upshift_rpm_or_pull";
                state.gear + 1
            } else {
                dt_trace.shift_event = -1;
                dt_trace.shift_reason = "downshift_torque_band";
                state.gear - 1
            };
            state.shift_remaining_s = spec.shift_time_s;
            state.shift_cooldown_s = spec.shift_time_s + 0.18;
        }
    }

    let (ratio, direction) = if state.reverse_selected {
        (spec.reverse_drive_ratio(), -1.0)
    } else {
        (
            spec.forward_drive_ratio(state.gear - 1, state.cvt_ratio),
            1.0,
        )
    };
    let locked_rpm = wheel_rpm * ratio;
    state.selected_overall_ratio = Some(ratio);
    state.wheel_implied_input_rpm = Some(locked_rpm);
    // A single-speed curve explicitly defined at zero shaft RPM is modeled as
    // directly coupled. Other profiles use a simple slipping launch clutch.
    let direct_drive = spec.cvt.is_none()
        && gear_count == 1
        && (spec.electric_drive
            || spec
                .torque_curve
                .first()
                .is_some_and(|point| point[0] == 0.0 && point[1] > 0.0));
    let launch_rpm = spec.forza.and_then(|f| f.launch_rpm).map_or(
        (0.48 * spec.torque_rpm)
            .clamp(1500.0, 3300.0)
            .min(0.72 * spec.redline_rpm),
        |rpm| rpm.max(1.),
    );
    let idle = idle_rpm(spec);
    // A rolling benchmark starts with the clutch engaged in the named gear.
    let coupled_recovery = matches!(policy, ShiftPolicy::LimitOnly);
    let rpm_floor = if direct_drive || coupled_recovery {
        0.0
    } else {
        idle + (launch_rpm - idle) * throttle
    };
    // At rest the unloaded engine has to spin up before the launch clutch bites.
    // This is distinct from the reflected inertia with the driveline engaged.
    if let Some(spin) = spec.forza.and_then(|f| f.spin_up)
        && !state.reverse_selected
        && state.gear == 1
        && state.shift_remaining_s <= 0.
        && forward_road_speed_mps.abs() < 0.3
        && throttle > 0.
        && state.rpm.max(idle) < rpm_floor
    {
        let rpm = state.rpm.max(idle);
        let alpha = throttle * full_torque(spec, rpm) / spin.free_inertia_kg_m2;
        if alpha > 0. {
            state.rpm = (rpm + dt * alpha * 60. / TAU).min(rpm_floor);
            dt_trace.clutch_factor = 0.;
            return (0., dt_trace);
        }
    }
    // Under power a spinning driven axle can reach the limiter long before the
    // road-speed shift point. Keep shift decisions tied to ground speed.
    let target_rpm = if spec.forza.is_some_and(|f| f.spin_up.is_some())
        && state.gear == 1
        && !state.reverse_selected
        && throttle > 0.
        && state.wheels_initialized
    {
        let axle = |i: usize| 0.5 * (state.wheels[i].omega_rad_s + state.wheels[i + 1].omega_rad_s);
        let driven = axle(RL) + state.active_front_drive_fraction * (axle(FL) - axle(RL));
        let shaft_rpm = driven * ratio * 60. / TAU;
        shaft_rpm
            .min(spec.redline_rpm * 1.02)
            .max(locked_rpm)
            .max(rpm_floor)
    } else {
        locked_rpm.max(rpm_floor)
    };
    let shifting = state.shift_remaining_s > 0.0;
    let (next_boost, turbo_mult) =
        step_turbo_boost(state.turbo_boost, spec.turbo, target_rpm, throttle, shifting, dt);
    state.turbo_boost = next_boost;
    dt_trace.turbo_boost = next_boost;
    dt_trace.turbo_mult = turbo_mult;
    if shifting {
        state.rpm += (target_rpm - state.rpm) * -(-24.0 * dt).exp_m1();
        dt_trace.clutch_factor = 0.0;
        return (0.0, dt_trace);
    }
    state.rpm = target_rpm;
    // Smoothly roll off above the shift point. The quadratic taper is an estimate
    // for stock maps with an explicit zero-torque endpoint.
    let limit_rpm = torque_limit_rpm(spec, state);
    let overrun = (locked_rpm - spec.redline_rpm).max(0.0);
    let fuel = if limit_rpm > spec.redline_rpm {
        1.0 - (overrun / (limit_rpm - spec.redline_rpm)).min(1.).powi(2)
    } else {
        (1.0 - overrun / (0.015 * spec.redline_rpm)).clamp(0.0, 1.0)
    };
    let clutch = if direct_drive || coupled_recovery {
        1.0
    } else {
        let initial = spec.forza.map_or(0.60, |f| f.clutch);
        initial + (1.0 - initial) * (locked_rpm / launch_rpm).clamp(0.0, 1.0)
    };
    dt_trace.fuel_cut_factor = fuel;
    dt_trace.clutch_factor = clutch;
    let governed = !state.reverse_selected
        && spec
            .governed_speed_mps
            .is_some_and(|limit| forward_road_speed_mps >= limit);
    let tractive_torque = if governed || (coupled_recovery && locked_rpm < idle) {
        0.0
    } else {
        direction
            * full_torque(spec, state.rpm.min(limit_rpm))
            * turbo_mult
            * throttle
            * fuel
            * clutch
    };
    let engine_brake_scale = spec.effective_drivetrain_inertia().engine_brake_scale;
    // Closed-throttle pumping losses grow with shaft speed. The low-speed
    // estimate and the additional overrun loss are separated in the profile.
    let engine_brake_scale = if let Some(spin) = spec.forza.and_then(|f| f.spin_up) {
        let blend = ((locked_rpm - idle) / (0.65 * spec.redline_rpm - idle).max(1.)).clamp(0., 1.);
        engine_brake_scale + spin.overrun_scale * blend
    } else {
        engine_brake_scale
    };
    let coast_torque = if direct_drive {
        0.0
    } else {
        engine_brake_scale * spec.torque_nm * (1.0 - throttle) * (speed / 3.0).tanh()
    };
    let efficiency = if state.gear == 1
        && !state.reverse_selected
        && gear_count > 1
        && spec.cvt.is_none()
        && tractive_torque > 0.
    {
        spec.forza
            .and_then(|f| f.first_efficiency)
            .unwrap_or(spec.drive_efficiency)
    } else {
        spec.drive_efficiency
    };
    let force = (tractive_torque - coast_torque) * ratio * efficiency / spec.tire_radius_m;
    (force, dt_trace)
}

/// Preview launch effort without advancing the car or changing its gear/clutch state.
/// The real tire solver still applies load transfer, surface grip and combined slip.
pub(crate) fn ai_launch_throttle(
    car: &CarState,
    spec: &RunningGear,
    peak_cap: f64,
    requested: f64,
    force_budget_n: f64,
) -> f64 {
    let (sin, cos) = car.angle.sin_cos();
    let forward = (car.vx * cos + car.vy * sin) / WORLD_UNITS_PER_METER;
    let lateral = (-car.vx * sin + car.vy * cos) / WORLD_UNITS_PER_METER;
    let front_lateral = lateral + spec.wheelbase_m * (1.0 - spec.front_weight) * car.ang_vel;
    let rear_lateral = lateral - spec.wheelbase_m * spec.front_weight * car.ang_vel;
    let (steer_sin, steer_cos) = car.wheel_angle.sin_cos();
    let rear_steer = spec.rear_steering.map_or(0.0, |law| {
        law.rear_angle_rad(car.wheel_angle, spec.steering_lock_rad, forward.hypot(lateral))
    });
    let (rear_sin, rear_cos) = if rear_steer == 0.0 {
        (0.0, 1.0)
    } else {
        rear_steer.sin_cos()
    };
    let front_rolling = forward * steer_cos + front_lateral * steer_sin;
    let rear_rolling = forward * rear_cos + rear_lateral * rear_sin;
    let driven_speed = rear_rolling + spec.front_drive_fraction * (front_rolling - rear_rolling);
    let fits = |throttle| {
        let mut state = car.dynamics;
        // Forecast force after clutch engagement, even while the real engine is spinning up.
        if let Some(rpm) = spec.forza.and_then(|f| f.staged_rpm()) {
            state.rpm = state.rpm.max(rpm);
        }
        drive_force(
            &mut state,
            spec,
            driven_speed,
            throttle,
            MAX_SUBSTEP_S,
            forward,
        ) <= force_budget_n
    };

    if fits(requested) {
        return requested;
    }
    // In first gear peak torque bounds the previous cap. Only raise the lower
    // bound after a preview fits the budget, including on uneven torque curves.
    let mut lower = peak_cap;
    let mut upper = requested;
    for _ in 0..8 {
        let mid = (lower + upper) * 0.5;
        if fits(mid) {
            lower = mid;
        } else {
            upper = mid;
        }
    }
    lower
}

fn cvt_drive_ratio(
    cvt: CvtRange,
    previous: Option<f64>,
    output_rpm: f64,
    power_rpm: f64,
    throttle: f64,
    dt: f64,
) -> f64 {
    // Estimated Drive controller. At part demand use a lower shaft target.
    // Output speed zero selects the shortest ratio without a division by zero.
    let target_rpm = power_rpm * (0.38 + 0.62 * throttle);
    let target_ratio = if output_rpm > 0.0 {
        (target_rpm / output_rpm).clamp(cvt.min_ratio, cvt.max_ratio)
    } else {
        cvt.max_ratio
    };
    let current = previous
        .unwrap_or(target_ratio)
        .clamp(cvt.min_ratio, cvt.max_ratio);
    // Exact integration of a first-order response with a constant target in this substep.
    current + (target_ratio - current) * -(-dt / 0.20).exp_m1()
}

// The stock redline determines shifts. In the last gear the disc's torque
// samples continue above that speed and taper to zero at the end of the map.
fn torque_limit_rpm(spec: &RunningGear, state: &DynamicsState) -> f64 {
    if !state.reverse_selected
        && state.gear == spec.gear_count
        && spec.cvt.is_none()
        && let Some(end) = spec.forza.and_then(|f| f.torque_end_rpm)
    {
        return end;
    }
    spec.redline_rpm
}

fn full_torque(spec: &RunningGear, rpm: f64) -> f64 {
    let torque = if !spec.torque_curve.is_empty() {
        curve_torque(spec.torque_curve, rpm)
    } else if spec.electric_drive {
        // The shared power cap below converts this peak torque into a
        // constant-power envelope above base motor speed.
        spec.torque_nm
    } else {
        estimated_torque(spec, rpm)
    };
    let angular_speed = rpm.max(1.0) * TAU / 60.0;
    torque
        .min(spec.torque_nm)
        .min(spec.power_kw * 1000.0 / angular_speed)
}

fn idle_rpm(spec: &RunningGear) -> f64 {
    spec.forza
        .and_then(|f| f.spin_up)
        .map_or(IDLE_RPM.min(spec.redline_rpm * 0.24), |s| s.idle_rpm)
}

fn curve_torque(points: &[[f64; 2]], rpm: f64) -> f64 {
    let upper = points.partition_point(|point| point[0] <= rpm);
    if upper == 0 {
        let [first_rpm, first_torque] = points[0];
        // Charts typically begin after idle. Extrapolate at low rpm with a
        // conservative positive floor, anchored to the first observed point.
        return first_torque * (0.40 + 0.60 * (rpm / first_rpm.max(1.0)).clamp(0.0, 1.0));
    }
    let [lower_rpm, lower_torque] = points[upper - 1];
    if let Some(&[upper_rpm, upper_torque]) = points.get(upper) {
        let fraction = (rpm - lower_rpm) / (upper_rpm - lower_rpm);
        lower_torque + fraction * (upper_torque - lower_torque)
    } else {
        lower_torque
    }
}

fn estimated_torque(spec: &RunningGear, rpm: f64) -> f64 {
    let power_point_torque = spec.power_kw * 1000.0 * 60.0 / (TAU * spec.power_rpm);
    let power_torque = power_point_torque.min(spec.torque_nm);
    if rpm <= spec.torque_rpm {
        let idle = idle_rpm(spec);
        let fraction = ((rpm - idle) / (spec.torque_rpm - idle).max(1.0)).clamp(0.0, 1.0);
        spec.torque_nm * (0.58 + 0.42 * fraction)
    } else if rpm <= spec.power_rpm {
        let fraction = (rpm - spec.torque_rpm) / (spec.power_rpm - spec.torque_rpm).max(1.0);
        spec.torque_nm + (power_torque - spec.torque_nm) * fraction
    } else {
        let fraction =
            ((rpm - spec.power_rpm) / (spec.redline_rpm - spec.power_rpm).max(1.0)).clamp(0.0, 1.0);
        power_torque * (1.0 - 0.25 * fraction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motorcycle_uses_realized_body_acceleration_and_rejects_powered_reverse() {
        let ducati = crate::car_catalog()
            .by_id("midnight-club-los-angeles/mcla_vpd_duc_1098_07")
            .unwrap();
        let spec = ducati.running_gear();
        assert!(spec.is_motorcycle);
        assert!(!spec.has_powered_reverse());
        assert!(spec.power_kw > 100.0 && spec.power_kw < 200.0);
        assert_eq!(spec.gear_count, 6);
        assert!(spec.operating_mass_kg() > 150.0 && spec.operating_mass_kg() < 350.0);
        let track = frankenrace_runtimes::ffi::c_build_track();
        let mut bike = crate::physics::create_car(&track, crate::CAR_DEFS[0], 0);
        bike.throttle = 1.0;
        bike.dynamics.reverse_selected = true;
        advance(&mut bike, &spec, 1.0, false, 0.0, f64::INFINITY, 0.1);
        assert!(!bike.dynamics.reverse_selected);
        assert_eq!(bike.speed, 0.0);

        bike.throttle = 0.0;
        bike.angle = 0.0;
        bike.vx = 15.0 * WORLD_UNITS_PER_METER;
        bike.steer = 0.15;
        advance(&mut bike, &spec, 1.0, false, 0.0, f64::INFINITY, 0.1);
        assert!(bike.dynamics.ay_mps2 > 0.0);
        assert!(bike.dynamics.lean_rad > 0.0);
    }

    fn fixture() -> RunningGear {
        RunningGear {
            forza: None,
            source: "test fixture",
            mass_kg: 1250.0,
            is_motorcycle: false,
            motorcycle_fuel_l: 0.0,
            motorcycle_fluids_and_battery_kg: 0.0,
            wheelbase_m: 2.65,
            front_overhang_fraction: None,
            front_overhang_source: None,
            front_track_m: Some(1.55),
            rear_track_m: 1.55,
            steering_lock_rad: STEER_LIMIT_RAD,
            rear_steering: None,
            length_m: 4.25,
            width_m: 1.85,
            height_m: None,
            height_source: None,
            visible_width_m: 1.85,
            cg_height_m: 0.48,
            front_weight: 0.53,
            front_drive_fraction: 0.0,
            electric_drive: false,
            cvt: None,
            hybrid: None,
            power_kw: 190.0,
            power_rpm: 6200.0,
            torque_nm: 335.0,
            torque_rpm: 3900.0,
            torque_curve: &[],
            redline_rpm: 7300.0,
            tire_radius_m: 0.32,
            final_drive: 3.8,
            gearset_reduction: None,
            gears: [3.2, 2.1, 1.5, 1.17, 0.95, 0.8, 0.0, 0.0],
            gear_count: 6,
            reverse_ratio: 3.3,
            drag_area_m2: 0.67,
            lift_area_m2: 0.0,
            axle_lift_area_m2: None,
            rolling_coeff: 0.013,
            road_load: None,
            governed_speed_mps: None,
            tire_mu: 1.05,
            service_brake_mu: None,
            brake_force_caps_n: None,
            lateral_mu: None,
            cornering_stiffness_per_load: [9.0; 2],
            suspension: None,
            tires: None,
            front_diff: crate::driveline::AxleDiffSpec::default(),
            rear_diff: crate::driveline::AxleDiffSpec::default(),
            awd_control: None,
            turbo: None,
            drivetrain_inertia: None,
            abs_enabled: [true, true],
            assists: crate::vehicle::DriverAssists::default(),
            active_wing_rear_area_m2: 0.0,
            fan_downforce_n: 0.0,
            yaw_inertia_scale: 1.0,
            drive_efficiency: 0.91,
            shift_time_s: 0.12,
        }
    }

    fn motion(speed: f64) -> Motion {
        Motion {
            vx: speed,
            vy: 0.0,
            heading: 0.0,
            yaw_rate: 0.0,
        }
    }

    fn road(grip: f64) -> Road {
        Road {
            grip,
            base_grip: grip,
            on_grass: false,
            rolling_multiplier: 1.0,
            draft: crate::forza::aero::Draft::CLEAN,
            speed_limit_mps: f64::INFINITY,
            gradient: [0.0; 2],
            water: 0.0,
            wet_compound: false,
            corners: None,
            water_depth_mm: 0.0,
            crosswind_world_mps: [0.0; 2],
        }
    }

    #[test]
    fn road_grade_projects_gravity_and_normal_load_into_the_planar_chassis() {
        let mut spec = fixture();
        spec.rolling_coeff = 0.0;
        spec.drag_area_m2 = 0.0;
        spec.lift_area_m2 = 0.0;
        spec.electric_drive = true;
        spec.gear_count = 1;
        let grade: f64 = 0.10;
        let theta = grade.atan();
        let downhill_accel = GRAVITY * theta.sin() * theta.cos();
        let normal_load = spec.operating_mass_kg() * GRAVITY * theta.cos();
        let dt = 1.0 / 240.0;
        for (heading, sign) in [(0.0, 1.0), (PI, -1.0)] {
            let mut motion = motion(sign * 10.0);
            motion.heading = heading;
            let mut state = DynamicsState::default();
            step_chassis(
                &mut motion,
                &mut state,
                &spec,
                0.0,
                Pedals { throttle: 0.0, brake: 0.0, handbrake: false, ..Pedals::default() },
                Road { gradient: [grade, 0.0], ..road(1.0) },
                dt,
            );
            assert!((motion.vx - (sign * 10.0 - downhill_accel * dt)).abs() < 1e-12);
            assert!((state.ax_mps2 + sign * downhill_accel).abs() < 1e-12);
            assert!((state.front_axle.load_n - normal_load * spec.front_weight).abs() < 1e-9);
            assert!((state.rear_axle.load_n - normal_load * (1.0 - spec.front_weight)).abs() < 1e-9);
        }
    }

    #[test]
    fn applied_brakes_hold_a_grade_only_with_available_tire_grip() {
        let spec = fixture();
        for (heading, grip, brake, held) in [
            (0.0, 1.0, 1.0, true),
            (PI * 0.5, 1.0, 1.0, true),
            (PI * 0.5, 0.02, 1.0, false),
            (0.0, 1.0, 0.02, false),
            (0.0, 0.0, 1.0, false),
        ] {
            let mut motion = motion(0.0);
            motion.heading = heading;
            let mut state = DynamicsState::default();
            for _ in 0..1200 {
                step_chassis(
                    &mut motion, &mut state, &spec, 0.0,
                    Pedals { throttle: 0.0, brake, handbrake: false, ..Pedals::default() },
                    Road { gradient: [0.15, 0.0], ..road(grip) }, 1.0 / 240.0,
                );
            }
            if held {
                assert!(motion.vx.hypot(motion.vy) < 1e-12);
            } else {
                assert!(motion.vx < 0.0);
            }
        }
    }

    #[test]
    fn torque_curve_reaches_declared_torque_and_power() {
        let spec = fixture();
        assert!((full_torque(&spec, spec.torque_rpm) - spec.torque_nm).abs() < 1e-8);
        let power_kw = full_torque(&spec, spec.power_rpm) * TAU * spec.power_rpm / 60_000.0;
        assert!((power_kw - spec.power_kw).abs() < 1e-8);
    }

    #[test]
    fn stock_auxiliary_gearsets_control_locked_rpm_and_force() {
        for (code, gear, ratio) in [
            ("gt4_hond0057", 4, 1.161 * 4.100 * 1.160),
            ("gt4_vw_0007", 5, 1.108 * 3.272),
            ("gt4_fdeu0007", 3, 1.333 * 4.238),
            ("gt4_fdeu0007", 5, 1.333 * 2.871),
            ("gt4_mits0071", 5, 1.085 * 3.777),
        ] {
            let id = format!("gran-turismo-4/{code}");
            let spec = crate::car_catalog().by_id(&id).unwrap().running_gear();
            let rpm = 3600.0;
            let speed = TAU * spec.tire_radius_m * rpm / (60.0 * ratio);
            let mut state = DynamicsState {
                gear,
                shift_cooldown_s: 1.0,
                ..DynamicsState::default()
            };
            let force = drive_force(&mut state, &spec, speed, 1.0, MAX_SUBSTEP_S, speed);
            let expected = full_torque(&spec, rpm) * ratio * spec.drive_efficiency / spec.tire_radius_m;
            assert!((state.selected_overall_ratio.unwrap() - ratio).abs() < 1e-12);
            assert!((state.wheel_implied_input_rpm.unwrap() - rpm).abs() < 1e-9);
            assert!((state.rpm - rpm).abs() < 1e-9, "{id} gear {gear}");
            assert!((force - expected).abs() < 1e-8, "{id} gear {gear}");
        }
    }

    #[test]
    fn focus_svt_uses_both_output_shafts_and_matches_epa_top_gear_nv() {
        let speed = 60.0 * 0.44704;
        let expected_ratios = [12.7872, 7.6896, 5.6525, 4.59, 3.8304, 3.1104];
        let mut synthetic = fixture();
        synthetic.gear_count = 6;
        synthetic.final_drive = 4.25;
        synthetic.gearset_reduction =
            Some(serde_json::from_str(r#"{"layout":"upper_gears","ratio":2.88}"#).unwrap());
        synthetic.gears = [
            12.7872 / 4.25,
            7.6896 / 4.25,
            5.6525 / 4.25,
            4.59 / 4.25,
            3.8304 / 2.88,
            3.1104 / 2.88,
            0.0,
            0.0,
        ];
        synthetic.reverse_ratio = 11.985 / 2.88;
        synthetic.tire_radius_m = 0.44704 * 3.1104 * 60.0 / (TAU * 44.3);

        for (index, expected_ratio) in expected_ratios.into_iter().enumerate() {
            let mut state = DynamicsState {
                gear: index + 1,
                shift_cooldown_s: 1.0,
                ..DynamicsState::default()
            };
            drive_force(&mut state, &synthetic, speed, 0.2, MAX_SUBSTEP_S, speed);
            assert!((state.selected_overall_ratio.unwrap() - expected_ratio).abs() < 1e-10);
            let wheel_rpm = state.wheel_implied_input_rpm.unwrap();
            if index == 5 {
                assert!((wheel_rpm - 60.0 * 44.3).abs() < 0.01);
                assert!((state.rpm - wheel_rpm).abs() < 1e-9);
            }
            if index == 4 {
                assert!((wheel_rpm - 60.0 * 44.3).abs() > 500.0);
            }
        }
        let mut reverse = DynamicsState {
            reverse_selected: true,
            ..DynamicsState::default()
        };
        drive_force(&mut reverse, &synthetic, -2.0, 0.2, MAX_SUBSTEP_S, 2.0);
        assert!((reverse.selected_overall_ratio.unwrap() - 11.985).abs() < 1e-10);

        for id in [
            "ford-racing-2/focus_svt",
            "midnight-club-los-angeles/mcla_vp_frd_focus_04",
        ] {
            let spec = crate::car_catalog().by_id(id).unwrap().running_gear();
            assert!(spec.gear_count >= 5, "{id}");
            assert!(spec.has_powered_reverse(), "{id}");
            let mut prev_ratio = f64::INFINITY;
            for gear in 1..=spec.gear_count {
                let mut state = DynamicsState {
                    gear,
                    shift_cooldown_s: 1.0,
                    ..DynamicsState::default()
                };
                let f = drive_force(&mut state, &spec, speed * 0.5, 1.0, MAX_SUBSTEP_S, speed * 0.5);
                let ratio = state.selected_overall_ratio.unwrap();
                assert!(f.is_finite() && f > 0.0, "{id} gear {gear}");
                assert!(ratio < prev_ratio, "{id} gear {gear}: {ratio} vs {prev_ratio}");
                prev_ratio = ratio;
            }
        }
    }

    #[test]
    fn drafting_changes_each_axle_independently_of_the_fan() {
        let mut gear = crate::car_catalog()
            .by_id("gran-turismo-4/gt4_bmw_0011")
            .unwrap()
            .running_gear();
        gear.axle_lift_area_m2 = Some([1., 2.]);
        gear.fan_downforce_n = 1000.;
        let mut state = DynamicsState::default();
        let mut surface = road(1.);
        surface.draft = crate::forza::aero::Draft {
            drag: 0.75,
            front: 0.5,
            rear: 0.8,
        };
        step_chassis(
            &mut motion(40.),
            &mut state,
            &gear,
            0.,
            Pedals::default(),
            surface,
            MAX_SUBSTEP_S,
        );
        assert!((state.front_axle.aero_load_n - (450. + aero_load(0.5, 40.))).abs() < 1e-6);
        assert!((state.rear_axle.aero_load_n - (550. + aero_load(1.6, 40.))).abs() < 1e-6);
    }

    #[test]
    fn m3_csl_aero_unloads_each_axle_by_its_wind_tunnel_force() {
        let mut spec = crate::car_catalog()
            .by_id("gran-turismo-4/gt4_bmw_0011")
            .unwrap()
            .running_gear();
        let q_200 = 0.5 * AIR_DENSITY * (200.0 / 3.6_f64).powi(2);
        spec.axle_lift_area_m2 = Some([-9.80665 * 1.0 / q_200, -9.80665 * 10.0 / q_200]);
        let pedals = Pedals { throttle: 0.0, brake: 0.0, handbrake: false, ..Pedals::default() };
        for speed_kmh in [0.0_f64, 100.0, 200.0] {
            let mut state = DynamicsState::default();
            step_chassis(&mut motion(speed_kmh / 3.6), &mut state, &spec,
                0.0, pedals, road(1.0), MAX_SUBSTEP_S);
            let pressure_fraction = (speed_kmh / 200.0).powi(2);
            for (axle, supported_fraction, lift_kgf) in [
                (state.front_axle, spec.front_weight, 1.0),
                (state.rear_axle, 1.0 - spec.front_weight, 10.0),
            ] {
                let expected = -9.80665 * lift_kgf * pressure_fraction;
                let static_load = spec.operating_mass_kg() * GRAVITY * supported_fraction;
                assert!((axle.aero_load_n - expected).abs() < 1e-5);
                assert!((axle.load_n - static_load - expected).abs() < 1e-5);
            }
        }

        let df_spec = crate::car_catalog()
            .by_id("gran-turismo-4/gt4_mazd0013")
            .unwrap()
            .running_gear();
        let mut df_state = DynamicsState::default();
        step_chassis(
            &mut motion(200.0 / 3.6),
            &mut df_state,
            &df_spec,
            0.0,
            pedals,
            road(1.0),
            MAX_SUBSTEP_S,
        );
        assert!(df_state.front_axle.aero_load_n > 0.0);
        assert!(df_state.rear_axle.aero_load_n > 0.0);
    }

    #[test]
    fn reported_axle_forces_balance_weight_and_reconstruct_body_acceleration() {
        let spec = fixture();
        let mut motion = motion(18.0);
        let mut state = DynamicsState::default();
        let steer = 0.16_f64;
        let surface = road(0.7);
        let pedals = Pedals {
            throttle: 1.0,
            brake: 0.0,
            handbrake: false,
            ..Pedals::default()
        };
        step_chassis(
            &mut motion,
            &mut state,
            &spec,
            steer,
            pedals,
            surface,
            MAX_SUBSTEP_S,
        );
        let front = state.front_axle;
        let rear = state.rear_axle;
        let weight = spec.operating_mass_kg() * GRAVITY;
        let load = front.load_n + rear.load_n;
        assert!((load - weight - aero_load(spec.lift_area_m2, 18.0)).abs() < 1e-9);
        for axle in [front, rear] {
            assert!(
                axle.longitudinal_n.hypot(axle.lateral_n)
                    <= axle.load_n * spec.tire_mu * surface.grip + 1e-8
            );
        }
        let (sin, cos) = steer.sin_cos();
        let (loss_x, loss_y) = road_resistance(&spec, surface, load, 18.0, 0.0, 18.0);
        let fx = front.longitudinal_n * cos - front.lateral_n * sin + rear.longitudinal_n + loss_x;
        let fy = front.longitudinal_n * sin + front.lateral_n * cos + rear.lateral_n + loss_y;
        assert!((state.ax_mps2 * spec.operating_mass_kg() - fx).abs() < 1e-8);
        assert!((state.ay_mps2 * spec.operating_mass_kg() - fy).abs() < 1e-8);
        assert!(state.drive_request_n > 0.0);
    }

    #[test]
    fn cvt_holds_rated_rpm_between_ratio_limits_and_keeps_positive_pull() {
        for id in [
            "gran-turismo-4/gt4_hond0029",
            "gran-turismo-4/gt4_mits0013",
            "gran-turismo-4/gt4_mits0014",
        ] {
            let spec = crate::car_catalog().by_id(id).unwrap().running_gear();
            let range = spec.cvt.expect("source-backed CVT range");
            let mut state = DynamicsState::default();
            assert_eq!(
                drive_force(&mut state, &spec, 0.0, 0.0, MAX_SUBSTEP_S, 0.0),
                0.0
            );
            assert_eq!(state.cvt_ratio, Some(range.max_ratio));
            assert!(drive_force(&mut state, &spec, 0.0, 1.0, MAX_SUBSTEP_S, 0.0) > 0.0);

            let target_ratio = (range.min_ratio + range.max_ratio) / 2.0;
            let speed = spec.power_rpm * TAU * spec.tire_radius_m
                / (60.0 * spec.final_drive * target_ratio);
            let mut previous = range.max_ratio;
            for tick in 1..=1680 {
                let current_speed = speed * f64::from(tick.min(1200)) / 1200.0;
                let force = drive_force(
                    &mut state,
                    &spec,
                    current_speed,
                    1.0,
                    MAX_SUBSTEP_S,
                    current_speed,
                );
                let ratio = state.cvt_ratio.unwrap();
                assert!(force > 0.0, "{id} force {force}");
                assert!((target_ratio..=previous).contains(&ratio));
                assert_eq!(state.shift_remaining_s, 0.0);
                assert_eq!(state.gear, 1);
                previous = ratio;
            }
            assert!((state.rpm - spec.power_rpm).abs() < 1.0);
            assert!((state.cvt_ratio.unwrap() - target_ratio).abs() < 1e-4);
            assert!(drive_force(&mut state, &spec, speed, 0.0, MAX_SUBSTEP_S, speed) <= 0.0);

            state.reverse_selected = true;
            let reverse = drive_force(&mut state, &spec, 0.0, 1.0, MAX_SUBSTEP_S, 0.0);
            assert!(reverse.is_finite() && reverse < 0.0);
            assert_eq!(state.cvt_ratio, None);
            assert_eq!(state.selected_overall_ratio, Some(spec.reverse_drive_ratio()));

            // The overspeed taper ends at 101.5% of the declared engine limit.
            let cutoff_speed = |overall_ratio| {
                1.02 * spec.redline_rpm * TAU * spec.tire_radius_m / (60.0 * overall_ratio)
            };
            let reverse_cutoff = cutoff_speed(spec.reverse_drive_ratio());
            assert_eq!(
                drive_force(&mut state, &spec, -reverse_cutoff, 1.0, MAX_SUBSTEP_S, 0.0),
                0.0
            );
            state.reverse_selected = false;
            let forward_cutoff = cutoff_speed(range.min_ratio * spec.final_drive);
            assert_eq!(
                drive_force(&mut state, &spec, forward_cutoff, 1.0, MAX_SUBSTEP_S, forward_cutoff),
                0.0
            );
            assert_eq!(state.cvt_ratio, Some(range.min_ratio));
        }
    }

    #[test]
    fn fm4_overrun_only_uses_the_tail_in_top_gear_and_stops_at_the_last_sample() {
        let Some(car) = crate::car_catalog().by_id("forza-4/che_camaroz28_79") else {
            return;
        };
        let spec = car.running_gear();
        let end = spec.torque_curve.last().unwrap()[0];
        assert!(end > spec.redline_rpm);
        let mut state = DynamicsState {
            gear: spec.gear_count,
            shift_cooldown_s: 1.,
            ..Default::default()
        };
        let ratio = spec.fixed_drive_ratio(state.gear - 1);
        let speed = |rpm| TAU * rpm * spec.tire_radius_m / (60. * ratio);
        let middle = (end + spec.redline_rpm) * 0.5;
        let expected =
            full_torque(&spec, middle) * 0.75 * ratio * spec.drive_efficiency / spec.tire_radius_m;
        let force = drive_force(&mut state, &spec, speed(middle), 1., MAX_SUBSTEP_S, 0.);
        assert!(force > 0. && (force - expected).abs() < 1e-6);
        assert_eq!(
            drive_force(&mut state, &spec, speed(end + 1.), 1., MAX_SUBSTEP_S, 0.),
            0.
        );
        state.reverse_selected = true;
        assert_eq!(torque_limit_rpm(&spec, &state), spec.redline_rpm);
        state.reverse_selected = false;
        state.gear -= 1;
        assert_eq!(torque_limit_rpm(&spec, &state), spec.redline_rpm);
    }

    #[test]
    fn sourced_curve_interpolates_and_preserves_peak_power_at_the_governor() {
        let mut spec = fixture();
        spec.power_kw = 515.0;
        spec.power_rpm = 9000.0;
        spec.redline_rpm = 9000.0;
        spec.torque_nm = 608.0;
        spec.torque_rpm = 6500.0;
        spec.torque_curve = &[
            [4000.0, 430.0],
            [5000.0, 480.0],
            [6500.0, 608.0],
            [9000.0, 546.432],
        ];
        assert_eq!(full_torque(&spec, 4500.0), 455.0);
        assert_eq!(full_torque(&spec, 6500.0), 608.0);
        let mut state = DynamicsState {
            gear: 6,
            shift_cooldown_s: 1.0,
            ..Default::default()
        };
        let ratio = spec.gears[5] * spec.final_drive;
        let redline_speed = TAU * spec.redline_rpm * spec.tire_radius_m / (60.0 * ratio);
        let force = drive_force(&mut state, &spec, redline_speed, 1.0, MAX_SUBSTEP_S, 0.0);
        assert!((force * redline_speed - spec.drive_efficiency * 515_000.0).abs() < 1e-6);
        assert_eq!(
            drive_force(
                &mut state,
                &spec,
                1.02 * redline_speed,
                1.0,
                MAX_SUBSTEP_S,
                0.0
            ),
            0.0
        );
    }

    #[test]
    fn free_engine_spin_precedes_clutch_engagement() {
        let mut spec = fixture();
        spec.forza = Some(crate::forza::tests::launch_fixture());
        spec.torque_curve = &[[0., 200.], [7000., 200.]];
        let mut state = DynamicsState::default();
        let step = |state: &mut DynamicsState| drive_force(state, &spec, 0., 1., 0.001, 0.);
        assert_eq!(step(&mut state), 0.);
        assert!((state.rpm - (800. + 0.001 * 200. / 0.25 * 60. / TAU)).abs() < 1e-8);
        for _ in 0..500 {
            if state.rpm >= 3000. {
                break;
            }
            assert_eq!(step(&mut state), 0.);
        }
        assert_eq!(state.rpm, 3000.);
        assert!(step(&mut state) > 0.);
        state.wheels_initialized = true;
        let omega = 4000. * TAU / (60. * spec.fixed_drive_ratio(0));
        for wheel in &mut state.wheels {
            wheel.omega_rad_s = omega;
        }
        step(&mut state);
        assert!((state.rpm - 4000.).abs() < 1e-8);
        assert_eq!(state.gear, 1);
    }

    #[test]
    fn historic_low_redline_engine_has_a_usable_launch_range() {
        let mut spec = fixture();
        spec.gear_count = 1;
        spec.power_kw = 0.55;
        spec.power_rpm = 410.0;
        spec.torque_nm = 14.5;
        spec.torque_rpm = 300.0;
        spec.redline_rpm = 500.0;
        let mut state = DynamicsState::default();
        assert_eq!(
            drive_force(&mut state, &spec, 0.0, 0.0, MAX_SUBSTEP_S, 0.0),
            0.0
        );
        assert!((0.0..spec.redline_rpm).contains(&state.rpm));
        assert!(drive_force(&mut state, &spec, 0.0, 1.0, MAX_SUBSTEP_S, 0.0) > 0.0);
        assert!((idle_rpm(&spec)..spec.redline_rpm).contains(&state.rpm));
    }

    #[test]
    fn direct_drive_delivers_zero_speed_curve_torque_without_clutch_loss() {
        let mut spec = fixture();
        spec.gear_count = 1;
        spec.torque_nm = 335.0;
        spec.torque_curve = &[[0.0, 335.0], [3900.0, 335.0], [6200.0, 292.0]];
        let mut state = DynamicsState::default();
        let force = drive_force(&mut state, &spec, 0.0, 1.0, MAX_SUBSTEP_S, 0.0);
        let expected =
            335.0 * spec.gears[0] * spec.final_drive * spec.drive_efficiency / spec.tire_radius_m;
        assert!((force - expected).abs() < 1e-8);
        assert_eq!(state.rpm, 0.0);
        assert_eq!(
            drive_force(&mut state, &spec, 10.0, 0.0, MAX_SUBSTEP_S, 0.0),
            0.0
        );
    }

    #[test]
    fn electric_reduction_uses_motor_speed_and_power_without_ice_losses() {
        let mut spec = fixture();
        spec.electric_drive = true;
        spec.gear_count = 1;
        spec.gears[0] = 1.0;
        spec.reverse_ratio = 1.0;
        spec.final_drive = 7.9377;
        spec.power_kw = 80.0;
        spec.power_rpm = 80_000.0 * 60.0 / (TAU * 280.0);
        spec.torque_nm = 280.0;
        spec.torque_rpm = 0.0;
        spec.redline_rpm = 10_390.0;
        let mut state = DynamicsState::default();
        let launch = drive_force(&mut state, &spec, 0.0, 1.0, MAX_SUBSTEP_S, 0.0);
        let expected =
            spec.torque_nm * spec.final_drive * spec.drive_efficiency / spec.tire_radius_m;
        assert!((launch - expected).abs() < 1e-8);
        assert_eq!(state.gear, 1);
        assert_eq!(state.rpm, 0.0);

        let speed = 25.0;
        let pulling = drive_force(&mut state, &spec, speed, 1.0, MAX_SUBSTEP_S, speed);
        let shaft_rpm = speed * spec.final_drive * 60.0 / (TAU * spec.tire_radius_m);
        assert!((state.rpm - shaft_rpm).abs() < 1e-8);
        assert!((pulling * speed - 80_000.0 * spec.drive_efficiency).abs() < 1e-8);
        assert_eq!(
            drive_force(&mut state, &spec, speed, 0.0, MAX_SUBSTEP_S, speed),
            0.0
        );
        assert_eq!(
            drive_force(&mut state, &spec, 100.0, 1.0, MAX_SUBSTEP_S, 100.0),
            0.0
        );

        state.reverse_selected = true;
        assert!(
            (drive_force(&mut state, &spec, 0.0, 1.0, MAX_SUBSTEP_S, 0.0) + launch).abs() < 1e-8
        );
    }

    #[test]
    fn measured_road_load_replaces_generic_losses_on_clean_pavement() {
        let mut spec = fixture();
        spec.road_load = Some([193.809, 0.0, 0.5190655]);
        let weight = spec.mass_kg * GRAVITY;
        let clean = road(1.0);
        let speed: f64 = 25.0;
        let expected = 193.809 + 0.5190655 * speed.powi(2);
        let (fx, fy) = road_resistance(&spec, clean, weight, speed, 0.0, speed);
        assert!((fx + expected).abs() < 1e-8);
        assert_eq!(fy, 0.0);
        assert_eq!(
            road_resistance(&spec, clean, weight, 0.0, 0.0, 0.0),
            (0.0, 0.0)
        );
        let draft = Road {
            draft: 1.0.into(),
            ..clean
        };
        let (draft_fx, _) = road_resistance(&spec, draft, weight, speed, 0.0, speed);
        assert!((draft_fx - fx - 0.22 * aero_load(spec.drag_area_m2, speed)).abs() < 1e-8);
        spec.drag_area_m2 = 99.0;
        assert_eq!(
            road_resistance(&spec, draft, weight, speed, 0.0, speed),
            (0.0, 0.0)
        );
    }

    #[test]
    fn aerodynamic_load_starts_at_zero_and_grows_with_speed_squared() {
        assert_eq!(aero_load(4.31, 0.0), 0.0);
        assert!((aero_load(4.31, 60.0) / aero_load(4.31, 30.0) - 4.0).abs() < 1e-10);
        assert!((aero_load(4.31, 89.408) - 21_080.0).abs() < 30.0);
        assert_eq!(aero_load(0.0, 89.408), 0.0);
    }

    #[test]
    fn reverse_selection_produces_reverse_traction_and_brakes_hold() {
        let spec = fixture();
        let mut car = motion(0.0);
        let mut state = DynamicsState {
            reverse_selected: true,
            ..Default::default()
        };
        let reverse = Pedals {
            throttle: 1.0,
            brake: 0.0,
            handbrake: false,
            ..Pedals::default()
        };
        let brakes = Pedals {
            throttle: 0.0,
            brake: 1.0,
            handbrake: false,
            ..Pedals::default()
        };
        for _ in 0..240 {
            step_chassis(
                &mut car,
                &mut state,
                &spec,
                0.0,
                reverse,
                road(1.0),
                MAX_SUBSTEP_S,
            );
        }
        assert!(car.vx < -1.0 && state.rpm > IDLE_RPM);
        for _ in 0..720 {
            step_chassis(
                &mut car,
                &mut state,
                &spec,
                0.0,
                brakes,
                road(1.0),
                MAX_SUBSTEP_S,
            );
            assert!(car.vx <= 0.0, "brake reversed the car: {}", car.vx);
        }
        assert!(car.vx.abs() < 1e-6);
    }

    #[test]
    fn gear_ratio_controls_both_traction_and_engine_speed() {
        let spec = fixture();
        let mut first = DynamicsState {
            gear: 1,
            shift_cooldown_s: 1.0,
            ..Default::default()
        };
        let mut third = DynamicsState {
            gear: 3,
            shift_cooldown_s: 1.0,
            ..Default::default()
        };
        let low_force = drive_force(&mut first, &spec, 14.0, 1.0, MAX_SUBSTEP_S, 0.0);
        let high_force = drive_force(&mut third, &spec, 14.0, 1.0, MAX_SUBSTEP_S, 0.0);
        let expected_first_rpm =
            60.0 * 14.0 * spec.final_drive * spec.gears[0] / (TAU * spec.tire_radius_m);
        assert!((first.rpm - expected_first_rpm).abs() < 1e-8);
        assert!(first.rpm > third.rpm && low_force > high_force);
    }

    #[test]
    #[expect(
        clippy::approx_constant,
        reason = "Toyota specifies a reverse ratio of 3.141 for the Caldina"
    )]
    fn stock_toyotas_use_the_reverse_gear_at_the_driven_wheels() {
        let catalog = crate::car_catalog::car_catalog();
        for (id, reverse_ratio) in [
            ("gran-turismo-4/gt4_toyt0024", 2.343),
            ("gran-turismo-4/gt4_toyt0050", 3.272),
            ("gran-turismo-4/gt4_toyt0054", 3.141),
        ] {
            let spec = catalog.by_id(id).unwrap().running_gear();
            let mut state = DynamicsState {
                reverse_selected: true,
                ..Default::default()
            };
            // This wheel speed is above the modeled launch-clutch range for all three.
            let speed = -12.0;
            let force = drive_force(&mut state, &spec, speed, 1.0, MAX_SUBSTEP_S, speed);
            let wheel_rpm = 60.0 * speed.abs() / (TAU * spec.tire_radius_m);
            let shaft_rpm = wheel_rpm * spec.final_drive * reverse_ratio;
            assert!((state.rpm - shaft_rpm).abs() < 1e-8, "{id}");
            assert!(force < 0.0, "{id}");
        }
    }

    #[test]
    fn factory_governor_uses_forward_road_speed_and_cuts_only_propulsion() {
        let unrestricted = fixture();
        let mut limited = unrestricted;
        limited.governed_speed_mps = Some(14.0);
        let drive = Pedals {
            throttle: 1.0,
            brake: 0.0,
            handbrake: false,
            ..Pedals::default()
        };
        let step = |spec: &RunningGear, speed, pedals| {
            let mut car = motion(speed);
            let mut state = DynamicsState::default();
            step_chassis(
                &mut car,
                &mut state,
                spec,
                0.0,
                pedals,
                road(1.0),
                MAX_SUBSTEP_S,
            );
            (car.vx, state.drive_request_n)
        };

        assert_eq!(
            step(&limited, 13.0, drive),
            step(&unrestricted, 13.0, drive)
        );
        let (speed, force) = step(&limited, 14.0, drive);
        assert_eq!(force, 0.0);
        assert!(speed < 14.0 && step(&unrestricted, 14.0, drive).1 > 0.0);
        let (speed, force) = step(&limited, 15.0, drive);
        assert_eq!(force, 0.0);
        assert!(
            speed > 14.0,
            "factory cut snapped speed down to its threshold"
        );
        for brake in [0.0, 1.0] {
            let passive = Pedals {
                throttle: 0.0,
                brake,
                ..drive
            };
            for speed in [13.0, 15.0] {
                assert_eq!(
                    step(&limited, speed, passive),
                    step(&unrestricted, speed, passive)
                );
            }
        }

        // Driven speed can differ from body-forward road speed while steering.
        let mut state = DynamicsState::default();
        assert!(drive_force(&mut state, &limited, 14.5, 1.0, MAX_SUBSTEP_S, 13.5) > 0.0);
        assert_eq!(
            drive_force(&mut state, &limited, 13.5, 1.0, MAX_SUBSTEP_S, 14.5),
            0.0
        );
        let mut reverse = DynamicsState {
            reverse_selected: true,
            ..Default::default()
        };
        assert!(drive_force(&mut reverse, &limited, -14.5, 1.0, MAX_SUBSTEP_S, -14.5) < 0.0);
    }

    #[test]
    fn factory_governor_limits_sustained_acceleration_without_brakes() {
        let mut limited = fixture();
        limited.governed_speed_mps = Some(14.0);
        let mut car = motion(13.0);
        let mut state = DynamicsState::default();
        let drive = Pedals {
            throttle: 1.0,
            brake: 0.0,
            handbrake: false,
            ..Pedals::default()
        };
        for _ in 0..720 {
            step_chassis(
                &mut car,
                &mut state,
                &limited,
                0.0,
                drive,
                road(1.0),
                MAX_SUBSTEP_S,
            );
            assert!(car.vx < 14.05);
        }
        assert!((car.vx - 14.0).abs() < 0.05);
    }

    #[test]
    fn z06_full_throttle_keeps_first_at_sixty_mph() {
        let spec = crate::car_catalog()
            .by_id("midnight-club-los-angeles/mcla_vp_chv_corvettez06_07")
            .unwrap()
            .running_gear();
        let mut state = DynamicsState {
            gear: 1,
            ..Default::default()
        };
        let first_redline_mps = spec.redline_rpm * (TAU * spec.tire_radius_m)
            / (60.0 * spec.gears[0] * spec.final_drive);
        let force = drive_force(
            &mut state,
            &spec,
            0.95 * first_redline_mps,
            1.0,
            MAX_SUBSTEP_S,
            0.0,
        );
        assert_eq!(state.gear, 1);
        assert!(force > 0.0 && state.rpm < spec.redline_rpm);
        drive_force(
            &mut state,
            &spec,
            1.02 * first_redline_mps,
            1.0,
            MAX_SUBSTEP_S,
            0.0,
        );
        assert_eq!(state.gear, 2);
    }

    #[test]
    fn gearbox_cuts_power_then_resumes_at_the_higher_ratio() {
        let spec = fixture();
        let mut state = DynamicsState::default();
        let speed = 1.002 * spec.redline_rpm * (TAU * spec.tire_radius_m)
            / (60.0 * spec.gears[0] * spec.final_drive);
        assert_eq!(
            drive_force(&mut state, &spec, speed, 1.0, MAX_SUBSTEP_S, 0.0),
            0.0
        );
        assert_eq!(state.gear, 2);
        let mut force = 0.0;
        for _ in 0..(spec.shift_time_s / MAX_SUBSTEP_S).ceil() as usize + 2 {
            force = drive_force(&mut state, &spec, speed, 1.0, MAX_SUBSTEP_S, 0.0);
        }
        assert!(force > 0.0 && state.rpm < 0.8 * spec.redline_rpm);
    }

    #[test]
    fn recovery_keeps_the_requested_gear_when_automatic_would_kick_down() {
        let spec = crate::car_catalog()
            .by_id("gran-turismo-4/gt4_bmw_0006")
            .unwrap()
            .running_gear();
        let speed = 70.0 / 3.6;
        let mut automatic = DynamicsState {
            gear: 6,
            ..Default::default()
        };
        let mut recovery = automatic;
        drive_force(&mut automatic, &spec, speed, 1.0, MAX_SUBSTEP_S, speed);
        let force = drive_force_with_policy(
            &mut recovery, &spec, speed, 1.0, MAX_SUBSTEP_S, speed, ShiftPolicy::LimitOnly,
        );
        assert_eq!(automatic.gear, 5);
        assert_eq!(recovery.gear, 6);
        assert_eq!(recovery.selected_overall_ratio, Some(spec.fixed_drive_ratio(5)));
        assert!(force > 0.0);
    }

    #[test]
    fn recovery_upshifts_at_the_limit_with_native_torque_cut() {
        let spec = fixture();
        let mut state = DynamicsState {
            gear: 1,
            ..Default::default()
        };
        let limit = spec.redline_rpm * (TAU * spec.tire_radius_m)
            / (60.0 * spec.fixed_drive_ratio(0));
        let force = |state: &mut DynamicsState, speed: f64| {
            drive_force_with_policy(
                state, &spec, speed, 1.0, MAX_SUBSTEP_S, speed, ShiftPolicy::LimitOnly,
            )
        };
        assert!(force(&mut state, limit * 0.9999) > 0.0);
        assert_eq!(state.gear, 1);
        let above_limit = limit * 1.0001;
        assert_eq!(force(&mut state, above_limit), 0.0);
        assert_eq!(state.gear, 2);
        assert_eq!(state.shift_remaining_s, spec.shift_time_s);
        assert_eq!(force(&mut state, above_limit), 0.0);
        for _ in 0..(spec.shift_time_s / MAX_SUBSTEP_S).ceil() as u32 {
            force(&mut state, above_limit);
        }
        assert!(force(&mut state, above_limit) > 0.0);
        assert_eq!(state.gear, 2);
    }

    #[test]
    fn braking_holds_rest_and_stops_faster_on_dry_ground() {
        let spec = fixture();
        let pedals = Pedals {
            throttle: 0.0,
            brake: 1.0,
            handbrake: false,
            ..Pedals::default()
        };
        let mut dry = motion(25.0);
        let mut damp = motion(25.0);
        let mut dry_state = DynamicsState::default();
        let mut damp_state = DynamicsState::default();
        for _ in 0..240 {
            step_chassis(
                &mut dry,
                &mut dry_state,
                &spec,
                0.0,
                pedals,
                road(1.0),
                MAX_SUBSTEP_S,
            );
            step_chassis(
                &mut damp,
                &mut damp_state,
                &spec,
                0.0,
                pedals,
                road(0.65),
                MAX_SUBSTEP_S,
            );
        }
        assert!(dry.vx < damp.vx);
        for _ in 0..2400 {
            step_chassis(
                &mut dry,
                &mut dry_state,
                &spec,
                0.0,
                pedals,
                road(1.0),
                MAX_SUBSTEP_S,
            );
            assert!(dry.vx >= 0.0, "brakes reversed the car: {}", dry.vx);
        }
        assert!(dry.vx < 1e-6);
        assert_eq!(dry.vy, 0.0);
        assert_eq!(dry.yaw_rate, 0.0);
    }

    #[test]
    fn donor_brakes_preserve_pedal_gain_and_cap_each_axle() {
        let weight = 10_000.0;
        let stock = Some([23_000.0, 13_000.0, 6_000.0]);
        let mut pedals = Pedals {
            brake: 0.5,
            throttle: 0.0,
            handbrake: false,
            ..Pedals::default()
        };
        let (front, rear) = brake_force_limits(pedals, 0.0, weight, stock);
        assert!((front + rear - 8250.0).abs() < 1e-9);
        assert!((front / rear - 23.0 / 13.0).abs() < 1e-9);
        pedals.brake = 1.0;
        assert_eq!(brake_force_limits(pedals, 0.0, weight, stock), (2.0 * front, 2.0 * rear));
        assert_eq!(
            brake_force_limits(pedals, 0.0, weight, Some([7_000.0, 4_000.0, 6_000.0])),
            (7_000.0, 4_000.0),
        );
        pedals.brake = 0.0;
        assert_eq!(
            brake_force_limits(pedals, 0.7, weight, stock),
            brake_force_limits(pedals, 0.7, weight, None),
        );
        pedals.handbrake = true;
        assert_eq!(brake_force_limits(pedals, 0.0, weight, stock), (0.0, 6_000.0));
    }

    #[test]
    fn calibrated_service_braking_only_limits_force_opposing_pavement_motion() {
        let baseline = fixture();
        let spec = RunningGear {
            service_brake_mu: Some(1.10),
            ..baseline
        };
        let mut limit_road = road(1.0);
        limit_road.speed_limit_mps = 1.0;
        let mut grass = road(0.53);
        grass.on_grass = true;
        let service = Pedals {
            brake: 1.0,
            throttle: 0.0,
            handbrake: false,
            ..Pedals::default()
        };
        let coast = Pedals { brake: 0.0, ..service };
        let throttle = Pedals { throttle: 1.0, ..coast };
        let handbrake = Pedals { handbrake: true, ..coast };
        let run_step = |gear: &RunningGear, velocity, steer, inputs, surface| {
            let mut moving = motion(velocity);
            let mut state = DynamicsState::default();
            step_chassis(
                &mut moving,
                &mut state,
                gear,
                steer,
                inputs,
                surface,
                MAX_SUBSTEP_S,
            );
            state
        };
        for speed in [25.0_f64, -25.0] {
            let old = run_step(&baseline, speed, 0.24, service, road(1.0));
            let new = run_step(&spec, speed, 0.24, service, road(1.0));
            for (old, new) in [
                (old.front_axle, new.front_axle),
                (old.rear_axle, new.rear_axle),
            ] {
                assert!(new.longitudinal_n * speed < 0.0);
                assert!(new.longitudinal_n.abs() > old.longitudinal_n.abs());
                let utilization = (new.longitudinal_n / (1.10 * new.load_n))
                    .hypot(new.lateral_n / (baseline.tire_mu * new.load_n));
                assert!(
                    utilization > 0.50 && utilization <= 1.05,
                    "service braking utilization out of physical envelope: {utilization}"
                );
            }
        }
        for (pedals, surface) in [
            (coast, road(1.0)),
            (throttle, road(1.0)),
            (handbrake, road(1.0)),
            (coast, limit_road),
            (service, grass),
        ] {
            let old = run_step(&baseline, 25.0, 0.24, pedals, surface);
            let new = run_step(&spec, 25.0, 0.24, pedals, surface);
            assert_eq!(new.ax_mps2, old.ax_mps2);
            assert_eq!(new.ay_mps2, old.ay_mps2);
        }
        let held = run_step(&spec, 0.0, 0.0, service, road(1.0));
        assert_eq!(held.ax_mps2, 0.0);
    }

    #[test]
    fn saturated_longitudinal_force_shares_lateral_grip() {
        let (drive, lateral) = axle_force(8000.0, 0.06, 4000.0, 1.0, 1.0, 9.0);
        let (_, coast_lateral) = axle_force(0.0, 0.06, 4000.0, 1.0, 1.0, 9.0);
        assert!((drive.hypot(lateral) - 4000.0).abs() < 1e-8);
        assert!(lateral.abs() < coast_lateral.abs());
        assert_eq!(axle_force(5000.0, 0.06, 0.0, 1.0, 1.0, 9.0), (0.0, 0.0));
    }

    #[test]
    fn lateral_ellipse_axis_changes_cornering_and_preserves_straight_line_force() {
        let (drive, _) = axle_force(8000.0, 0.0, 4000.0, 1.0, 0.87, 9.0);
        let (_, lateral) = axle_force(0.0, 0.22, 4000.0, 1.0, 0.87, 9.0);
        let (mixed_x, mixed_y) = axle_force(8000.0, 0.22, 4000.0, 1.0, 0.87, 9.0);
        assert_eq!(drive, 4000.0);
        assert!((lateral.abs() - 3480.0).abs() < 1e-8);
        assert!(mixed_x.abs() < 4000.0 && mixed_y.abs() < 3480.0);
        assert!(((mixed_x / 4000.0).hypot(mixed_y / 3480.0) - 1.0).abs() < 1e-8);
    }

    #[test]
    fn steering_at_rest_cannot_propel_or_turn_the_car() {
        let spec = fixture();
        let mut stopped = motion(0.0);
        let mut state = DynamicsState::default();
        let inputs = Pedals {
            throttle: 0.0,
            brake: 0.0,
            handbrake: false,
            ..Pedals::default()
        };
        for _ in 0..240 {
            step_chassis(
                &mut stopped,
                &mut state,
                &spec,
                STEER_LIMIT_RAD,
                inputs,
                road(1.0),
                MAX_SUBSTEP_S,
            );
        }
        assert_eq!(
            (stopped.vx, stopped.vy, stopped.heading, stopped.yaw_rate),
            (0.0, 0.0, 0.0, 0.0)
        );
    }

    #[test]
    fn steering_mirrors_lateral_motion_and_yaw() {
        let spec = fixture();
        let pedals = Pedals {
            throttle: 0.2,
            brake: 0.0,
            handbrake: false,
            ..Pedals::default()
        };
        let mut left = motion(22.0);
        let mut right = motion(22.0);
        let mut left_state = DynamicsState::default();
        let mut right_state = DynamicsState::default();
        for _ in 0..240 {
            step_chassis(
                &mut left,
                &mut left_state,
                &spec,
                0.06,
                pedals,
                road(1.0),
                MAX_SUBSTEP_S,
            );
            step_chassis(
                &mut right,
                &mut right_state,
                &spec,
                -0.06,
                pedals,
                road(1.0),
                MAX_SUBSTEP_S,
            );
        }
        assert!(left.heading > 0.0 && right.heading < 0.0);
        assert!((left.vx - right.vx).abs() < 1e-8);
        assert!((left.vy + right.vy).abs() < 1e-8);
        assert!((left.yaw_rate + right.yaw_rate).abs() < 1e-8);
    }

    #[test]
    fn toyota_dual_mode_4ws_matches_factory_turning_circle_and_phase_crossover() {
        let track = frankenrace_runtimes::ffi::c_build_track();
        let template = crate::physics::create_car(&track, crate::CAR_DEFS[0], 0);
        for id in ["gran-turismo-4/gt4_toyt0049", "gran-turismo-4/gt4_toyt0011"] {
            let gear = crate::car_catalog()
                .by_id(id)
                .expect("catalog ID present")
                .running_gear();
            let law = gear.rear_steering.expect("factory 4WS law present");
            let lock = gear.steering_lock_rad;
            assert!((law.rear_angle_rad(lock, lock, 1.0) + 5.0_f64.to_radians()).abs() < 1e-12);
            assert!(law.rear_angle_rad(lock, lock, 40.0 / 3.6).abs() < 1e-12);
            assert!((law.rear_angle_rad(lock, lock, 70.0 / 3.6) - 5.0_f64.to_radians()).abs() < 1e-12);
            assert!((law.rear_angle_rad(lock, lock, -1.0) + 5.0_f64.to_radians()).abs() < 1e-12);

            // Standstill with full 4WS lock must not drift.
            let mut parked = template.clone();
            (parked.x, parked.y, parked.angle, parked.ang_vel, parked.vx, parked.vy) =
                (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            parked.steer = 1.0;
            parked.wheel_angle = lock;
            parked.brake = 1.0;
            for _ in 0..240 {
                advance(&mut parked, &gear, 1.0, false, 0.0, f64::INFINITY, 1.0 / 120.0);
            }
            assert!(parked.x.hypot(parked.y) < 1e-12 && parked.angle.abs() < 1e-12);
            assert!((parked.dynamics.rear_wheel_angle_rad + 5.0_f64.to_radians()).abs() < 1e-9);

            // Low-speed full-lock outer front tire-center radius matches Toyota's 4.7 m factory figure
            // in both directions, forward and reverse, at 120 and 240 Hz.
            let front_track = gear.front_track_m.expect("front track present");
            let rear_arm = gear.front_weight * gear.wheelbase_m;
            let front_arm = gear.wheelbase_m - rear_arm;
            for hz in [120_u32, 240] {
                let dt = 1.0 / hz as f64;
                for (speed_mps, reverse) in [(1.0, false), (-1.0, true)] {
                    for turn in [-1.0_f64, 1.0] {
                        let mut car = template.clone();
                        (car.x, car.y, car.angle, car.ang_vel, car.vy) = (0.0, 0.0, 0.0, 0.0, 0.0);
                        car.vx = speed_mps * WORLD_UNITS_PER_METER;
                        car.v_fwd = car.vx;
                        car.speed = car.vx.abs();
                        car.steer = turn;
                        car.wheel_angle = turn * lock;
                        car.dynamics.reverse_selected = reverse;
                        let direction = if reverse { -1.0 } else { 1.0 };
                        let mut integral = 0.0;
                        let mut sweep = 0.0;
                        let mut outer_arc = 0.0;
                        let outer_front = |c: &crate::types::CarState| {
                            let (s, cs) = c.angle.sin_cos();
                            let x = c.x / WORLD_UNITS_PER_METER;
                            let y = c.y / WORLD_UNITS_PER_METER;
                            let y_out = -turn * front_track * 0.5;
                            [x + front_arm * cs - y_out * s, y + front_arm * s + y_out * cs]
                        };
                        for tick in 0..(120 * hz) {
                            let prev = outer_front(&car);
                            let heading = car.angle;
                            let err = 1.0 - car.speed / WORLD_UNITS_PER_METER;
                            integral = (integral + 0.4 * err * dt).clamp(-0.2, 0.6);
                            let effort = integral + 0.55 * err;
                            car.throttle = effort.clamp(0.0, 1.0);
                            car.brake = (-effort).clamp(0.0, 1.0);
                            advance(&mut car, &gear, 1.0, false, 0.0, f64::INFINITY, dt);
                            if tick < 10 * hz {
                                continue;
                            }
                            let step = turn * direction * crate::physics::norm_angle(car.angle - heading);
                            assert!(step > 0.0, "{id} reverse={reverse} turn={turn}: wrong turn sense");
                            let frac = ((TAU - sweep) / step).min(1.0);
                            let next = outer_front(&car);
                            outer_arc += (next[0] - prev[0]).hypot(next[1] - prev[1]) * frac;
                            sweep += step;
                            if sweep >= TAU {
                                break;
                            }
                        }
                        assert!(sweep >= TAU, "{id} did not complete circle");
                        let outer_radius_m = outer_arc / TAU;
                        let front_only_radius_m =
                            gear.wheelbase_m / gear.steering_lock_rad.sin() + 0.5 * front_track;
                        assert!(
                            outer_radius_m > 3.5
                                && outer_radius_m < front_only_radius_m
                                && outer_radius_m < 4.7,
                            "{id} hz={hz} reverse={reverse} turn={turn}: outer radius {outer_radius_m:.4} m vs 2WS {front_only_radius_m:.4} m"
                        );
                        assert!(
                            (car.dynamics.rear_wheel_angle_rad + turn * 5.0_f64.to_radians()).abs() < 1e-6
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn five_drive_layouts_exhibit_authentic_gt4_handling_signatures() {
        let catalog = crate::car_catalog();
        let ff = catalog.by_id("gran-turismo-4/gt4_hond0036").unwrap().running_gear(); // DC5 Integra Type R (FF, 61/39, Helical LSD)
        let fr = catalog.by_id("gran-turismo-4/gt4_bmw_0010").unwrap().running_gear(); // BMW M3 '04 (FR, 50/50, Mechanical LSD, 225/255)
        let mr = catalog.by_id("gran-turismo-4/gt4_hond0031").unwrap().running_gear(); // NSX Type R '02 (MR, 45/55, Helical LSD, 215/255)
        let rr = catalog.by_id("gran-turismo-4/gt4_ruf_0005").unwrap().running_gear(); // RUF CTR Yellow Bird '87 (RR, 40/60, Twin-Turbo, Mechanical LSD)
        let awd_evo = catalog.by_id("gran-turismo-4/gt4_mits0046").unwrap().running_gear(); // Evo VIII MR GSR '04 (4WD, 30/70, Rear AYC)
        let awd_gtr = catalog.by_id("gran-turismo-4/gt4_niss0051").unwrap().running_gear(); // R34 GT-R V-spec II '00 (4WD, ATTESA E-TS)

        let corner_run = |spec: &RunningGear, speed_mps: f64, steer: f64, throttle: f64, steps: usize| {
            let mut m = motion(speed_mps);
            let mut s = DynamicsState::default();
            let pedals = Pedals { throttle, brake: 0.0, handbrake: false, ..Pedals::default() };
            for _ in 0..steps {
                step_chassis(&mut m, &mut s, spec, steer, pedals, road(1.0), MAX_SUBSTEP_S);
            }
            (m, s)
        };

        // 1. FF (DC5 Integra): steady-state off-throttle understeer (|front_slip| > |rear_slip|),
        //    plus stronger power-on understeer (yaw rate drops on full throttle) and helical LSD transfer.
        let (ff_coast_m, ff_coast_s) = corner_run(&ff, 22.0, 0.08, 0.0, 240);
        let (ff_power_m, ff_power_s) = corner_run(&ff, 22.0, 0.08, 1.0, 240);
        assert!(
            ff_coast_s.front_slip_rad.abs() > ff_coast_s.rear_slip_rad.abs(),
            "61/39 FF must understeer off-throttle: front={}, rear={}",
            ff_coast_s.front_slip_rad, ff_coast_s.rear_slip_rad
        );
        assert!(
            ff_power_m.yaw_rate < ff_coast_m.yaw_rate,
            "FF must exhibit power-on understeer: power_yaw={}, coast_yaw={}",
            ff_power_m.yaw_rate, ff_coast_m.yaw_rate
        );
        assert!(
            ff_power_s.attitude.roll_rad > 0.01,
            "FF cornering must roll body toward outside wheels: roll={}",
            ff_power_s.attitude.roll_rad
        );

        // 2. FR (BMW M3): power-on oversteer increases rear slip & yaw vs coasting, with mechanical LSD locking.
        let (_, fr_coast_s) = corner_run(&fr, 22.0, 0.10, 0.0, 240);
        let (_, fr_power_s) = corner_run(&fr, 22.0, 0.10, 1.0, 240);
        assert!(
            fr_power_s.rear_slip_rad.abs() > fr_coast_s.rear_slip_rad.abs(),
            "FR full throttle must build rear slip angle: power={}, coast={}",
            fr_power_s.rear_slip_rad, fr_coast_s.rear_slip_rad
        );
        assert!(
            fr_power_s.lsd_transfer_nm[1].abs() > 1.0,
            "FR mechanical rear LSD must transfer torque under cornering power: {:?}",
            fr_power_s.lsd_transfer_nm
        );

        // 3. MR (NSX Type R): lower yaw inertia gives crisper initial turn-in yaw acceleration than FR M3,
        //    and 55% rear weight + staggered 215/255 tires sustain higher corner-exit forward acceleration.
        let (mr_init_m, _) = corner_run(&mr, 22.0, 0.08, 0.0, 24);
        let (fr_init_m, _) = corner_run(&fr, 22.0, 0.08, 0.0, 24);
        assert!(
            mr_init_m.yaw_rate > fr_init_m.yaw_rate,
            "MR NSX-R must turn in crisper than heavier FR M3: mr={}, fr={}",
            mr_init_m.yaw_rate, fr_init_m.yaw_rate
        );

        // 4. RR (RUF Yellow Bird): twin-turbo boost spools from low to high under throttle,
        //    and at limit cornering (40/60 rear-heavy + stiff rear springs + high engine braking)
        //    produces a distinctly higher rear-to-front slip ratio than the 61/39 FF DC5.
        let (_, rr_coast_s) = corner_run(&rr, 25.0, 0.11, 0.0, 240);
        let (_, rr_power_s) = corner_run(&rr, 25.0, 0.11, 1.0, 240);
        let (_, ff_limit_s) = corner_run(&ff, 25.0, 0.11, 0.0, 240);
        assert!(rr.turbo.is_some(), "Yellow Bird must carry GT4 TURBINEKIT turbo spec");
        assert!(
            rr_power_s.turbo_boost > rr_coast_s.turbo_boost + 0.5,
            "Yellow Bird turbo must spool under load: power={}, coast={}",
            rr_power_s.turbo_boost, rr_coast_s.turbo_boost
        );
        let ff_ratio = ff_limit_s.rear_slip_rad.abs() / ff_limit_s.front_slip_rad.abs().max(1e-6);
        let rr_ratio = rr_coast_s.rear_slip_rad.abs() / rr_coast_s.front_slip_rad.abs().max(1e-6);
        assert!(
            rr_ratio > ff_ratio,
            "RR Yellow Bird must be more rear-biased near the limit than FF DC5: rr={rr_ratio}, ff={ff_ratio}"
        );

        // 5. 4WD (Evo VIII AYC + R34 ATTESA E-TS):
        //    Evo VIII AYC biases torque to outside rear wheel and produces higher yaw rate than identical Open diff.
        let mut evo_open = awd_evo;
        evo_open.rear_diff = crate::driveline::AxleDiffSpec::default();
        let (evo_ayc_m, evo_ayc_s) = corner_run(&awd_evo, 20.0, 0.12, 1.0, 240);
        let (evo_open_m, _) = corner_run(&evo_open, 20.0, 0.12, 1.0, 240);
        assert!(
            evo_ayc_s.lsd_transfer_nm[1] > 40.0,
            "Evo VIII AYC must actively bias rear torque to outside right wheel in left turn: {:?}",
            evo_ayc_s.lsd_transfer_nm
        );
        assert!(
            evo_ayc_m.yaw_rate > evo_open_m.yaw_rate,
            "Evo VIII AYC must sharpen cornering yaw rate vs open rear diff: ayc={}, open={}",
            evo_ayc_m.yaw_rate, evo_open_m.yaw_rate
        );

        // R34 GT-R ATTESA E-TS shifts front torque share upward from 20% baseline under rear wheelspin.
        let mut gtr_m = motion(6.0);
        let mut gtr_s = DynamicsState::default();
        let full = Pedals { throttle: 1.0, brake: 0.0, handbrake: false, ..Pedals::default() };
        let mut peak_front_share = 0.0_f64;
        for _ in 0..240 {
            step_chassis(&mut gtr_m, &mut gtr_s, &awd_gtr, 0.0, full, road(0.75), MAX_SUBSTEP_S);
            peak_front_share = peak_front_share.max(gtr_s.active_front_drive_fraction);
        }
        assert!(
            peak_front_share > 0.25,
            "R34 ATTESA E-TS must dynamically transfer torque forward on rear slip: peak={peak_front_share}"
        );
    }

    #[test]
    fn abs_preserves_steering_while_pre_1978_non_abs_and_handbrake_lock_wheels() {
        let catalog = crate::car_catalog();
        let m3 = catalog.by_id("gran-turismo-4/gt4_bmw_0010").unwrap().running_gear();
        let mut m3_no_abs = m3;
        m3_no_abs.abs_enabled = [false, false];

        let panic = Pedals { throttle: 0.0, brake: 1.0, handbrake: false, ..Pedals::default() };
        let mut m_abs = motion(30.0);
        let mut s_abs = DynamicsState::default();
        let mut m_lock = motion(30.0);
        let mut s_lock = DynamicsState::default();
        let mut abs_triggered = false;
        let mut front_locked = false;
        for _ in 0..120 {
            step_chassis(&mut m_abs, &mut s_abs, &m3, 0.14, panic, road(1.0), MAX_SUBSTEP_S);
            step_chassis(&mut m_lock, &mut s_lock, &m3_no_abs, 0.14, panic, road(1.0), MAX_SUBSTEP_S);
            abs_triggered |= s_abs.wheels[FL].abs_active || s_abs.wheels[FR].abs_active;
            front_locked |= s_lock.wheels[FL].locked || s_lock.wheels[FR].locked;
        }
        assert!(abs_triggered, "Modern M3 must trigger ABS under full panic braking");
        assert!(front_locked, "Non-ABS car must lock front wheels under excessive panic braking");
        assert!(
            m_abs.heading.abs() > m_lock.heading.abs() * 1.4,
            "ABS must preserve far more steering authority than locked fronts: abs_hdg={}, lock_hdg={}",
            m_abs.heading, m_lock.heading
        );

        // Pulling handbrake on modern ABS car locks the rears cleanly.
        let hb = Pedals { throttle: 0.0, brake: 0.0, handbrake: true, ..Pedals::default() };
        let mut m_hb = motion(22.0);
        let mut s_hb = DynamicsState::default();
        for _ in 0..48 {
            step_chassis(&mut m_hb, &mut s_hb, &m3, 0.12, hb, road(1.0), MAX_SUBSTEP_S);
        }
        assert!(
            s_hb.wheels[RL].locked && s_hb.wheels[RR].locked,
            "Handbrake must bypass rear ABS and lock both rear wheels"
        );
    }

    #[test]
    fn chaparral_2j_fan_and_slr_active_wing_generate_expected_aero_downforce() {
        let catalog = crate::car_catalog();
        let chap = catalog.by_id("gran-turismo-4/gt4_chap0002").unwrap().running_gear();
        let slr = catalog.by_id("gran-turismo-4/gt4_mbnz0018").unwrap().running_gear();

        let coast = Pedals::default();
        let mut s_chap = DynamicsState::default();
        step_chassis(&mut motion(5.0), &mut s_chap, &chap, 0.0, coast, road(1.0), MAX_SUBSTEP_S);
        let chap_aero = s_chap.front_axle.aero_load_n + s_chap.rear_axle.aero_load_n;
        assert!(
            (chap_aero - 2940.0).abs() < 50.0,
            "Chaparral 2J fan suction must produce ~2940 N downforce even at 5 m/s: {chap_aero}"
        );

        let mut s_slr_slow = DynamicsState::default();
        let mut s_slr_fast = DynamicsState::default();
        step_chassis(&mut motion(15.0), &mut s_slr_slow, &slr, 0.0, coast, road(1.0), MAX_SUBSTEP_S);
        step_chassis(&mut motion(45.0), &mut s_slr_fast, &slr, 0.0, coast, road(1.0), MAX_SUBSTEP_S);
        let slow_k = s_slr_slow.rear_axle.aero_load_n / (15.0 * 15.0);
        let fast_k = s_slr_fast.rear_axle.aero_load_n / (45.0 * 45.0);
        assert!(
            fast_k > slow_k + 0.15,
            "SLR active rear wing must increase rear aero coefficient above 100 km/h: slow_k={slow_k}, fast_k={fast_k}"
        );
    }

    #[test]
    fn four_wheel_solver_converges_across_120_240_and_480_hz_for_all_drive_types() {
        let catalog = crate::car_catalog();
        for id in [
            "gran-turismo-4/gt4_hond0036", // FF
            "gran-turismo-4/gt4_bmw_0010", // FR
            "gran-turismo-4/gt4_hond0031", // MR
            "gran-turismo-4/gt4_ruf_0005", // RR
            "gran-turismo-4/gt4_mits0046", // 4WD
            "gran-turismo-4/gt4_mazd0013", // High-downforce Group C
        ] {
            let spec = catalog.by_id(id).unwrap().running_gear();
            let mut results = Vec::new();
            for hz in [240_u32, 480] {
                let dt = 1.0 / f64::from(hz);
                let mut m = motion(24.0);
                let mut s = DynamicsState::default();
                let pedals = Pedals { throttle: 0.7, brake: 0.0, handbrake: false, ..Pedals::default() };
                for _ in 0..hz {
                    step_chassis(&mut m, &mut s, &spec, 0.09, pedals, road(1.0), dt);
                }
                results.push((m.vx, m.vy, m.yaw_rate, s.attitude.roll_rad));
            }
            let (vx, vy, yaw, roll) = results[0];
            assert!((vx - results[1].0).abs() < 0.12, "{id}: vx {vx} vs {}", results[1].0);
            assert!((vy - results[1].1).abs() < 0.12, "{id}: vy {vy} vs {}", results[1].1);
            assert!((yaw - results[1].2).abs() < 0.02, "{id}: yaw {yaw} vs {}", results[1].2);
            assert!((roll - results[1].3).abs() < 0.004, "{id}: roll {roll} vs {}", results[1].3);
        }
    }

    #[test]
    fn split_surface_braking_pulls_toward_high_grip_and_curb_excites_roll() {
        let m3 = crate::car_catalog()
            .by_id("gran-turismo-4/gt4_bmw_0010")
            .unwrap()
            .running_gear();
        let tarmac = CornerSurface::default();
        let grass = CornerSurface {
            on_grass: true,
            on_curb: false,
            grip_multiplier: 0.53,
            rolling_multiplier: 3.0,
            curb_bump_mps2: 0.0,
            ..CornerSurface::default()
        };
        let panic = Pedals { throttle: 0.0, brake: 1.0, handbrake: false, ..Pedals::default() };

        // Left wheels on tarmac, right wheels on grass -> braking pulls nose LEFT (+yaw).
        let mut m_left_good = motion(25.0);
        let mut s_left_good = DynamicsState::default();
        let left_road = Road::new(1.0, false, 0.0, f64::INFINITY, [0.0; 2])
            .with_corners([tarmac, grass, tarmac, grass]);

        // Mirrored: right wheels on tarmac, left wheels on grass -> braking pulls nose RIGHT (-yaw).
        let mut m_right_good = motion(25.0);
        let mut s_right_good = DynamicsState::default();
        let right_road = Road::new(1.0, false, 0.0, f64::INFINITY, [0.0; 2])
            .with_corners([grass, tarmac, grass, tarmac]);

        for _ in 0..96 {
            step_chassis(&mut m_left_good, &mut s_left_good, &m3, 0.0, panic, left_road, MAX_SUBSTEP_S);
            step_chassis(&mut m_right_good, &mut s_right_good, &m3, 0.0, panic, right_road, MAX_SUBSTEP_S);
        }
        assert!(
            m_left_good.heading > 0.02 && m_left_good.yaw_rate > 0.05,
            "left-tarmac/right-grass braking must pull nose left: hdg={}, yaw={}",
            m_left_good.heading, m_left_good.yaw_rate
        );
        assert!(
            (m_left_good.heading + m_right_good.heading).abs() < 1e-9,
            "split-mu yaw must mirror identically"
        );
        assert!(s_left_good.wheels[FR].on_grass && !s_left_good.wheels[FL].on_grass);

        // Single-side curb strike excites body roll while conserving total vertical load.
        let curb = CornerSurface {
            on_grass: false,
            on_curb: true,
            grip_multiplier: 0.90,
            rolling_multiplier: 1.25,
            curb_bump_mps2: 2.5,
            ..CornerSurface::default()
        };
        let curb_road = Road::new(1.0, false, 0.0, f64::INFINITY, [0.0; 2])
            .with_corners([tarmac, curb, tarmac, curb]);
        let mut m_curb = motion(20.0);
        let mut s_curb = DynamicsState::default();
        for _ in 0..24 {
            step_chassis(&mut m_curb, &mut s_curb, &m3, 0.0, Pedals::default(), curb_road, MAX_SUBSTEP_S);
        }
        assert!(s_curb.attitude.roll_rad.abs() > 1e-4, "curb strike must excite suspension roll");
        assert!(s_curb.wheels[FR].on_curb && !s_curb.wheels[FL].on_curb);
        let total_load: f64 = s_curb.wheels.iter().map(|w| w.load_n).sum();
        assert!((total_load - m3.operating_mass_kg() * GRAVITY).abs() < 1e-6);
    }

    #[test]
    fn driver_assists_tcs_asm_and_abs_override_behave_physically() {
        use crate::vehicle::{AbsMode, DriverAssists};
        let cat = crate::car_catalog();
        let stock = cat.by_id("gran-turismo-4/gt4_bmw_0005").unwrap().running_gear();

        // 1. TCS reduces rear wheelspin on a wet-surface launch.
        let mut with_tcs = stock;
        with_tcs.assists = DriverAssists {
            tcs_level: 5,
            asm_enabled: false,
            abs_mode: AbsMode::Stock,
        };
        let wet_road = Road::new(0.45, false, 0.0, f64::INFINITY, [0.0; 2]);
        let launch = Pedals { throttle: 1.0, ..Pedals::default() };
        let (mut m_off, mut s_off) = (motion(4.0), DynamicsState::default());
        let (mut m_tcs, mut s_tcs) = (motion(4.0), DynamicsState::default());
        let mut tcs_fired = false;
        let mut max_slip_off = 0.0_f64;
        let mut max_slip_tcs = 0.0_f64;
        for _ in 0..160 {
            step_chassis(&mut m_off, &mut s_off, &stock, 0.0, launch, wet_road, MAX_SUBSTEP_S);
            step_chassis(&mut m_tcs, &mut s_tcs, &with_tcs, 0.0, launch, wet_road, MAX_SUBSTEP_S);
            tcs_fired |= s_tcs.tcs_active;
            max_slip_off = max_slip_off.max(s_off.wheels[RL].slip_ratio);
            max_slip_tcs = max_slip_tcs.max(s_tcs.wheels[RL].slip_ratio);
        }
        assert!(tcs_fired, "TCS level 5 must intervene during wet launch wheelspin");
        assert!(
            max_slip_tcs < max_slip_off * 0.75,
            "TCS must substantially cut driven-wheel slip: tcs={max_slip_tcs:.3} vs off={max_slip_off:.3}"
        );

        // 2. ASM damps an oversteer yaw perturbation via outside-front braking.
        let mut with_asm = stock;
        with_asm.assists.asm_enabled = true;
        let dry_road = Road::new(1.0, false, 0.0, f64::INFINITY, [0.0; 2]);
        let mut m_free = Motion { vx: 28.0, vy: -4.5, heading: 0.0, yaw_rate: 1.1 };
        let mut s_free = DynamicsState::default();
        let mut m_asm = Motion { vx: 28.0, vy: -4.5, heading: 0.0, yaw_rate: 1.1 };
        let mut s_asm = DynamicsState::default();
        let mut asm_fired = false;
        for _ in 0..80 {
            step_chassis(&mut m_free, &mut s_free, &stock, 0.05, launch, dry_road, MAX_SUBSTEP_S);
            step_chassis(&mut m_asm, &mut s_asm, &with_asm, 0.05, launch, dry_road, MAX_SUBSTEP_S);
            asm_fired |= s_asm.asm_active;
        }
        assert!(asm_fired, "ASM must intervene on oversteer yaw perturbation");
        assert!(
            m_asm.yaw_rate.abs() < m_free.yaw_rate.abs(),
            "ASM must reduce oversteer yaw rate: asm={:.3} vs free={:.3}",
            m_asm.yaw_rate, m_free.yaw_rate
        );

        // 3. ABS override Off allows wheel lockup under panic braking; On prevents it.
        let mut no_abs = stock;
        no_abs.assists.abs_mode = AbsMode::Off;
        let panic = Pedals { brake: 1.0, ..Pedals::default() };
        let (mut m_abs, mut s_abs) = (motion(28.0), DynamicsState::default());
        let (mut m_no, mut s_no) = (motion(28.0), DynamicsState::default());
        let mut saw_abs = false;
        let mut saw_lock = false;
        for _ in 0..90 {
            step_chassis(&mut m_abs, &mut s_abs, &stock, 0.0, panic, dry_road, MAX_SUBSTEP_S);
            step_chassis(&mut m_no, &mut s_no, &no_abs, 0.0, panic, dry_road, MAX_SUBSTEP_S);
            saw_abs |= s_abs.wheels[FL].abs_active;
            saw_lock |= s_no.wheels[FL].locked;
        }
        assert!(saw_abs, "Stock ABS should modulate front wheels under panic braking");
        assert!(saw_lock, "ABS Off override must allow front wheel lockup");
    }

    #[test]
    fn garage_setup_applies_and_resets_suspension_lsd_and_awd_tuning() {
        use crate::vehicle::{AbsMode, DriverAssists, GarageSetup};
        let cat = crate::car_catalog();
        let gtr = cat.by_id("gran-turismo-4/gt4_niss0029").unwrap().running_gear();
        assert!(gtr.is_awd(), "GT-R must be detected as AWD");

        let stock_setup = GarageSetup::from_gear(&gtr, DriverAssists::default());
        let mut unedited = gtr;
        stock_setup.apply_to(&mut unedited);
        assert_eq!(unedited.front_drive_fraction, gtr.front_drive_fraction);
        assert_eq!(unedited.suspension, gtr.suspension);

        let mut tuned = stock_setup;
        tuned.customized = true;
        tuned.assists = DriverAssists { tcs_level: 3, asm_enabled: true, abs_mode: AbsMode::On };
        tuned.front_spring_scale = 1.5;
        tuned.rear_stabilizer = 6.0;
        tuned.camber_front_deg = 2.5;
        tuned.toe_rear_deg = 0.25;
        tuned.lsd_rear_accel = 45.0;
        tuned.awd_front_pct = 35.0;

        let mut modified = gtr;
        tuned.apply_to(&mut modified);
        let base_susp = gtr.effective_suspension();
        let mod_susp = modified.effective_suspension();
        assert!((mod_susp.front_spring_rate_n_m - base_susp.front_spring_rate_n_m * 1.5).abs() < 1e-3);
        assert_eq!(mod_susp.rear_stabilizer, 6.0);
        assert_eq!(mod_susp.camber_front_deg, 2.5);
        assert!((mod_susp.toe_rear_rad - 0.25_f64.to_radians()).abs() < 1e-9);
        assert_eq!(modified.rear_diff.accel, 45.0);
        assert!((modified.front_drive_fraction - 0.35).abs() < 1e-9);
        assert_eq!(modified.assists.tcs_level, 3);
        assert!(modified.assists.asm_enabled);
        assert_eq!(modified.assists.abs_mode, AbsMode::On);
    }
}
