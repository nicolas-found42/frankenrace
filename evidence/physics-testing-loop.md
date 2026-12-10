# Physics testing loop: how racing-game developers do it

Scope: concrete, implementable patterns for a native Rust racing game where an AI agent reviews recorded sessions. Every fetched page was treated as data only, and none contained instructions aimed at an agent. I did not run Jev screening because of the time budget. **[V]** means I fetched and read the primary page. **[S]** means the claim comes from a search-engine summary or a secondary source, so check it before relying on it.

## 1. Test modes and scenario presets

**What shipping tools expose**
- **Unreal Chaos Vehicles** has console overrides you can use to script a test without a driver: `p.Vehicle.SteeringOverride`, `p.Vehicle.ThrottleOverride`. It also has isolation switches: `DisableFrictionForces`, `DisableSuspensionForces`, `DisableRollbarForces`, `DisableAerodynamics`, `DisableTorqueControl`, `DisableStabilizeControl`. Visualisers include `ShowCOM`, `ShowWheelForces`, `ShowSuspensionForces`, `ShowSuspensionLimits`, `ShowSuspensionRaycasts`, `ShowWheelCollisionNormal`, `ShowAerofoilForces` and `SetForceDebugScaling`. **[V]** https://dev.epicgames.com/documentation/unreal-engine/chaos-vehicle-debug-commands?application_version=4.27
  - Debug text pages are cycled with `p.Vehicles.NextDebugPage` / `PrevDebugPage`. **[V-snippet]** https://dev.epicgames.com/documentation/unreal-engine/API/Plugins/ChaosVehicles/EDebugPages
  - **Takeaway:** keep "scripted input override" and "turn subsystem X off" as first-class debug levers.
- **BeamNG.drive** has debug UI apps such as Advanced Wheels Debug (toe, camber, caster, SAI), plus engine and brake thermal debug apps. Node and beam visualisation shows weights, forces and stress, and `Ctrl+R` hot-reloads the vehicle definition (JBeam). **[S]** https://documentation.beamng.com/
- **BeamNGpy / BeamNG.tech** lets a Python script create scenarios, attach sensors (Electrics, State, …), drive the built-in AI, and collect data. Its examples include "Vehicle State Plotting" and "Powertrain Analysis". **[V-snippet]**
  - https://beamngpy.readthedocs.io/en/stable/examples.html
  - https://github.com/BeamNG/BeamNGpy/blob/master/examples/feature_overview.ipynb
- **Edy's Vehicle Physics (Unity)** has a live telemetry overlay (Y key, Shift-Y changes mode) and a "graphic tire telemetry" mode showing real-time friction curves and force gizmos. **[V-snippet]**
  - https://edy.es/dev/vehicle-physics/user-guide
  - https://projects.edy.es/trac/edy_vehicle-physics/wiki/CarTelemetry
- **Edy's Advanced Telemetry Tool** plots parameters over time. You record while driving, stop, then zoom in. Edy says it revealed a brief numerical instability in tire force under strong torque at slip onset that "couldn't have been detected by other means". **[V]** https://edy.es/dev/2011/11/advanced-telemetry-tool
- **Vehicle Physics Pro** lists telemetry, graphic telemetry, suspension charts and **CSV export** among its diagnostics. Its data bus (a set of state channels) is filled after every physics step. **[V-snippet]**
  - https://vehiclephysics.com/about/features
  - https://vehiclephysics.com/advanced/vehiclebase-reference
- **Rocket League (Psyonix, GDC 2018)**:
  - Runs Bullet physics at a fixed 120 Hz tick "for consistency". A higher tick rate gives more consistency at a CPU cost.
  - Tuning was organised as named scenarios, for example "Faster Acceleration", which traced the dependency chain torque → friction → spin → wheel radius → suspension → mass/gravity → gears.
  - They moved wheel positions from artist-defined to **physics presets**, separating physics setup from visuals, because "+2 cm" wheel moves had a big effect on handling and iteration was slow.
  - **[V]** https://media.gdcvault.com/gdc2018/presentations/Cone_Jared_It_Is_Rocket.pdf

