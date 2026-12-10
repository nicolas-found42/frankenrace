# Deep run telemetry: reconstructing exactly what happened

**Scope:** what physics-engine developers and motorsport data engineers record so that someone who did not watch a run can rebuild it exactly, and how that maps onto FrankenRace's existing `RaceRecorder` (`crates/frankenrace-sim/src/telemetry.rs`). That recorder writes one JSONL line per frame per car. Each line holds controls, pose, a contact net-impulse block, per-axle `AxleForces`, and per-wheel `WheelForces` (load, Fx, Fy, slip angle and ratio, omega, camber, steer, temperature, `abs_active`, `locked`, `on_grass`, `on_curb`). It also carries `tcs_active`/`asm_active`, `pre_contact_velocity`, and the `model_inputs` sent once per model.

**Tags:** [V] means I fetched the page and read the cited text. [S] means the claim rests only on a search-engine summary. Its URL is the canonical page the summary pointed to (the summaries returned only redirect links), so verify it before relying on it. Where I propose something without a source, I say so.

---

## 1. Per-substep internals beyond standard telemetry

- **Substeps are a first-class solver parameter and should be logged.** Box2D divides each step into sub-steps, recommends 4, and notes that 8 sub-steps at a 1/60 s step means solving at 480 Hz. It recommends a fixed step of 1/30 s or smaller. [V] https://box2d.org/documentation/md_simulation.html
- **Solver iteration counts are part of the debug state.** Unity's Physics Debugger shows each body's Velocity, Angular Velocity, Max Linear/Angular Velocity (the clamps), Solver Iterations and Solver Velocity Iterations. [V] https://docs.unity3d.com/Manual/PhysicsDebugVisualization.html
  - Implication: log the active **limits** (`maxLinearVelocity`, steer limit, RPM limiter) next to the values, so you can tell when a value sits on a clamp.
- **Pre-solve versus post-solve state.** OmniPVD records the operations leading up to each frame, then the post-simulation state. Its docs define a frame as "the list of user operations… leading up to the simulation of a frame and the subsequent transforms of the objects involved for that frame". [V] https://nvidia-omniverse.github.io/PhysX/physx/5.4.1/docs/OmniVisualDebugger.html
  - FrankenRace already does a small version of this with `pre_contact_velocity` and `frame_contact_velocity_delta`. Extend the same split to forces: free-flight forces, then contact response.
- **Tire-model intermediates.** Pacejka '94 parameter guides document the load-dependent shifts and coefficients, for example a12/b12 ("vertical shift when approaching zero load… must be verified for coherency at the configured minimum load"). [V] https://www.edy.es/dev/docs/pacejka-94-parameters-explained-a-comprehensive-guide/
  - Diagnostic value: the formula's inputs (Fz, slip, camber) and its intermediates (peak μ after load sensitivity, the normalised slip at which force saturates) explain why a force came out as it did. A force value alone does not.
  - **Proposed:** per wheel, log `mu_peak_effective`, `fx_max`, `fy_max`, combined-slip utilisation `sqrt((Fx/Fx_max)²+(Fy/Fy_max)²)`, and a `saturated` flag (utilisation > 0.98).
- **Force breakdown on the chassis.** The engine debuggers record "forces applied to rigid bodies", mass properties and centre of mass per frame (OmniPVD [S], same URL). For a car this becomes a body-frame ledger, where every term should sum to the observed `m·a`:
  - Σ tire Fx and Fy, and tire yaw moment
  - aero drag and downforce, front and rear
  - rolling resistance
  - grade gravity (FrankenRace already logs `gravity_body_long_mps2`)
  - contact impulse divided by dt
  - **Proposed:** a per-tick `residual_N` field that checks this sum (the "ledger" idea, with no source).
