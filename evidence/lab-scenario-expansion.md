# Lab scenario library expansion

> **Evidence tags:** `[V]` = verified from a primary/reference web page fetched and read in full; `[S]` = verified from search snippets only.
> **Scope:** Expands FrankenRace's physics Lab beyond the 11 already-chosen scripted scenarios and 13 already-chosen static spots. Prioritizes tests that expose real game-physics defects (integrator blowup, spurious energy gain, collision tunneling, low-speed contact jitter, tire-model discontinuities, and drivetrain/aero sign errors).

---

## Task A — 20 Additional Scripted Scenarios

### 1. FMVSS 126 / ISO 19365 Sine-with-Dwell (Yaw Stability & ESC)
- **Purpose / bugs exposed:** Stresses transient yaw damping, ESC brake-intervention phasing, tire relaxation-length lag, and unphysical spin-energy gain during abrupt counter-steering.
- **Spawn / surface:** Flat dry asphalt (`μ = 0.95`), straight ahead, vehicle coasting in highest gear at `80 ± 2 km/h` (`50 ± 1 mph`) `[V]`.
- **Scripted input program:** Pre-calibrate steering angle `A` via Slowly Increasing Steer at `13.5 deg/s` at `80 km/h` to find `0.3 g` handwheel angle `[V]`. Run two series (CCW-first and CW-first) of a `0.7 Hz` sine wave with a `500 ms` dwell held at the second peak amplitude `[V]`. Step amplitude from `1.5A` in `0.5A` increments up to `max(6.5A, 270°)` (capped at `300°`) `[V]`. Throttle `0%`, brake `0%`.
- **End condition:** `2.5 s` after steering completion (`T0`), or vehicle spinout (`|β| > 90°`) / rollover.
- **KPIs:** Yaw-rate ratio at `T0 + 1.0 s` (`≤ 35%` of peak `[V]`), yaw-rate ratio at `T0 + 1.75 s` (`≤ 20%` of peak `[V]`), CG lateral displacement at `1.07 s` after BOS (`≥ 1.83 m` for GVWR `≤ 3500 kg` `[V]`), max sideslip `β`, mechanical energy drift.
- **Primary source:** 49 CFR § 571.126 (FMVSS 126, S5.2 & S7.9) `[V]`; ISO 19365 (simulation validation of Sine-with-Dwell) `[S]`.

### 2. NHTSA NCAP Fishhook (Untripped Rollover)
- **Purpose / bugs exposed:** Exposes excessive CoG height, bump-stop/anti-roll-bar restitution energy spikes, abrupt wheel-lift contact loss, and roof-collision tunneling on rollover.
- **Spawn / surface:** Flat high-grip dry asphalt (`μ = 0.95`), straight ahead, coasting at `80.5 km/h` (`50 mph`), throttle released `[S]`.
- **Scripted input program:** Steer at `720 deg/s` to `+6.5 × δ_0.3g` `[S]`; hold until vehicle roll rate reverses sign (passes through `0 deg/s` after initial roll peak) `[S]`; immediately counter-steer at `720 deg/s` to `-6.5 × δ_0.3g` and hold for `3.0 s` `[S]`. Sweep entry speed in `5 mph` steps (and `1 mph` near threshold) `[S]`.
- **End condition:** `3.0 s` post-counter-steer, or simultaneous two-wheel lift-off (TWLO > `50 mm`) / chassis rollover.
- **KPIs:** Minimum TWLO entry speed `[S]`, peak roll angle & roll rate, inside-wheel normal load (`Fz = 0` duration), bump-stop impulse energy, post-lift stability.
- **Primary source:** NHTSA NCAP Dynamic Rollover Fishhook Test Procedure `[S]`.

### 3. NHTSA J-Turn (High-Rate Step Rollover)
- **Purpose / bugs exposed:** Probes lateral load-transfer saturation, inside-wheel unloading jitter, camber-thrust sign errors, and high-slip tire peak-to-sliding cliff.
- **Spawn / surface:** Flat high-friction dry asphalt (`μ = 0.94–0.98`), straight ahead, coasting at `80 km/h` `[S]`.
- **Scripted input program:** Ramp handwheel at `1000 deg/s` to `8.0 × δ_0.3g` and hold constant for `4.0 s` `[S]`. Throttle `0%`, brake `0%`. Repeat both left and right.
- **End condition:** `4.0 s` elapsed, speed `< 20 km/h`, or rollover.
- **KPIs:** Peak lateral acceleration `ay`, two-wheel lift height, steady-state vs peak yaw rate overshoot, inside-tire `Fz` chatter frequency.
- **Primary source:** NHTSA Light Vehicle Dynamic Rollover J-Turn Protocol `[S]`.

