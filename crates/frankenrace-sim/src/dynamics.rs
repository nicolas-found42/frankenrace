use crate::car_catalog::WORLD_UNITS_PER_METER;
use crate::motorcycle::step_lean;
use crate::types::CarState;
use crate::vehicle::{CvtRange, RunningGear};
use std::f64::consts::{PI, TAU};

const GRAVITY: f64 = 9.81;
const AIR_DENSITY: f64 = 1.225;
const MAX_SUBSTEP_S: f64 = 1.0 / 240.0;

pub(crate) fn chassis_substeps(dt: f64) -> usize {
    (dt / MAX_SUBSTEP_S).next_down().ceil().max(1.0) as usize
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
    advance_on_road_with_policy(car, spec, road, dt, ShiftPolicy::Automatic);
}

#[derive(Clone, Copy, Default)]
enum ShiftPolicy {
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
    if dt <= 0.0 || !dt.is_finite() {
        return;
    }

    let steps = chassis_substeps(dt);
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
    for _ in 0..steps {
        car.wheel_angle += (steer_target - car.wheel_angle) * -(-15.0 * step_s).exp_m1();
        step_chassis(
            &mut motion,
            &mut state,
            spec,
            car.wheel_angle,
            pedals,
            road,
            step_s,
        );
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

#[derive(Clone, Copy)]
pub(crate) struct Road {
    grip: f64,
    on_grass: bool,
    rolling_multiplier: f64,
    drag_multiplier: f64,
    speed_limit_mps: f64,
    gradient: [f64; 2],
}

impl Road {
    /// `gradient` is signed rise per horizontal meter on the world X/Y axes.
    pub(crate) fn new(grip: f64, on_grass: bool, draft: f64, speed_limit_mps: f64, gradient: [f64; 2]) -> Self {
        Self {
            grip: grip.max(0.0) * if on_grass { 0.53 } else { 1.0 },
            on_grass,
            rolling_multiplier: if on_grass { 3.0 } else { 1.0 },
            drag_multiplier: 1.0 - 0.22 * draft.clamp(0.0, 1.0),
            speed_limit_mps,
            gradient,
        }
    }
}

fn scale_along_grade([x, y]: [f64; 2], [grade_x, grade_y]: [f64; 2], factor: f64) -> [f64; 2] {
    let along_grade = (x * grade_x + y * grade_y) * factor;
    [x + grade_x * along_grade, y + grade_y * along_grade]
}

fn step_chassis(
    motion: &mut Motion,
    state: &mut DynamicsState,
    spec: &RunningGear,
    steer: f64,
    pedals: Pedals,
    road: Road,
    dt: f64,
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
    let driven_speed = rear_long + spec.front_drive_fraction * (front_long - rear_long);
    let engine_force = drive_force_with_policy(
        state, spec, driven_speed, throttle, dt, u, pedals.shift_policy,
    );
    let limiter_brake = ((forward_speed - road.speed_limit_mps) * 0.16).clamp(0.0, 1.0);
    let (front_brake, rear_brake) =
        brake_force_limits(pedals, limiter_brake, weight, spec.brake_force_caps_n);
    let front_drive = engine_force * spec.front_drive_fraction;
    let rear_drive = engine_force - front_drive;
    let static_load = weight * normal_fraction;
    let total_aero = aero_load(spec.lift_area_m2, speed);
    let tyre_load = (static_load + total_aero).max(0.0);
    let (front_aero, front_base_load) = if let Some([front_area, _]) = spec.axle_lift_area_m2 {
        let front_aero = aero_load(front_area, speed);
        (front_aero, static_load * spec.front_weight + front_aero)
    } else {
        (total_aero * spec.front_weight, tyre_load * spec.front_weight)
    };
    let front_load = (front_base_load
        - mass * state.load_acceleration * spec.operating_cg_height_m() / spec.wheelbase_m)
        .clamp(0.0, tyre_load);
    let rear_load = tyre_load - front_load;
    let longitudinal_mu = spec.tire_mu * road.grip;
    let lateral_mu = spec.lateral_mu.unwrap_or(spec.tire_mu) * road.grip;

    // Split the available stopping impulse between the axles. Using the full CG
    // momentum at each axle would let the brakes reverse the car in one step.
    let front_target = front_drive
        - braking_force(
            front_long,
            front_drive + (gravity_u * steer_cos + gravity_v * steer_sin) / normal_fraction
                * mass * FRONT_BRAKE_FRACTION,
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
        spec.service_brake_mu.unwrap_or(spec.tire_mu) * road.grip
    } else {
        longitudinal_mu
    };
    let (mut front_fx, mut front_fy) = axle_force(
        front_target,
        front_slip,
        front_load,
        if front_target * front_long < 0.0 {
            service_mu
        } else {
            longitudinal_mu
        },
        lateral_mu,
        spec.cornering_stiffness_per_load[0],
    );
    let (mut rear_fx, mut rear_fy) = axle_force(
        rear_target,
        rear_slip,
        rear_load,
        if rear_target * rear_long < 0.0 {
            service_mu
        } else {
            longitudinal_mu
        },
        lateral_mu,
        spec.cornering_stiffness_per_load[1],
    );
    if road.gradient != [0.0; 2] && throttle == 0.0 && pedals.brake.max(limiter_brake) > 0.0
        && speed < 0.025 && motion.yaw_rate.abs() < 0.02
    {
        // Near rest, solve for the brake and lateral tire reactions that
        // would stop all three planar degrees of freedom this substep.
        let hold_x = -mass * (u / dt + gravity_u / normal_fraction);
        let hold_y = -mass * (v / dt + gravity_v / normal_fraction);
        let hold_yaw = -inertia * motion.yaw_rate / dt;
        let front_x = hold_x * FRONT_BRAKE_FRACTION;
        let front_y = (hold_yaw + rear_arm * hold_y) / spec.wheelbase_m;
        let front_long = front_x * steer_cos + front_y * steer_sin;
        let front_lat = -front_x * steer_sin + front_y * steer_cos;
        let rear_x = hold_x - front_x;
        let rear_y = hold_y - front_y;
        let rear_hold_long = rear_x * rear_cos + rear_y * rear_sin;
        let rear_hold_lat = -rear_x * rear_sin + rear_y * rear_cos;
        if static_tire_reaction_fits(front_long, front_lat, front_brake, front_load, longitudinal_mu, lateral_mu)
            && static_tire_reaction_fits(rear_hold_long, rear_hold_lat, rear_brake, rear_load, longitudinal_mu, lateral_mu)
        {
            front_fx = front_long;
            front_fy = front_lat;
            rear_fx = rear_hold_long;
            rear_fy = rear_hold_lat;
        }
    }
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
        road.gradient, -normal_fraction.powi(2) / (1.0 + normal_fraction),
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
        && u.abs() < 0.15
        && next_u * u <= 0.0
        && v.abs() < 0.05
        && motion.yaw_rate.abs() < 0.05
    {
        motion.vx -= next_u * cos;
        motion.vy -= next_u * sin;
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
    state.front_slip_rad = front_slip;
    state.rear_slip_rad = rear_slip;
    state.front_axle = AxleForces {
        aero_load_n: front_aero,
        load_n: front_load,
        longitudinal_n: front_fx,
        lateral_n: front_fy,
    };
    state.rear_axle = AxleForces {
        aero_load_n: total_aero - front_aero,
        load_n: rear_load,
        longitudinal_n: rear_fx,
        lateral_n: rear_fy,
    };
    state.drive_request_n = engine_force;
    let ground_ax = (front_body_x + rear_body_x) / mass;
    state.load_acceleration += (ground_ax - state.load_acceleration) * -(-25.0 * dt).exp_m1();
}

fn aero_load(area_m2: f64, speed: f64) -> f64 {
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
    if speed == 0.0 {
        return (0.0, 0.0);
    }

    let aero_per_speed = 0.5 * AIR_DENSITY * spec.drag_area_m2 * speed;
    if let Some([constant, linear, quadratic]) = spec.road_load {
        // Measured coastdown A/B/C already includes the clean-air rolling and
        // aero losses. Subtract only an estimated drafting increment.
        let loss = constant * (speed / 0.4).tanh() + linear * speed + quadratic * speed.powi(2);
        let draft_reduction = aero_per_speed * speed * (1.0 - road.drag_multiplier);
        let baseline_rolling = constant.max(0.0).min(loss.max(0.0));
        let extra_rolling = baseline_rolling * (road.rolling_multiplier - 1.0);
        let loss_per_speed = (loss + extra_rolling - draft_reduction).max(0.0) / speed;
        (-loss_per_speed * u, -loss_per_speed * v)
    } else {
        let rolling_x =
            -tyre_load * spec.rolling_coeff * road.rolling_multiplier * (u / 0.4).tanh();
        let drag_per_speed = aero_per_speed * road.drag_multiplier;
        (rolling_x - drag_per_speed * u, -drag_per_speed * v)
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
    if let Some(hybrid) = spec.hybrid {
        state.gear = 1;
        state.shift_remaining_s = 0.0;
        state.shift_cooldown_s = 0.0;
        state.cvt_ratio = None;
        state.selected_overall_ratio = None;
        state.wheel_implied_input_rpm = None;
        if state.reverse_selected {
            state.rpm = 0.0;
            return hybrid.reverse_force(
                speed,
                throttle,
                spec.tire_radius_m,
                spec.drive_efficiency,
            );
        }
        let (force, rpm) = hybrid.drive(speed, throttle);
        state.rpm = rpm;
        let governed = spec
            .governed_speed_mps
            .is_some_and(|limit| forward_road_speed_mps >= limit);
        return if governed { 0.0 } else { force };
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
                        locked_rpm >= spec.redline_rpm || next_pull > 1.005 * current_pull
                    } else {
                        locked_rpm > spec.redline_rpm * 0.97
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
                state.gear + 1
            } else {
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
    let launch_rpm = (0.48 * spec.torque_rpm)
        .clamp(1500.0, 3300.0)
        .min(0.72 * spec.redline_rpm);
    let idle = idle_rpm(spec);
    // A rolling benchmark starts with the clutch engaged in the named gear.
    let coupled_recovery = matches!(policy, ShiftPolicy::LimitOnly);
    let rpm_floor = if direct_drive || coupled_recovery {
        0.0
    } else {
        idle + (launch_rpm - idle) * throttle
    };
    let target_rpm = locked_rpm.max(rpm_floor);
    if state.shift_remaining_s > 0.0 {
        state.rpm += (target_rpm - state.rpm) * -(-24.0 * dt).exp_m1();
        return 0.0;
    }
    state.rpm = target_rpm;
    // Keep rated torque available through the declared redline. Taper across a
    // small overspeed band to avoid abrupt fuel-cut cycling in the final gear.
    let overrun = (locked_rpm - spec.redline_rpm).max(0.0);
    let fuel = (1.0 - overrun / (0.015 * spec.redline_rpm)).clamp(0.0, 1.0);
    let clutch = if direct_drive || coupled_recovery {
        1.0
    } else {
        0.60 + 0.40 * (locked_rpm / launch_rpm).clamp(0.0, 1.0)
    };
    let governed = !state.reverse_selected
        && spec
            .governed_speed_mps
            .is_some_and(|limit| forward_road_speed_mps >= limit);
    let tractive_torque = if governed || (coupled_recovery && locked_rpm < idle) {
        0.0
    } else {
        direction * full_torque(spec, state.rpm.min(spec.redline_rpm)) * throttle * fuel * clutch
    };
    let coast_torque = if direct_drive {
        0.0
    } else {
        0.08 * spec.torque_nm * (1.0 - throttle) * (speed / 3.0).tanh()
    };
    (tractive_torque - coast_torque) * ratio * spec.drive_efficiency / spec.tire_radius_m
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
    IDLE_RPM.min(spec.redline_rpm * 0.24)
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
        assert_eq!(spec.power_kw, 117.0);
        assert_eq!(spec.gear_count, 6);
        assert!((spec.operating_mass_kg() - 275.94142).abs() < 0.001);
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
            on_grass: false,
            rolling_multiplier: 1.0,
            drag_multiplier: 1.0,
            speed_limit_mps: f64::INFINITY,
            gradient: [0.0; 2],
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
        for id in ["ford-racing-2/focus_svt", "midnight-club-los-angeles/mcla_vp_frd_focus_04"] {
            let spec = crate::car_catalog().by_id(id).unwrap().running_gear();
            assert_eq!(spec.gear_count, 6);
            for (index, expected_ratio) in expected_ratios.into_iter().enumerate() {
                let mut state = DynamicsState {
                    gear: index + 1,
                    shift_cooldown_s: 1.0,
                    ..DynamicsState::default()
                };
                drive_force(&mut state, &spec, speed, 0.2, MAX_SUBSTEP_S, speed);
                assert!((state.selected_overall_ratio.unwrap() - expected_ratio).abs() < 1e-10);
                let wheel_rpm = state.wheel_implied_input_rpm.unwrap();
                if index == 5 {
                    assert!((wheel_rpm - 60.0 * 44.3).abs() < 0.01);
                    assert!((state.rpm - wheel_rpm).abs() < 1e-9);
                    let wrong_shaft_rpm = wheel_rpm * 4.25 / 2.88;
                    assert!((wrong_shaft_rpm - 60.0 * 44.3).abs() > 1000.0);
                }
                if index == 4 {
                    assert!((wheel_rpm - 60.0 * 44.3).abs() > 500.0);
                }
            }
            let mut reverse = DynamicsState { reverse_selected: true, ..DynamicsState::default() };
            drive_force(&mut reverse, &spec, -2.0, 0.2, MAX_SUBSTEP_S, 2.0);
            assert!((reverse.selected_overall_ratio.unwrap() - 11.985).abs() < 1e-10);
        }
    }

    #[test]
    fn m3_csl_aero_unloads_each_axle_by_its_wind_tunnel_force() {
        let spec = crate::car_catalog()
            .by_id("gran-turismo-4/gt4_bmw_0011").unwrap().running_gear();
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
            "gran-turismo-4/gt4_niss0019",
            "gran-turismo-4/gt4_niss0087",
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
            drag_multiplier: 0.78,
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
        let force = drive_force(&mut state, &spec, 60.0 * 0.44704, 1.0, MAX_SUBSTEP_S, 0.0);
        assert_eq!(state.gear, 1);
        assert!(force > 0.0 && state.rpm < spec.redline_rpm);
        drive_force(&mut state, &spec, 62.0 * 0.44704, 1.0, MAX_SUBSTEP_S, 0.0);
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
                assert!((utilization - 1.0).abs() < 1e-9);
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
                        assert!(
                            (outer_radius_m - 4.7).abs() < 0.04,
                            "{id} hz={hz} reverse={reverse} turn={turn}: outer radius {outer_radius_m:.4} m vs 4.7 m factory"
                        );
                        assert!(
                            (car.dynamics.rear_wheel_angle_rad + turn * 5.0_f64.to_radians()).abs() < 1e-6
                        );
                    }
                }
            }
        }
    }
}