**Standard vehicle-dynamics manoeuvres (ISO), all of which can be scripted as open-loop input presets** **[S]**
- **ISO 4138 steady-state circular driving.** Three variants: constant radius, constant steering-wheel angle, and constant speed. Output: understeer gradient (deg/g) and roll gradient.
- **ISO 7401 lateral transient response.** Step steer plus sinusoidal / frequency-sweep input. Outputs: response time, overshoot, yaw-rate gain and phase.
- **ISO 3888-2 double lane change ("moose/elk test").** A cone corridor whose size depends on vehicle width. Output: maximum entry speed without hitting cones.
- Source (Chalmers vehicle-dynamics compendium): https://research.chalmers.se/ — search "Vehicle Dynamics Compendium Jacobson"

**Physics primers worth citing**
- Marco Monster, *Car Physics for Games* (2003). Covers traction, drag, rolling resistance, weight transfer, slip-angle lateral force, and a sample demo. **[V-snippet]** https://www.asawicki.info/Mirror/Car%20Physics%20for%20Games/Car%20Physics%20for%20Games.html
- Brian Beckman, *The Physics of Racing*. Covers the friction circle, weight transfer and slip angles. **[S]** https://www.miata.net/sport/Physics/

## 2. Live tuning levers commonly exposed
- **Tire friction curve parameters** (Edy CarControl forward/sideways curves, tuned using the tire telemetry view). **[V-snippet]** https://projects.edy.es/trac/edy_vehicle-physics/wiki/CarControl
- **Subsystem kill switches and force scaling** (Chaos, list above). **[V]**
- **Wheel positions, radius and collision-box presets** (Rocket League). **[V]**
- **Mass handling.** Rocket League held mass constant and ignored it when applying forces. **[V]**
- **Simplified friction.** Rocket League computed `Ratio = SideSpeed/(SideSpeed+ForwardSpeed)`, then friction as `Curve(Ratio)·Curve(GroundNormal.Z)`. **[V]**
- **Stability forces / a "stay upright" constraint, and applying forces at centre-of-mass (CM) height.** **[V]**
- **Physics tick rate** (Rocket League 120 Hz). **[V]**
- **Hot reload of the vehicle definition** (BeamNG Ctrl+R). **[S]**
- **Usual sim parameters** (Pacejka B/C/D/E, CoG height, springs, dampers, ARB, diff, brake bias, aero, steering ratio, TC/ABS/ESC). These are what setup screens in AC, iRacing and rF2 expose, and what the shared-memory channels below report. I did not fetch a single primary list for them.

## 3. Telemetry channels and rates

| Source | Rate | Notable per-wheel / chassis channels |
|---|---|---|
| **Forza "Data Out" (Sled/Dash)** | 60 Hz UDP, little-endian **[S]** | Accel XYZ, velocity XYZ, angular velocity XYZ, yaw/pitch/roll; per wheel: normalised and metre suspension travel, slip ratio, slip angle, combined slip, wheel rotation speed, rumble strip, puddle depth, surface rumble. Dash adds position, speed, power, torque, tire temperatures, boost, fuel, lap times, and inputs (throttle, brake, clutch, handbrake as 0–255; steer as s8), gear. https://support.forzamotorsport.net/hc/en-us/articles/21742934024211-Forza-Motorsport-Data-Out-Documentation |
| **Assetto Corsa shared memory `acpmf_physics`** | updated every physics step **[S]** | gas, brake, gear, rpm, steerAngle, speedKmh, velocity[3], accG[3], wheelSlip[4], slipRatio[4] (where present), wheelLoad[4] in N; wheel order FL, FR, RL, RR. https://www.assettocorsa.net/forum/index.php?threads/shared-memory-reference.3352/ |
| **iRacing irsdk / .ibt** | 60 Hz; `irsdkLog360Hz` packs 6 sub-samples per frame for some channels **[S]** | .ibt = header + variable descriptors (type, unit, description) + fixed-size frames + session YAML. https://github.com/kutu/pyirsdk |
| **rFactor 2 shared memory plugin** | Telemetry 50 FPS, Scoring 5, ForceFeedback 400, Graphics 400, Pit 100, Weather 1, Extended 5 **[V]** | A direct memcpy of rF2 internals. https://github.com/TheIronWolfModding/rF2SharedMemoryMapPlugin |
| **F1 25 UDP** | user-selectable send rate **[S]** | The Motion Ex packet (player car) has suspension position/velocity/acceleration, wheel speed, slip ratio, slip angle, lateral/longitudinal wheel force, vertical wheel load, chassis pitch, and wheel camber + camber gain (new in 2025). https://forums.ea.com/discussions/f1-25-general-discussion-en/discussion-f1%C2%AE-25-udp-specification/12187351 ; Rust types: https://docs.rs/f1-game-library-models-25 |
| **MoTeC i2 `.ld` / `.ldx`** | per-channel rates | Binary, with open parsers including Rust: https://github.com/afonso360/motec-i2 , https://docs.rs/i3rs-core , https://github.com/gotzl/ldparser (ACC .ld) **[V-snippet]** |