### 4. ISO 7975 Open-Loop Stepped Brake-in-Turn Matrix
- **Purpose / bugs exposed:** Formalizes combined-slip friction-ellipse discontinuities, front/rear brake-bias yaw divergence, and ABS/yaw-moment interaction under fixed steering (extending the ad-hoc brake-in-turn test into a calibrated sweep).
- **Spawn / surface:** Dry asphalt skidpad, steady-state circular path `R = 100 m` (or `40 m`) at initial `ay = 4.0 m/s²` (`72 km/h` on `R = 100 m`) `[S]`.
- **Scripted input program:** Establish steady-state turn (`±2%` radius), lock steering wheel angle (`±3%` tolerance) `[S]`. Apply step brake pressure targeting longitudinal deceleration `ax` starting at `2 m/s²` and incrementing by `1 m/s²` per run up to wheel lockup or ABS peak `[S]`.
- **End condition:** Vehicle comes to rest (`v < 1 km/h`) or `4.0 s` post-brake application.
- **KPIs:** Yaw-rate change `Δr(t)` at `t0 + 1.0 s`, sideslip angle `β` peak, path-radius tightening ratio `R(t)/R0`, wheel-lock sequence `[S]`.
- **Primary source:** ISO 7975 (*Passenger cars — Braking in a turn — Open-loop test method*) `[S]`.

### 5. ISO 9816 Open-Loop Power-Off in Turn
- **Purpose / bugs exposed:** Isolates engine-braking torque sign/magnitude bugs, coasting LSD ramp-angle lockup spikes, and rear-tire relaxation-length snap oversteer with zero driver correction.
- **Spawn / surface:** Dry asphalt circular pad, constant radius `R = 40 m` (ISO recommended compact radius; `100 m` standard; `30 m` min) `[S]`, initial steady-state `ay = 6.0 m/s²` (`55.8 km/h`) in 2nd gear.
- **Scripted input program:** Hold `R = 40 m` (`±2%`) for `2.0 s` `[S]`, then lock steering wheel constant and drop throttle to `0%` in `< 0.05 s` (no clutch, no brake) `[S]`. Repeat across `ay = 2, 4, 6, 8 m/s²`.
- **End condition:** `3.0 s` post-throttle-cut or spinout (`|β| > 60°`).
- **KPIs:** Peak yaw-velocity deviation `Δr`, sideslip change `Δβ`, instantaneous path-curvature change (tuck-in), rear-wheel slip ratio spike `[S]`.
- **Primary source:** ISO 9816 (*Passenger cars — Power-off reaction of a vehicle in a turn — Open-loop test method*) `[S]`.

### 6. ISO 13674-1 On-Centre Weave Test (Low-Slip Linearity)
- **Purpose / bugs exposed:** Exposes tire cornering-stiffness discontinuities near `α = 0°`, steering deadband/hysteresis artifacts, self-aligning torque (`Mz`) phase lag, and subtle numerical drift on straight-ahead driving.
- **Spawn / surface:** Flat dry asphalt straight, `100 km/h` constant cruise `[S]`.
- **Scripted input program:** Apply continuous sinusoidal steering at `0.2 Hz` (`±10%`) for `5` full cycles (`25 s`), with amplitude tuned to yield `±2.0 m/s²` (`±0.2 g`) peak lateral acceleration `[S]`. Maintain `100 km/h` via cruise controller.
- **End condition:** Completion of `5` full `0.2 Hz` cycles (`25 s`).
- **KPIs:** On-centre steering gradient (`day/dδ` at `ay = 0`), steering-torque hysteresis width, yaw-rate vs steering-angle phase lag, deadband width `[S]`.
- **Primary source:** ISO 13674-1 (*On-centre handling — Part 1: Weave test*) `[S]`; ISO 7401 (lateral transient single/continuous sine at `100 km/h`) `[S]`.

### 7. 18 m & 30.5 m (100 ft) Periodic Slalom
- **Purpose / bugs exposed:** Exposes resonant roll-yaw coupling, damper rebound "jacking down" (asymmetric compression/rebound packing), and steering-rate lag accumulation over repeated reversals.
- **Spawn / surface:** Flat dry asphalt straight (`300 m` long) with 8 equidistant cones spaced at `18 m` (European agility) or `30.5 m` (`100 ft`, North American) `[S]`.
- **Scripted input program:** Closed-loop pure-pursuit / Stanley path follower maintaining constant speed (`60–75 km/h` for `18 m`; `85–110 km/h` for `30.5 m`, stepped by `5 km/h`) weaving `±1.8 m` around alternating cones.
- **End condition:** Clearing cone 8 + `30 m` runout, or cone hit / path deviation `> 1.5 m`.
- **KPIs:** Maximum clean through-speed `[S]`, RMS & peak `ay`, steering-to-yaw phase lag, peak roll angle/rate, ride-height drop (jacking) `[S]`.
- **Primary source:** European `18 m` & North American `100 ft` slalom protocols `[S]`; ISO 3888-1 (`125 m` double lane change at `80 ± 3 km/h`, `15/30/25/25/15/15 m`, `3.5 m` offset) `[S]`.

