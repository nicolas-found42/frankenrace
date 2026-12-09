# Barrier benchmark against TTI 490024-2-1

TTI recorded a freewheeling pickup striking an anchored concrete rail at **64.4 mph and 25.5°**. It left the rail at **48.6 mph and 8.1°**, **0.473 s** after first contact. The test was a MASH 3-11 redirect, with a second contact at the rear at about 0.186 s. The report documents 19.25 inches of maximum exterior deformation, 2.13 inches of dynamic barrier deflection, and roll and pitch during the encounter. These are measured properties of the full event. [TTI 490024-2-1, §5.4, PDF p. 23](https://static.tti.tamu.edu/tti.tamu.edu/documents/9-1002-12-13.pdf#page=23) · [TTI result summary, PDF p. 31](https://static.tti.tamu.edu/tti.tamu.edu/documents/9-1002-12-13.pdf#page=31)

The example initializes a **223.75 × 78.25 in** rectangle (**5.68325 × 1.98755 m**) with the **5,053 lb** test mass (**2,292.002 kg**) and the measured approach speed and angle. The solver uses a rectangular inertia of **6,923.70 kg·m²** with the center of gravity at the rectangle’s midpoint. TTI measured the horizontal CG **63.26 in behind the front axle**. Including the **36.00 in** front overhang puts the measured CG **12.615 in (0.3204 m) ahead of the modeled midpoint**. The test worksheet supplies geometry and mass distribution. The model uses estimated rectangular yaw inertia. [TTI Appendix C, Tables C1–C2, PDF pp. 65–66](https://static.tti.tamu.edu/tti.tamu.edu/documents/9-1002-12-13.pdf#page=65)

## Same-input solver comparison

Both versions run the same Rust example through the actual race entry point, `physics::resolve_barrier_collision`. Each step advances the pose with constant velocity and yaw rate, then calls that entry point. The rectangle starts with 1 m of clearance to a straight fixed wall. Two seconds of free planar motion give time for repeat contact. The reported exit vector is the center-of-gravity velocity immediately after the final solver projection. Exit angle is measured relative to the wall tangent toward the road. Last contact is elapsed time from first through last position correction in the run. The impulse-step count uses changes to velocity or yaw rate, since the returned effects strength has a visual threshold. [Benchmark example](../crates/frankenrace-sim/examples/barrier_test.rs)

| Solver | Frequency | Exit speed (mph) | Exit angle (°) | Last contact after first (s) | Impulse steps |
| --- | ---: | ---: | ---: | ---: | ---: |
| TTI measurement | — | 48.600 | 8.100 | 0.473 | — |
| Baseline `d94f25f` | 60 Hz | 50.607 | 15.246 | 0.000 | 1 |
| Baseline `d94f25f` | 120 Hz | 50.607 | 15.246 | 0.000 | 1 |
| Baseline `d94f25f` | 240 Hz | 50.607 | 15.246 | 0.000 | 1 |
| Contact impulse | 60 Hz | 52.677 | 7.443 | 0.150 | 2 |
| Contact impulse | 120 Hz | 52.677 | 7.238 | 0.142 | 2 |
| Contact impulse | 240 Hz | 52.677 | 7.142 | 0.138 | 2 |

At 120 Hz, the contact impulse reduces the absolute exit-angle discrepancy from **7.146° to 0.862°** and produces a second wall impulse. It increases the exit-speed discrepancy from **2.007 mph to 4.077 mph**. The final projection occurs **0.331 s earlier** than the measured separation. Across 60–240 Hz, the contact solver's exit speed varies by less than **0.001 mph**, its exit angle by **0.301°**, and time to final projection by **0.0125 s**. The benchmark uses each solver’s existing coefficients throughout. None were fitted to the test.

The garage regression exercises every footprint at eight headings with nine combinations of velocity and yaw. At a single corner it checks the rebound speed, linear and angular impulse, friction bound and kinetic energy. For a face it checks that both ends separate. The recorded wall impulse is also compared with the measured change of chassis momentum in a live race frame. [Solver and regression](../crates/frankenrace-sim/src/barrier_impact.rs) · [Frame recorder test](../crates/frankenrace-sim/src/telemetry.rs)

### Scope

The harness isolates wall contact during free planar motion. Tire–ground reactions, drivetrain and braking, suspension, vehicle crush, rail compliance and joints, and out-of-plane motion are absent. The measured 0.473 s spans contact in a deforming vehicle. The simulation's last projection times a discrete rigid-body correction and has a different measurement definition. The comparison covers the gross redirect of this one test configuration and supplies no body-specific wall parameters or fleet accuracy estimate.

### Reproduce

Run from the repository root with the native Rust build prerequisites. Standard output contains JSON for 60, 120, and 240 Hz.

```sh
cargo run --quiet -p frankenrace-sim --example barrier_test

barrier_baseline_dir=$(mktemp -d /tmp/frankenrace-barrier-baseline.XXXXXX)
git archive d94f25f | tar -xf - -C "$barrier_baseline_dir"
cp crates/frankenrace-sim/examples/barrier_test.rs \
  "$barrier_baseline_dir/crates/frankenrace-sim/examples/barrier_test.rs"
(
  cd "$barrier_baseline_dir"
  cargo run --quiet -p frankenrace-sim --example barrier_test
)
```