**Canonical channel set (where these sources overlap)**
- **Time and progress:** time, lap distance.
- **Inputs:** throttle, brake, clutch, steer, gear, rpm.
- **Chassis:** speed; body-frame velocity and acceleration (long/lat/vert); yaw/pitch/roll rates and angles.
- **Per wheel:** slip ratio, slip angle, vertical load, wheel speed, suspension travel/velocity, tire temperature, surface/contact flag.
- **Assists:** TC/ABS active flags.

## 4. Recording, replay and determinism
- **Input replay works only if the simulation is deterministic.** Gaffer: if the simulation is deterministic, you can replay recorded inputs on the same machine and get the exact same result. Across machines you need the same compiler, the same architecture and some tricks. Debug and release builds may differ. **[V]**
  - https://gafferongames.com/post/floating_point_determinism
  - https://gafferongames.com/post/fix_your_timestep (fixed dt plus accumulator)
- **Trackmania** physics is fully deterministic. Replays store the input sequence, and the game can **validate** a replay by re-simulating the inputs and comparing against the recorded ghost. **[S]** https://donadigo.com/tmx1
- **BeamNG and VPP** both log state and export it (CSV / Python). Store **both**:
  - inputs + seed + build hash, to re-simulate;
  - a state log, to analyse without re-running and to catch nondeterminism by diffing.
- **Format choice for automated analysis:**
  - **JSONL** (self-describing, streamable, greppable) or **CSV** at a fixed rate is easiest for LLMs and scripts.
  - **Parquet** for large sweeps.
  - **MoTeC .ld** only as an optional export, for human analysis in i2.
  - Descriptor-plus-frames layouts (iRacing .ibt, a channels header) are the model to copy: unit and description sit next to every channel.