- **Determinism and state checkpoints.**
  - Jolt's `StateRecorder` "records the state of a physics system". It "can be used to check if the simulation is deterministic by putting the recorder in validation mode" and "can be used to restore the state to an earlier point in time". It saves only simulation-modified state, not configuration. [V] https://jrouwe.github.io/JoltPhysics/class_state_recorder.html
  - Jolt also has hash-based validation in its PerformanceTest (`-validate_hash`). [S] https://github.com/jrouwe/JoltPhysics
  - Gaffer: fixed timesteps make exact reproducibility possible ("exact reproducibility from one run to the next given the same inputs"). [V] https://gafferongames.com/post/fix_your_timestep/

## 2. Input pipeline tracing

- No engine debugger I checked records the input chain, so this section rests on motorsport and logging practice.
- **MoTeC i2 setup sheets.** These record vehicle parameters (spring rates, gear ratios) with each log file, "can then be used in maths to create vital analysis channels". Steering ratio and pedal maps are the input-side equivalent: store them once per run. [V] https://www.motec.com.au/hessian/i2/help/Math_Expressions.htm (that URL serves the i2 feature page)
- **MoTeC analysis needs road-wheel angle, not steering-wheel angle.** You scale by the rack ratio, so log both, with the ratio in metadata. [S] (MoTeC understeer-angle practice; see §7)
- **Proposed per-tick chain** (no source):
  - `raw` (device axis value)
  - `shaped` (deadzone and curve applied)
  - `assisted` (the AI or auto-drive output, if any)
  - `actuator` (`steer_rad` after the rate limit and the `STEER_LIMIT_RAD` clamp)
  - `abs_brake_scale`, `tcs_torque_cut_Nm`, `asm_yaw_moment_Nm`. These are amounts, not just the current booleans.
  - `input_frame` versus `sim_tick`, to expose latency in frames.

## 3. Collision and contact diagnostics

- **Unity** shows, per contact:
  - the point
  - the normal ("an arrow that starts in the contact point and faces the contact normal")
  - the separation ("a segment and disc")
  - the impulse ("an arrow… in the normal direction, with a length equal to the length of the impulse")
  - colours per collider pair

  [V] https://docs.unity3d.com/Manual/PhysicsDebugVisualization.html
- **OmniPVD** streams "all contact data for all scenes" by default. Legacy PVD could switch contacts, scene queries and constraints on or off per scene. Its gizmos draw collision contacts, bounding boxes, velocities, mass and transform frames. [V] https://nvidia-omniverse.github.io/PhysX/physx/5.4.1/docs/OmniVisualDebugger.html
- **Chaos Visual Debugger (UE5)** records Chaos simulations and runtime state. It can load several recordings at once and attach to running client and server builds. [V] https://dev.epicgames.com/documentation/en-us/unreal-engine/chaos-visual-debugger-in-unreal-engine
  - Per-particle velocities, a Collision Data Inspector (contact pairs, penetration, normals), and separate "Game Frames" and "Solver" timelines for scrubbing substeps. [S] https://dev.epicgames.com/documentation/en-us/unreal-engine/chaos-visual-debugger-user-guide-in-unreal-engine
- **Box2D**
  - Rays starting inside a convex shape register no hit, a classic source of missing ground rays. [V] https://box2d.org/documentation/md_collision.html
  - CCD sweeps from the old pose to the new pose and computes a time of impact (TOI), so log whether CCD fired and the TOI fraction. [V] https://box2d.org/documentation/md_simulation.html
- **For FrankenRace, per contact event:**
  - `wall_strike` (already logged)
  - contact point (world)
  - normal
  - penetration before and after resolution
  - normal and tangential impulse
  - restitution and friction used
  - collider id, segment index, surface material
- **Per wheel, per tick:** surface id plus a `surface_changed_this_tick` marker, plus ground-sample height and normal if the road has elevation.

## 4. Event-detection heuristics