### 8. Throttle-On in Turn (Power-On Balance & Diff Lock)
- **Purpose / bugs exposed:** Exposes open-differential inside-wheel spin runaway, LSD clutch-pack chatter, AWD center-diff torque oscillation, and combined-slip lateral force collapse under drive torque.
- **Spawn / surface:** Dry asphalt skidpad `R = 40 m`, steady-state `ay = 5.0 m/s²` (`50.9 km/h`) in 2nd gear.
- **Scripted input program:** Hold constant radius for `2.0 s`, lock steering angle, then step throttle to `100%` in `0.05 s` and hold for `3.0 s` (test both TC off and TC on).
- **End condition:** `3.0 s` post-step, rev-limiter hit for `> 1.0 s`, or spinout (`|β| > 60°`).
- **KPIs:** Understeer/oversteer yaw-rate divergence `Δr`, inside vs outside driven wheel speed delta `Δω`, peak longitudinal slip ratio `κ`, lateral acceleration drop.
- **Primary source:** ISO 4138 steady-state circular driving (power-on extension) `[S]`.

### 9. ISO 12021 Crosswind Impulse & Straight-Line Stability
- **Purpose / bugs exposed:** Exposes aerodynamic Center-of-Pressure (CoP) vs CoG yaw-moment sign errors, side-force quadratic scaling bugs, and alignment/suspension-asymmetry pull.
- **Spawn / surface:** Flat dry asphalt straight, `100 km/h` steady cruise, steering wheel locked at `0.0°` `[S]`.
- **Scripted input program:** Drive `50 m` in zero wind to verify baseline straight-line drift, then traverse a `30 m` lateral wind zone with uniform `20 m/s` (`72 km/h`) crosswind normal to path `[S]`, followed by `70 m` calm exit.
- **End condition:** `150 m` travelled or lateral deviation `> 5.0 m`.
- **KPIs:** Lateral deviation at `1.0 s` and `2.0 s` post-entry, peak yaw rate `r_peak`, peak roll angle, baseline zero-wind drift (`< 0.05 m` over `50 m`).
- **Primary source:** ISO 12021 (*Sensitivity to lateral wind — Open-loop test method using wind generator input*) `[S]`.

### 10. Handbrake 180° Spin (Rear-Lock Singularity Test)
- **Purpose / bugs exposed:** Directly targets low-wheel-speed tire slip-ratio division-by-zero (`ω_rear = 0` while `v_chassis > 0`), rear-axle integrator blowup, and static/dynamic friction transitions during locked-wheel sliding.
- **Spawn / surface:** Flat dry asphalt apron (`100 × 100 m`), straight ahead at `60 km/h` in 2nd gear.
- **Scripted input program:** At `t = 0.5 s`, drop throttle to `0%`, ramp steering to `120°` over `0.25 s`, and apply `100%` handbrake for `0.8 s`. At `t = 1.3 s`, release handbrake and counter-steer to `-90°` for `1.0 s`.
- **End condition:** Heading change `≥ 180°` or `t = 4.0 s` or vehicle speed `< 2 km/h`.
- **KPIs:** NaN/Inf freedom in tire forces, rear-wheel `ω` oscillation during lock, total yaw rotation achieved, lateral scrub energy dissipation (must be strictly non-increasing).
- **Primary source:** OEM / stunt-driving ESC-off handbrake initiation & locked-wheel slip validation `[S]`.

### 11. Reverse High-Speed Slalom & Reverse Braking
- **Purpose / bugs exposed:** Catches reverse-velocity slip-angle sign flips (`atan2(vy, vx)` branch bugs), negative caster-trail self-steering instability, Ackermann geometry sign errors, and reverse-gear torque sign bugs.
- **Spawn / surface:** Flat dry asphalt straight (`200 m`), stationary in Reverse gear.
- **Scripted input program:** Accelerate at `70%` throttle in Reverse to `40 km/h`, hold speed for `1.0 s`, inject a `0.4 Hz` single-period `±45°` steering sine wave, stabilize `1.0 s`, then apply `100%` service brake to full stop.
- **End condition:** Full stop (`|v| < 0.2 km/h`) or spinout (`|Δψ| > 90°`).
- **KPIs:** Peak yaw rate & recovery time, self-aligning torque sign check, braking distance in reverse, absence of sudden yaw snap at `v → 0`.
- **Primary source:** ISO 7401 single-period sine adapted for reverse-motion stability validation `[S]`.

### 12. Trail-Braking Corner Entry (Combined-Slip Bleed-Off)
- **Purpose / bugs exposed:** Stresses simultaneous longitudinal-to-lateral grip handoff on the front axle, pitch-to-roll weight transfer coupling, and brake-release transient yaw instability.
- **Spawn / surface:** Flat dry asphalt straight feeding a `R = 35 m` 90° corner, approach speed `120 km/h`.
- **Scripted input program:** At `55 m` before apex, apply `90%` brake in `0.1 s`. At `35 m` before apex, ramp steering `0° → 95°` over `0.6 s` while linearly bleeding brake `90% → 0%` over `1.2 s`; hold steering through apex for `1.5 s`.
- **End condition:** Apex exit (`90°` heading change) + `1.0 s`, or spinout / off-track `> 4 m`.
- **KPIs:** Minimum apex speed, peak combined `√(ax² + ay²)` utilization vs friction circle, front-wheel lockup duration, yaw-rate smoothness (`dr/dt` spikes).
- **Primary source:** ISO 7975 combined-slip cornering-braking protocol (closed-loop racing extension) `[S]`.