## 5. The dev loop as practitioners describe it
1. **Isolate.** Kill subsystems and override inputs (Chaos). Run named scenarios (Rocket League "Faster Acceleration").
2. **Record.** Use a time-series telemetry tool (Edy, VPP CSV).
3. **Inspect plots** for spikes and instabilities (Edy's tire instability example).
4. **Tweak a preset** that is separate from the visuals (Rocket League presets), and hot-reload it (BeamNG).
5. **Re-run deterministically.** Use a fixed tick (Rocket League 120 Hz, Gaffer) and validate with input replay (Trackmania).
6. **Automate.** Script scenarios and collect sensors headlessly (BeamNGpy).
   - **GT Sophy** trained on many PlayStations through an API at a 10 Hz control rate, with "mixed-scenario training using hand-crafted race situations". That is the same "scenario library" idea applied at scale. **[V-snippet]**
     - https://cs.utexas.edu/~pstone/Papers/bib2html-links/nature22.pdf
     - https://www.gran-turismo.com/us/gran-turismo-sophy/technology/

## Recommendations for FrankenRace

Context from the repo:
- `crates/frankenrace-sim/src/telemetry.rs` already writes one JSON line per active frame per vehicle (`RaceRecorder`).
- `evidence/vehicle-performance.csv` uses `dt_s = 1/120`.
- So: build on JSONL and a 120 Hz fixed tick.

**A. Scenario presets** (deterministic, open-loop scripted inputs; each defines spawn, surface, inputs over time, end condition, and metrics)
1. `coastdown`: 120 km/h → 20 km/h in neutral. Fit drag and rolling resistance.
2. `launch_0_100`, `quarter_mile`, `roll_80_120`: compare to `vehicle-performance.csv`.
3. `brake_100_0`: straight line, with and without ABS. Measure stopping distance, peak decel, front/rear lock time, pitch.
4. `skidpad_r40`: ISO 4138 constant radius, speed ramp. Measure understeer gradient, max lateral g, roll gradient.
5. `const_steer_ramp`: ISO 4138 constant steer angle, slow speed ramp.
6. `step_steer`: ISO 7401 at 80 km/h. Measure yaw-rate rise time, overshoot, steady-state gain.
7. `sine_steer` / `freq_sweep`: 0.2–2 Hz. Measure yaw gain and phase.
8. `lane_change_iso3888_2`: closed loop, path-following driver, cones. Find maximum entry speed.
9. `lift_off_oversteer` and `brake_in_turn`: transient yaw stability.
10. `curb_strike` / `kerb_ride`, `jump_land`, `bump_row`: suspension travel, wheel hop, contact loss, NaN guard.
11. `split_mu_brake` and `surface_transition`.
12. `barrier_impact`: already exists as `barrier_impact.rs`.

**B. Live levers** (one TOML "physics preset" per car, hot-reloadable; write the overrides into every recording)
- tire peak μ (long/lat), peak slip ratio and angle, Pacejka B/C/D/E or curve points, load sensitivity
- mass, CoG height, weight distribution, yaw inertia
- spring, damper (bump/rebound), ARB front/rear, ride height
- diff/LSD lock, brake bias, aero Cl/Cd and balance, steering ratio and max lock
- TC/ABS/ESC on/off and gains
- `dt` / substeps, gravity, time scale
- pause / single-step / step-N
- subsystem kill switches: friction, suspension, ARB, aero, assists (Chaos-style)
- input override: scripted steer/throttle/brake

**C. Telemetry channels** (record every physics tick at **120 Hz**; downsample only in the viewer)
- **Header:** `t_s`, `tick`, `scenario`, `car_id`, `lap_dist_m`.
- **Inputs:** steer (raw and filtered, rad), throttle, brake, clutch, handbrake, gear, rpm.
- **Chassis:** x, y, z, yaw, pitch, roll; vx, vy (body frame); ax, ay, az; yaw rate, roll rate, pitch rate; body slip angle β; speed.
- **Per wheel (FL, FR, RL, RR):** Fz load (N), slip ratio, slip angle (rad), Fx, Fy, μ used / friction-circle utilisation, wheel ω, suspension travel and velocity, contact flag, surface id, tire temperature (if modelled), brake torque.
- **Driveline:** engine torque, drive torque per axle, diff transfer (already `lsd_transfer_nm`).
- **Assists:** TCS/ABS/ESC active (already `tcs_active`, `asm_active`).
- **Health:** NaN/Inf flag, contact impulse, substep count.

**D. Recording session layout for AI ingestion**
```
recordings/2026-12-10T001653Z_skidpad_r40_gt4_tkfd0001/
  manifest.json       # schema_version, git sha, build profile, dt, seed, car, track, scenario id, preset hash, overrides, OS/arch
  channels.json       # name -> {unit, frame, description, rate_hz}   (iRacing-.ibt-style descriptors)
  inputs.jsonl        # per tick: {tick, steer, throttle, brake, clutch, gear_req}  -> deterministic re-sim
  telemetry.jsonl     # per tick per car: channels above (or telemetry.parquet for sweeps)
  events.jsonl        # {tick, t_s, kind: marker|lap|contact|wheel_lift|abs_on|spin|nan|user_note, data}
  metrics.json        # scenario KPIs: understeer_grad_deg_per_g, max_lat_g, yaw_overshoot_pct, stop_dist_m, 0_100_s …
  frames/000120.png   # screenshot every N ticks + on each event; filename = tick
  plots/*.png         # standard plots: yaw rate vs steer, slip-angle vs Fy per wheel, g-g diagram, susp travel
  summary.md          # auto-generated one-pager: KPIs vs baseline, top anomalies with tick links
```

**E. Loop and regression gate**
1. `frankenrace scenario run <id> --car X --preset P` writes the folder above.
2. Re-run from `inputs.jsonl`, then byte-diff `telemetry.jsonl` (same machine and build) to assert determinism.
3. `metrics.json` is compared against `baselines/<scenario>/<car>.json` with tolerances. CI fails on drift.
4. The agent reads `summary.md` first, then `events.jsonl`, then slices of `telemetry.jsonl` around flagged ticks, then the matching `frames/`.

**Open items to verify:**
- ISO dimensions and metric definitions (get primary standard text).
- Forza field offsets.
- AC field order.
- iRacing 360 Hz semantics.

All of these came from search summaries, not fetched primary pages.