**Oversteer and spin**
- Motorsport analysts flag oversteer when steering and yaw rate have opposite signs (counter-steer), alongside a spike in sideslip β. Integrating the flag over a lap gives a cumulative score. [S] (summary of hpacademy / automotivepapers material, e.g. https://www.hpacademy.com/technical-articles/)
- Under/oversteer is measured by understeer angle: `δ_road − L·r/V` (positive means understeer, negative means oversteer). [S] (see §7)

**Proposed detectors** (engineering defaults, not from a source; tune on FrankenRace data):

| Event | Condition | Notes |
|---|---|---|
| Spin | \|β\| > 25° for > 0.2 s, or heading change > 90° relative to the velocity vector | β = atan2(v_lat, v_long), only at V > 5 m/s |
| Snap oversteer | d\|β\|/dt > 60°/s, or yaw-rate error `r − V·δ/(L + K·V²)` above 0.3 rad/s while counter-steering | |
| Wheel lift | Fz < 2% of static corner load for > 50 ms | |
| Lockup | slip ratio < −0.9, or ω ≈ 0 at V > 3 m/s | `locked` already exists |
| Wheelspin | slip ratio > 0.25 (road) on a driven wheel for > 0.1 s | |
| Bottoming | suspension travel at the bump stop, or heave below the floor clearance | |
| Saturation | combined utilisation > 0.98 on 2 or more wheels | |
| Numeric | any NaN or Inf; \|a\| > 50 g with no contact; energy gain | Energy gain: KE+PE rising with no drive force, or (ΔE − W_drive − W_contact) / E > 5% per tick |
| Teleport | \|Δpos − v·dt\| > 0.5 m, or \|Δheading − r·dt\| > 0.2 rad in one tick | Reset and respawn must be logged explicitly so they are not counted |
| Stuck | V < 0.5 m/s for > 3 s while throttle > 0.5 | |

## 5. Frame and render context

- With an accumulator loop, the rendered state is an interpolation: `alpha = accumulator / dt`, then `state = current·alpha + previous·(1−alpha)`. Gaffer also describes the "spiral of death", where the sim cannot keep up and steps pile up. [V] https://gafferongames.com/post/fix_your_timestep/
- **Implication:** to align a screenshot with sim state, log per render frame:
  - `render_frame`
  - `sim_tick_prev`, `sim_tick_curr`
  - `alpha`
  - `steps_this_frame`
  - `frame_dt_wall`
  - `dropped`, when steps were capped
  - camera pose: position, target, fov, mode
- Box2D adds that bodies created after the step do not collide that frame, so event ordering within a frame matters. [V] https://box2d.org/documentation/md_simulation.html

## 6. Replay and debug tools: what they capture

| Tool | Per-frame capture | Source |
|---|---|---|
| **rerun.io** (Rust SDK) | Entity paths ("like folders") holding components ("like files"); archetypes such as Points2D/3D, Transform3D, Scalars, Image, Mesh3D; arbitrary extra components via AnyValues | [V] https://rerun.io/docs/concepts/entity-component |
| | Several timelines per log call: sequence (`frame_idx`), timestamp, or duration, all stored as i64 ns. Auto `log_time`, opt-in `log_tick`. The viewer chooses which timeline to scrub | [V] https://rerun.io/docs/concepts/timelines |
| | `static=True` data belongs to all timelines and is never garbage-collected, so it suits track mesh and car params. Logging a new entity path every frame grows without bound | [V] https://rerun.io/docs/howto/visualization/limit-ram |
| | Rust: `RecordingStreamBuilder::new(..).save("x.rrd")`; columnar `send_columns` with `TimeColumn` for bulk timeseries | [S] https://docs.rs/rerun |
| **OmniPVD** (PhysX) | Per-frame object attributes, transforms, and contacts by default. Exports a recorded frame (transforms only) to Physics USD, which can partially re-initialise a sim; legacy PVD exported RepX. Debug, memory and profiling stats | [V] OmniPVD URL above |
| **Chaos Visual Debugger** | Recordings of solver state, multi-recording comparison, live attach to builds | [V]/[S] CVD URLs above |
| **Jolt** | `DebugRendererRecorder` writes draw commands to `.jor` for JoltViewer [S]; `StateRecorder` handles snapshot, restore and determinism validation [V] | https://jrouwe.github.io/JoltPhysics/class_state_recorder.html |
| **Unity Physics Debugger** | Collision geometry, velocities, solver iterations, contacts (point, normal, separation, impulse) | [V] Unity URL above |
| **BeamNG.tech** | Advanced IMU up to 2000 Hz (accel, smoothed accel, angular velocity and acceleration); Powertrain sensor (per-device torque and RPM); Vehicle Signal Logger exports chosen signals (including a Wheels category) to CSV | [S] https://documentation.beamng.com/beamng_tech/ |
| **Havok VDB** | Not verified (fetch failed) | — |

**Verdict on rerun:** it fits well as an optional *viewer* sink.
- It is Rust-native, handles timeseries, 3D poses, meshes and images on shared timelines, and lets you add `sim_tick` and `render_frame` as separate timelines.
- It should not be the canonical archive. The `.rrd` format is versioned with the SDK, and an LLM cannot read it. Keep JSONL or Parquet canonical and export to `.rrd` on demand.

## 7. Motorsport data practice

- **MoTeC i2**
  - Maths expressions, plus smooth/scale/offset maths, stored per project.
  - Channel reports give min, max, average and standard deviation per track section or lap.
  - Track reports draw a channel as a colour gradient on the map.
  - Section time reports show gains and losses against an overlay.
  - Setup sheets store vehicle parameters per log for use in maths.
  - Export to CSV or Matlab.

  [V] https://www.motec.com.au/hessian/i2/help/Math_Expressions.htm (feature page)
- **Understeer angle:** `US = δ_road − L·r/V`, or the lateral-accel form `δ_road − L·a_y/V²`. Use the road-wheel angle and guard V (e.g. `max(V, 5)`). [S] (eng-tips / automotivepapers / researchgate summaries)
- **Other derived channels:** combined g `sqrt(gx²+gy²)` and the g-g diagram, yaw-rate gain, and phase segmentation (straight / braking entry / mid-corner / exit) with per-corner aggregates such as minimum speed and time to full throttle. Derivative channels need low-pass filtering. [S] (hpacademy / optimumg summaries)

## 8. Making logs agent-friendly

Sourced practice:
- MoTeC keeps setup parameters with each log. [V]
- Rerun separates static data (stored once) from temporal data and supports several timelines. [V]
- Jolt saves only simulation-modified state, which keeps snapshots compact. [V]

Proposed:
- **A self-describing header** (`schema.json`): channel name, unit, frame (world or body, sign convention), rate, and source (raw, derived, or a formula string such as MoTeC maths).
- **A summary first:** `summary.json` with per-lap and per-sector stats (min/max/mean/std, the MoTeC report style).
- **An event index:** `events.jsonl` with `{type, car, tick_start, tick_end, severity, key_values, detector_version}`, which points into the full-rate data.
- **Bounded size:**
  - Low-rate channels (10 Hz) for the whole run.
  - A full-rate ring buffer (e.g. 2 s before to 1 s after) dumped per event.
  - Periodic state snapshots (a Jolt-style checkpoint every N seconds) so any window can be re-simulated exactly from the input log.

---

## Recommendations for FrankenRace

These build on the existing `RaceRecorder` JSONL fields. Thresholds are proposed defaults to calibrate.

### Channel groups (add to per-tick data or the ring buffer)
1. **`meta`** (once per run):
   - schema version
   - git SHA
   - sim dt
   - substeps
   - RNG seed
   - track id and hash
   - per-car `model_inputs` (already partial)
   - steering ratio and pedal curves
   - assist settings
   - `STEER_LIMIT_RAD` and other clamps
2. **`timing`** (per render frame):
   - `render_frame`
   - `sim_tick_prev/curr`
   - `alpha`
   - `steps_this_frame`
   - `wall_dt`
   - `steps_capped`
   - camera pose: position, target, fov, mode
3. **`input_chain`**:
   - `raw → shaped → assisted → actuator` for steer, throttle and brake
   - `abs_brake_scale[4]`, `tcs_torque_cut_nm`, `asm_yaw_moment_nm`, alongside the existing booleans
   - `steer_rate_limited`, `steer_clamped`
4. **`tire[4]`** (adds to `WheelForces`):
   - `mu_peak_eff`
   - `fx_max`, `fy_max`
   - `utilisation`
   - `saturated`
   - `surface_id`, `surface_changed`
   - `ground_h`, `ground_normal`
   - `susp_travel`, `bump_stop`
5. **`force_ledger`** (body frame):
   - Σ tire Fx and Fy, and tire Mz
   - aero drag
   - downforce front and rear
   - rolling resistance
   - grade gravity
   - contact force (impulse/dt)
   - `residual_n = m·a − Σ`
6. **`contacts[]`**:
   - point, normal
   - penetration before and after
   - normal and tangential impulse
   - collider and segment id
   - CCD/TOI if applicable
7. **`integrity`**:
   - `nan_flag`
   - `energy_j` (KE+PE), `dE_unexplained_j`
   - `pose_jump_m`
   - `clamps_hit` bitmask (RPM limiter, steer limit, velocity caps)
   - `substeps_used`

### Event detectors (`events.jsonl`)

| id | Condition (V = speed) |
|---|---|
| `spin` | \|β\| > 25° for 0.2 s at V > 5 m/s, or heading rotates > 90° relative to velocity |
| `snap_oversteer` | d\|β\|/dt > 60°/s, or yaw-rate error > 0.3 rad/s with counter-steer (sign(δ) ≠ sign(r)) |
| `understeer_push` | US angle > 4° for 0.5 s at a_y > 0.5 g |
| `wheel_lift` | Fz < 0.02 · static corner load for 50 ms |
| `lockup` | slip ratio < −0.9 at V > 3 m/s for 0.1 s |
| `wheelspin` | slip ratio > 0.25 on a driven wheel for 0.1 s |
| `bottoming` | bump stop hit or heave below the floor clearance |
| `tire_saturation` | utilisation > 0.98 on 2 or more wheels for 0.2 s |
| `wall_hit` | contact impulse > 0 (severity = \|J\|/m in m/s) |
| `off_track` | surface changes to grass, or the curb sequence starts |
| `numeric_fault` | any NaN or Inf |
| `energy_gain` | dE_unexplained > 5 % of E or > 2 kJ per tick |
| `accel_spike` | \|a\| > 50 g without contact |
| `teleport` | \|Δp − v·dt\| > 0.5 m or \|Δψ − r·dt\| > 0.2 rad, unless a `reset`/`respawn` event was logged |
| `stuck` | V < 0.5 m/s for 3 s with throttle > 0.5 |
| `frame_drop` | steps capped or `wall_dt` > 2× the target |
| `determinism_mismatch` | the state hash differs on replay |

### File layout (per run)

```
runs/<date>-<route>-<sha>/
  meta.json           # schema version, units, frames, dt/substeps, seed, car params, clamps
  schema.json         # channel -> {unit, frame, rate, source/formula}
  summary.json        # per lap/sector/car stats (min/max/mean/std), event counts
  events.jsonl        # anomaly index: type, car, tick range, severity, key values
  inputs.jsonl        # full input chain every tick (enables exact re-sim)
  trace_10hz.jsonl    # existing RaceRecorder fields, decimated
  windows/<event-id>.jsonl   # full-rate ring-buffer dump (-2 s..+1 s), all channel groups
  snapshots/<tick>.bin       # state checkpoints every 10 s (Jolt-style), with hash
  frames/<render_frame>.png  # optional screenshots, named by render_frame; timing.jsonl maps them to ticks
  timing.jsonl        # render_frame -> sim ticks, alpha, camera pose
  run.rrd             # optional rerun export (viewer only, not canonical)
```

Key principle: logging `inputs.jsonl` plus snapshots makes the run re-simulatable, which is what really enables exact reconstruction. Everything else is an index into that.