### 13. FMVSS 135 Hill-Hold & Steep Grade Hill-Start (20% Grade)
- **Purpose / bugs exposed:** Exposes **low-speed tire friction jitter/creep**, static-to-kinetic friction discontinuities, resting-contact solver drift, and clutch/torque-converter stall bugs on steep slopes.
- **Spawn / surface:** Dry paved `20%` (`11.31°`) incline `[V]`, vehicle aligned longitudinally facing uphill (repeat facing downhill) `[V]`.
- **Scripted input program:** Phase 1 (Hold): Stop on grade, shift to Neutral, apply parking brake (`100%`), release service brake, hold `10 s` (compressed from FMVSS 135's 5-minute static hold `[V]`). Phase 2 (Start): Engage 1st gear, ramp throttle `0% → 60%` over `0.5 s` while releasing parking brake at `t = 0.2 s`, climb `25 m`.
- **End condition:** `25 m` uphill travel, `10 s` phase-1 drift `> 5 mm`, or rollback `> 1.0 m`.
- **KPIs:** Phase-1 static creep distance & RMS micro-velocity (jitter detector), Phase-2 rollback distance, wheelspin peak, time to `20 km/h` uphill.
- **Primary source:** 49 CFR § 571.135 (FMVSS 135, S7.12 Parking Brake on 20% grade) `[V]`.

### 14. Low-Speed Kerb-Climb & Sidewalk Mount (Sub-10 km/h)
- **Purpose / bugs exposed:** Catches single-raycast wheel snagging, wheel-collider penetration/teleporting, contact-normal impulse spikes, and suspension geometry inversion at low speeds.
- **Spawn / surface:** Flat dry asphalt approaching a `120 mm` high concrete kerb (`75°` chamfered face, `2 m` wide sidewalk plateau) at a `30°` oblique approach angle.
- **Scripted input program:** Hold constant `15%` throttle targeting `5 km/h` (run 1) and `10 km/h` (run 2), steering fixed at `0°`, until all four wheels mount the sidewalk plateau and roll `5 m`.
- **End condition:** All 4 wheels on plateau + `5 m`, or vehicle stalled/wedged for `> 3.0 s`.
- **KPIs:** Peak vertical wheel-hub acceleration `az`, chassis pitch/roll impulse, wheel-to-ground penetration depth, success without snagging or bounce-back.
- **Primary source:** OEM low-speed kerb-mount durability protocols (UTAC Millbrook / Applus+ IDIADA) `[S]`.

### 15. Two-Wheel-Off Pavement Edge Drop-Off Recovery
- **Purpose / bugs exposed:** Exposes tire-sidewall scrubbing/catching on vertical mesh edges, abrupt split-`μ` yaw kick upon remounting asphalt, and heightfield/mesh seam tunneling.
- **Spawn / surface:** Dry asphalt lane (`μ = 0.95`) with a `76 mm` (`3.0 in`) vertical drop-off onto a `3 m` loose-gravel/grass shoulder (`μ = 0.55`) `[S]`. Spawn at `72 km/h` (`45 mph`) `[S]` straddling the right edge.
- **Scripted input program:** Coast at `72 km/h` with right-side wheels dropped onto the shoulder for `1.5 s` (`0°` steer), then ramp steering left to `+45°` at `180 deg/s` to remount the `76 mm` vertical lip; hold `0.6 s`, then counter-steer `-30°` to stabilize. Repeat on a `30°` SafetyEdge wedge `[S]`.
- **End condition:** `3.5 s` post-remount, spinout (`|β| > 60°`), or departure across opposite lane (`> 4 m` left).
- **KPIs:** Remount yaw-rate spike (`Δr`), lateral overshoot into opposing lane, sidewall scrub delay before climb, peak roll angle.
- **Primary source:** FHWA / Texas Transportation Institute (Zimmer & Ivey) Pavement Edge Drop-Off & SafetyEdge Studies (`1.5 / 3.0 / 4.5 in` drops at `35–55 mph`) `[S]`.

### 16. Car-to-Car Dynamic Contact Suite (MPDB 50% Offset & AE-MDB Side Impact)
- **Purpose / bugs exposed:** Exposes multi-body impulse solver errors, linear/angular momentum non-conservation, inter-vehicle tunneling/interlocking, and post-collision energy gain (explosive separation).
- **Spawn / surface:** Flat dry asphalt. Sub-test A (MPDB): Ego car and identical target car approaching head-on with `50%` lateral overlap, each at `50 km/h` `[S]`. Sub-test B (AE-MDB): Stationary ego car struck broadside at driver R-point by a `1400 kg` target vehicle at `60 km/h` `[S]`.
- **Scripted input program:** Maintain constant target speeds via cruise until `t_impact - 0.1 s`, then coast (`0%` throttle/brake, `0°` steer) through collision and `2.5 s` post-impact.
- **End condition:** `2.5 s` post-impact or both vehicles `< 1 km/h`.
- **KPIs:** Total kinetic energy ratio `KE_after / KE_before` (must be `≤ 1.0`, no energy gain), linear momentum conservation error, max interpenetration depth, post-impact yaw/separation velocity, zero mesh-interlock.
- **Primary source:** Euro NCAP MPDB (`50 km/h`, `50%` overlap) & AE-MDB (`60 km/h`, `1400 kg` trolley) protocols `[S]`.

### 17. Top-Speed Run & High-Speed Aero Stability (Vmax)
- **Purpose / bugs exposed:** Exposes quadratic aero drag/lift scaling bugs, downforce-induced suspension bottoming (porpoising), high wheel angular-velocity (`ω > 200 rad/s`) integrator instability, and swept-collision tunneling.
- **Spawn / surface:** `4.5 km` flat dry asphalt straight (or banked Nardò-style neutral-speed ring `[V]`), starting at `100 km/h` in 3rd gear.
- **Scripted input program:** Hold `100%` throttle with automatic upshifts at redline until `|dv/dt| < 0.05 m/s²` for `5.0 s`; hold `0°` steering throughout.
- **End condition:** `5.0 s` sustained at `Vmax`, `4.5 km` track end, or vertical ride-height oscillation `> 40 mm` (porpoising).
- **KPIs:** Achieved `Vmax` vs analytical `P = F_aero·v + F_rr·v`, front/rear aero downforce balance, ride-height compression at `Vmax`, high-speed straight-line lateral drift.
- **Primary source:** Nardò Technical Center High-Speed Ring (`240 km/h` neutral outer lane) `[V]`; SAE J2263 drag/Vmax validation `[S]`.

### 18. Gear-Shift Transient Test (WOT Upshift & Hard-Brake Downshift)
- **Purpose / bugs exposed:** Exposes drivetrain inertia spikes, clutch-lockup torque impulses (artificial forward energy bursts), ignition-cut timing glitches, and rear-wheel hop/lockup during aggressive downshifts.
- **Spawn / surface:** `1.5 km` flat dry asphalt straight.
- **Scripted input program:** Phase 1: WOT acceleration from `20 km/h` through gears `1→2→3→4→5` shifting at `98%` redline. Phase 2: From `160 km/h` in 5th, apply `85%` brake and command sequential downshifts `5→4→3→2` at `75%` of lower-gear redline (test both auto-blip on and off).
- **End condition:** Speed `< 20 km/h` after Phase 2.
- **KPIs:** Longitudinal jerk (`dax/dt`) during shift engagement, wheel-slip spike on downshift, clutch energy dissipation, shift-duration repeatability.
- **Primary source:** OEM drivability & transmission shift-quality test protocols `[S]`.

### 19. Tire Thermal Warm-Up & Brake Heating Snubs
- **Purpose / bugs exposed:** Catches thermal-integrator runaway (`NaN`/unbounded temperatures), non-monotonic grip-vs-temperature cliffs, carcass-vs-surface thermal lag bugs, and brake-fade hysteresis errors.
- **Spawn / surface:** Dry asphalt `40 m` skidpad (Sub-test A: tire warm-up) and `2 km` straight (Sub-test B: brake snubs).
- **Scripted input program:** Sub-test A: Drive `40 m` circle at `0.85 g` sustained for `60 s`, then execute a `100→0 km/h` brake check. Sub-test B: Execute `15` consecutive `100→50 km/h` snubs at `0.5 g` deceleration on `30 s` intervals (adapted from FMVSS 135 S7.13 Heating Snubs `[V]`), immediately followed by a `100→0 km/h` hot-performance stop `[V]`.
- **End condition:** Completion of warm-up + final hot stop.
- **KPIs:** Tire surface & carcass temperature curve, peak lateral `g` drift (cold → optimal → overheated), hot vs cold stopping distance ratio, brake torque fade `%`.
- **Primary source:** 49 CFR § 571.135 (FMVSS 135, S7.13 Heating Snubs & S7.14 Hot Performance) `[V]`; motorsport tire thermal characterization `[S]`.

### 20. Wet Dynamic Aquaplaning Trough (Longitudinal & Lateral)
- **Purpose / bugs exposed:** Tests hydrodynamic-wedge lift threshold discontinuities, sudden `μ → 0.05` friction transitions, wheel spin-up/spin-down stability, and asymmetric puddle yaw impulses.
- **Spawn / surface:** Dry asphalt leading into a `120 m × 4 m` standing-water trough at `8 mm` water depth (`7–10 mm` standard `[S]`); plus a curved `R = 50 m` wet trough variant `[S]`.
- **Scripted input program:** Sub-test A (Longitudinal): Enter trough at `60 km/h` in 3rd gear and apply `100%` throttle until driven-wheel slip exceeds `15%` relative to free-rolling wheels `[S]`. Sub-test B (Lateral): Enter curved `8 mm` trough at `60 km/h` with constant steering angle, increasing entry speed in `5 km/h` steps until `ay` collapses `[S]`. Sub-test C (Asymmetric): Right wheels only through trough at `90 km/h`, `0°` steer.
- **End condition:** Trough exit, `> 15%` aquaplaning slip triggered, or spinout.
- **KPIs:** Critical longitudinal & lateral aquaplaning speed (compared to Horne's pressure scaling `[S]`), asymmetric yaw impulse, recovery time after dry-asphalt exit.
- **Primary source:** Wikipedia Aquaplaning (hydrodynamic wedge physics) `[V]`; VDA / TTI longitudinal & lateral hydroplaning trough protocols (`4–10 mm` depth, `15%` slip threshold, `5 km/h` steps) `[S]`.

---

## Task B — 24 Additional Default Static Spots

### Part B1 — 14 Procedural Proving Ground Static Spots (Exact Geometry & Reset-to-Repeat)

1. **Banked High-Speed Bowl Entry** *(Inspired by Nardò Ring `[V]` & UTAC Millbrook 2-mile High-Speed Bowl `[V]`)*
   - **Geometry:** Circular banked ring (`R = 400 m`, `16 m` width `[V]`), 4 progressive banking lanes (`6°`, `12°`, `18°`, `24°`) giving neutral speeds of `~100 / 140 / 190 / 240 km/h` (matching Nardò's four car lanes `[V]`), preceded by a `300 m` flat tangent entry.
   - **Spawn:** Tangent entry `50 m` before banking transition, heading `0°`.
   - **Tests:** Hands-off neutral speed balance, banked normal-load rolling resistance increase `[V]`, high-speed wall-ride physics.

2. **Steep Test-Hill Gradient Bank (10% / 20% / 30%)** *(Inspired by Applus+ IDIADA Test Hills up to 30% `[S]` & Millbrook Hill Route `[V]`)*
   - **Geometry:** Three parallel `60 m` long, `6 m` wide asphalt ramps at `10%`, `20%`, and `30%` gradients, each with `15 m` vertical-curve transitions (`R_v = 40 m`) and `30 m` flat top plateaus.
   - **Spawn:** Two reset points per ramp: base (`10 m` before incline) and mid-slope (stationary on `20%` / `30%` grade).
   - **Tests:** Low-speed resting-contact jitter, clutch/torque-converter hill-start, crest unweighting, downhill engine braking.

3. **Belgian Pavé / Cobblestone Durability Strip** *(Inspired by Millbrook Belgian Pavé `[S]`, IDIADA Durability Track `[S]`, BeamNG Gridmap v2 Terrain Types `[S]`)*
   - **Geometry:** `150 m × 8 m` strip tiled with pseudo-random stone-block height offsets (`15–45 mm` amplitude, `0.25–0.60 m` block spacing), flanked by smooth asphalt return lanes.
   - **Spawn:** `20 m` before entry on smooth asphalt, heading `0°`.
   - **Tests:** High-frequency suspension damping, wheel-hop stability, NVH/chassis micro-jitter, ABS false-triggering on rough surfaces.

4. **Washboard / Corrugated Chatter Lane** *(Inspired by BeamNG Gridmap v2 Suspension Zone `[S]` & IDIADA Comfort Surfaces `[S]`)*
   - **Geometry:** `120 m × 6 m` lane split into two `60 m` sinusoidal rib sections: `40 mm` peak-to-peak at `0.8 m` wavelength, then `60 mm` peak-to-peak at `1.6 m` wavelength.
   - **Spawn:** `30 m` before entry, aligned straight.
   - **Tests:** Unsprung-mass resonance (`10–15 Hz`), tire contact-loss chattering, braking traction loss on washboard.

5. **Alternating Twist-Ditch / Mogul Articulation Course** *(Inspired by UTAC Millbrook 4×4 Vehicle Twists `[S]` & BeamNG Gridmap v2 Off-Road `[S]`)*
   - **Geometry:** `80 m × 5 m` lane with staggered left/right concave ditches (`350 mm` deep, `3.0 m` long, `4.5 m` longitudinal pitch, `180°` out of phase left vs right).
   - **Spawn:** `10 m` before first left ditch, low-speed approach.
   - **Tests:** Diagonal wheel-lift articulation, open-diff wheelspin, anti-roll bar bind, chassis-to-ground belly clearance.

6. **Blind Crest "Yump" / Ski-Jump Drop** *(Inspired by UTAC Millbrook Hill Route signature ski-jump `[V]`)*
   - **Geometry:** `40 m` of `+12%` climb into a sharp `R = 25 m` convex vertical crest, dropping immediately into a `-15%` descent with a `10°` right kink `15 m` past the landing zone.
   - **Spawn:** `60 m` back on flat run-up for `80–120 km/h` launches.
   - **Tests:** Airborne pitch inertia, full-droop-to-bump-stop landing energy, asymmetric landing scrub into a turn.

7. **Low-Friction Wet Basalt / Ceramic Skid Circle & Pad** *(Inspired by Applus+ IDIADA Braking Ceramic/Basalt Tiles `[S]` & Millbrook Wet Steering Pad `[S]`)*
   - **Geometry:** `80 m` diameter circular pad (`μ = 0.28` wet basalt) joined to a `150 m × 10 m` straight ceramic tile lane (`μ = 0.22`), surrounded by `μ = 0.95` dry asphalt aprons.
   - **Spawn:** Tangent to circle edge or `40 m` before ceramic straight.
   - **Tests:** Low-`μ` drift control, ESC/ABS calibration, abrupt high-`μ` catch-snap when exiting onto dry asphalt.

8. **Standing-Water Aquaplaning Trough (Straight & Curved)** *(Inspired by Applus+ IDIADA Aquaplaning Straights `[S]` & VDA/TTI test troughs `[S]`)*
   - **Geometry:** `120 m × 4 m` recessed concrete trough holding `8 mm` standing water (`10 mm` deep lane adjacent), plus a `60 m` arc (`R = 50 m`) at `8 mm` depth `[S]`.
   - **Spawn:** `100 m` dry run-up before straight trough; `50 m` before curved trough.
   - **Tests:** Manual feel of hydroplaning float, partial-puddle steering tug, splash drag.

9. **Pavement Edge Drop-Off & Gravel Shoulder Strip** *(Inspired by FHWA / TTI Drop-Off Test Track `[S]`)*
   - **Geometry:** `200 m` dry asphalt lane (`μ = 0.95`) with a `76 mm` (`3.0 in`) vertical drop-off onto a `3 m` loose-gravel shoulder (`μ = 0.55`) for the first `100 m`, transitioning to a `30°` SafetyEdge sloped wedge for the second `100 m` `[S]`.
   - **Spawn:** `30 m` before drop-off, right edge aligned.
   - **Tests:** Sidewall scrub resistance, manual recovery snap-oversteer, vertical-lip vs sloped-wedge comparison.

10. **Multi-Surface Terrain Matrix Lanes** *(Inspired by BeamNG Gridmap v2 Terrain Types `[S]`)*
    - **Geometry:** `5` parallel `150 m × 5 m` lanes side-by-side: packed dirt (`μ = 0.65`), deep mud (`μ = 0.40`, high rolling drag), loose sand (`μ = 0.45`, high drag), packed snow (`μ = 0.30`), and glare ice (`μ = 0.12`) `[S]`.
    - **Spawn:** Shared `40 m` asphalt staging apron across all 5 lane heads.
    - **Tests:** Surface-blending transitions, rolling-resistance drag vs traction, AWD vs 2WD launch feel.

11. **ISO Dynamic Platform (Double Lane Change & 18 m Slalom Apron)** *(Inspired by Nardò / IDIADA Dynamic Platforms `[V]`/`[S]` & BeamNG Gridmap v2 Handling Zone `[S]`)*
    - **Geometry:** `250 m × 100 m` flat asphalt pad with toggleable breakaway cone sets for ISO 3888-1 (`125 m` 6-section course `[S]`), ISO 3888-2 moose test `[V]`, and an 8-cone `18 m` slalom `[S]`.
    - **Spawn:** `60 m` acceleration runway aligned with Section 1 gate.
    - **Tests:** Manual evasive swerve, transient chassis balance, breakaway rigid-body cone impacts.

12. **Bollard, Jersey-Barrier & Light-Pole Impact Alley** *(Inspired by BeamNG Gridmap v2 Destruction Zone `[S]`)*
    - **Geometry:** `100 m × 12 m` corridor featuring a row of `0.25 m` rigid steel bollards (`4 m` spacing), a `40 m` angled concrete Jersey barrier (`0.81 m` tall, `55°` sloped toe), and `3` breakaway lamp posts.
    - **Spawn:** `50 m` straight run-up at corridor mouth.
    - **Tests:** Thin-cylinder collision tunneling, Jersey-barrier wheel-climb/rollover physics, breakaway joint impulses.

13. **Multi-Story Spiral Parking Garage & Tight Urban Block** *(Inspired by BeamNG Gridmap v2 City Zone `[S]` & UTAC Millbrook City Course `[S]`)*
    - **Geometry:** 3-level helical ramp (`12%` grade, `9 m` inner radius, `4.5 m` lane width, `200 mm` interior concrete curbs) opening onto a `60 × 60 m` block of `90°` blind intersections.
    - **Spawn:** Ground-floor ramp entry (facing up) and rooftop exit (facing down).
    - **Tests:** Tight full-lock steering, combined grade + camber + wall-scrape friction, low-speed camera/collision behavior.

14. **Off-Camber Decreasing-Radius Hairpin & Serrated Chicane** *(Inspired by Nardò 6.222 km Handling Circuit variable lateral slope `[V]` & Assetto Corsa technical tracks `[S]`)*
    - **Geometry:** `180°` turn with `-5%` adverse camber tightening from `R = 45 m` to `R = 18 m`, feeding a `25 m` left-right chicane lined with `60 mm` high serrated rumble kerbs (`0.4 m` tooth spacing).
    - **Spawn:** `80 m` straight approach into outer radius.
    - **Tests:** Adverse-camber grip drop, trail-braking rotation, high-speed kerb-hop chassis upset.

---

### Part B2 — 10 Generic Situation Types for Real City Maps & Circuits
*(Applicable to MC3 San Diego / Atlanta / Detroit / Tokyo and GT4 circuits; distinct from San Diego's already-chosen bridge seam, sidewalk kerb, steepest hill, building corner, and narrow alley.)*

15. **Highway Cloverleaf / Tightening On-Ramp Loop** *(MC3 Atlanta / Detroit / Tokyo Wangan)* — Banked-to-flat tightening `270°` loop merging into high-speed traffic; tests sustained lateral load + sudden WOT merge.
16. **Elevated Expressway Expansion Joints & Overpass Crest** *(MC3 Tokyo / Detroit; GT4 Tokyo R246 / SSR5)* — Periodic transverse metal seams at `180+ km/h`; tests high-speed suspension impulse and aero pitch sensitivity.
17. **Oblique Tram / Streetcar Rail & Cobblestone Intersection** *(MC3 Detroit; GT4 Citta di Aria / Opera Paris)* — Low-`μ` (`0.35`) steel rails crossing stone setts at `15°–30°`; tests wheel tramlining, micro-step normal glitches, and split-`μ` braking.
18. **Curved Tunnel Portal with Raised Walkway** *(MC3 Tokyo / San Diego; GT4 Grand Valley / Trial Mountain)* — Surface seam + curved concrete wall with `180 mm` stepped walkway; tests wall-scrape magnetism and narrow recovery.
19. **Parking Plaza Pillar Grid & Speed-Hump Row** *(MC3 San Diego / Atlanta / Detroit)* — Concrete columns on an `8 m` grid + sequential `100 mm` speed humps; tests tight turning circle, corner pillar clipping, and bump-row damping.
20. **Waterfront Pier / Guardrail Drop-Off Corner** *(MC3 San Diego / Tokyo Bay; GT4 Côte d'Azur)* — Thin Armco guardrail or unprotected dock edge on a medium-speed corner; tests guardrail deflection vs snagging/tunneling.
21. **Mountain Switchback / Camber-Reversal Hairpin** *(GT4 Costa di Amalfi / El Capitan / Citta di Aria)* — Steep grade `180°` hairpin where banking flips mid-corner; tests combined grade, weight transfer, and handbrake rotation.
22. **High-Speed Curb-Cut / Elevation-Drop Chicane** *(GT4 Laguna Seca Corkscrew / Monza / Suzuka Casio Triangle)* — Two-stage kerb strike over a crest drop; tests wheel launch, splitter/floor bottoming, and unstable landing catch.
23. **Active 4-Way Cross-Traffic Intersection** *(MC3 Atlanta / Detroit / Tokyo)* — Live AI cross-traffic box; tests multi-vehicle dynamic collisions, momentum transfer, and manual swerve-and-brake evasion.
24. **Abrupt Asphalt-to-Dirt / Wet-Surface Shortcut** *(MC3 Atlanta / San Diego parks; GT4 Tsukuba Wet / Rally stages)* — Mid-corner transition from dry tarmac onto loose dirt or wet cobbles; tests sudden `μ` collapse, drift transition, and re-entry grip snap.

---

## Primary Sources Summary
- **49 CFR § 571.126 (FMVSS 126)** — eCFR (`ecfr.gov`), Electronic Stability Control Sine-with-Dwell `[V]`
- **49 CFR § 571.135 (FMVSS 135)** — eCFR (`ecfr.gov`), Parking Brake 20% Grade (S7.12) & Heating Snubs (S7.13) `[V]`
- **ISO 7975, ISO 9816, ISO 19365, ISO 13674-1, ISO 7401, ISO 3888-1, ISO 12021** — ISO vehicle dynamics open/closed-loop test standards `[S]`
- **NHTSA NCAP Fishhook & J-Turn Rollover Protocols** — NHTSA dynamic rollover test procedures `[S]`
- **Euro NCAP MPDB & AE-MDB** — Euro NCAP frontal offset & side-impact protocols `[S]`
- **FHWA / TTI Pavement Edge Drop-Off & SafetyEdge** — Zimmer & Ivey / FHWA studies `[S]`
- **Nardò Technical Center (Porsche Engineering)** — `porscheengineering.com/nardo/en/` & Nardò Ring specs `[V]`
- **UTAC Millbrook Proving Ground** — Millbrook facilities & tracks `[V]`/`[S]`
- **Applus+ IDIADA Proving Ground** — Braking, gradients, comfort, and Belgian block durability tracks `[S]`
- **BeamNG.drive Gridmap v2** — 11-zone physics test map layout `[S]`
- **Aquaplaning / VDA & TTI Hydroplaning Protocols** — Hydrodynamic wedge physics `[V]` & trough test parameters `[S]`
