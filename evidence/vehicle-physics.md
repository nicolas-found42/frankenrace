# Vehicle physics and verification

Frankenrace advances every garage vehicle using its selected dimensions, mass and drivetrain. Evidence varies by vehicle and field. The garage identifies the profile, and the catalog audit exposes its inputs and source links. The simulation still has measurable errors against instrumented cars.

## Look up a vehicle

```sh
python3 scripts/audit-vehicle-specs.py
python3 scripts/audit-vehicle-specs.py --car midnight-club-3-remix/mc3_vp_350z_04
```

The garage contains 1,262 entries from five games. The stock donor layer includes 730 Gran Turismo 4, 178 Gran Turismo, 94 Midnight Club 3 and 35 Ford Racing 2 entries. A further 161 Gran Turismo entries have a wheelbase calculated from their own front and rear wheel centers in the original day and night graphics. Their underlying drivetrain and mass still start from class estimates. The 64 Midnight Club Los Angeles entries start from the class and mesh data. Published records can supply individual fields on top of either base. Run the audit for current field counts, or pass `--list` to see the layers for every ID. [Published configurations and primary references](../assets/vehicle_specs.json)

Model year, trim, transmission, market and mass definition can change the answer. The 2004 350Z asset uses the US Track six-speed as a representative configuration. The 2007 Vantage Roadster has a 1.865 m body and spans 2.025 m across the mirrors. Contact uses the body width and artwork uses the visible width. Mazda’s reported 845 kg for the No. 55 787B is the 1991 Le Mans regulatory minimum. Fuel, driver and race setup affect its operating mass. Its R26B torque curve uses approximate readings from Mazda’s engine paper and its aero coefficients reproduce the designer’s scale-model test at an assumed air density. The RX-7 A spec LM Edition uses a Gran Turismo specification. A corresponding physical test vehicle has yet to be identified. [Nissan instrumented test](https://www.motortrend.com/reviews/2004-honda-s2000-vs-mazda-rx-8-vs-nissan-350z-compact-sport-coupe-comparison) · [Aston Martin brochure](https://xr793.com/wp-content/uploads/2022/01/2007-Aston-Martin-Vantage-Roadster.pdf#page=30) · [Mazda Le Mans history](https://www.mazda.com.au/mazda-news/mazda-787b-35-years-le-mans-win/) · [Mazda R26B engine paper](https://doi.org/10.4271/920309)

The GT1 wheelbase extraction uses the mean longitudinal position of each axle’s matching wheel anchors. In the 178 stock cars with a separate specification, the mean absolute difference between rendered and specified wheelbase is 10.9 mm and the largest is 213.6 mm.

The GT4 extractor joins exact stock tables at the donor’s part IDs. It constructs RPM–torque curves for 553 entries with usable samples and rating anchors. Published engine ratings can supersede a donor curve. When a profile has only peak ratings the simulation interpolates an estimated curve. The runtime selects the gear, calculates engine speed from the driven wheels, applies a launch-clutch approximation and interrupts torque during shifts. These approximations also apply to cars whose actual transmissions have different control laws. [Profile assembly](../crates/frankenrace-sim/src/vehicle.rs) · [Powertrain and chassis](../crates/frankenrace-sim/src/dynamics.rs)

At full accelerator the gearbox holds the current gear while it delivers more wheel force, up to its RPM limit. On the Z06, first gear now reaches 60 mph, as Chevrolet described. The 2007 test car’s engine-speed-to-road-speed measurement and the sixth-gear ratio give a 0.3333 m effective rolling radius. The owner manual places fuel cutoff near 7,100 rpm. The resulting 0–60 mph time is 4.65 s against a published 3.60 s. Its slower launch and faster quarter-mile trap remain unresolved. [2007 Corvette owner manual](https://www.chevrolet.com/ownercenter/content/dam/gmownercenter/gmna/dynamic/manuals/2007/chevrolet/corvette/2007_chevrolet_corvette_owners.pdf#page=188) · [EPA test-car data for 2007](https://www.epa.gov/sites/default/files/2016-07/07tstcar.csv) · [Chevrolet model-year release](https://www.corvetteactioncenter.com/history/press/2006/08012006.html)

## What drives the car

The solver integrates longitudinal and lateral velocity and yaw on a plane. At each substep it computes slip at the steered front and rear axles, applies longitudinal load transfer, and shares each axle’s available grip between braking, propulsion and cornering. The coordinate conversion is 10.11 track units per metre. Collision response uses the active body dimensions and mass, the impact point and a rectangular yaw-inertia approximation. The native and browser implementations have parity tests. [CommonRoad single-track model](https://mediatum.ub.tum.de/doc/1379638/776321.pdf#page=4) · [Catto on rigid-body impulses](https://box2d.org/files/ErinCatto_SequentialImpulses_GDC2006.pdf#page=19)

A vehicle with an applicable EPA coastdown record uses its target A, B and C coefficients as the clean-air road load. The value labelled equivalent test weight in the source is the dynamometer inertia class. Other cars use rolling resistance and a quadratic drag estimate. Only an identified aerodynamic profile contributes speed-dependent lift or downforce. Motorcycles include a nominal 75 kg rider and, where the source specifies dry mass and capacity, an explicit operating-mass adjustment. Lean follows realized lateral acceleration with a response lag. [EPA test-car data](https://www.epa.gov/compliance-and-fuel-economy-data/data-cars-used-testing-fuel-economy) · [Motorcycle assumptions](../crates/frankenrace-sim/src/motorcycle.rs)

## Repeat a measurement

For a native driving session, point `FRANKENRACE_TELEMETRY_JSONL` at a new file when launching the desktop app. Each JSON line records a vehicle, session, time, driver commands, pose, world velocity, tire compound, water level, grip and chassis telemetry. The recorder samples each racing frame after contact resolution. Its axle forces and acceleration come from the last chassis substep before any barrier or vehicle impulse. Scripted pit service, completed cars and replay playback are excluded. Existing capture files are preserved.

```sh
FRANKENRACE_TELEMETRY_JSONL=/tmp/frankenrace-drive.jsonl cargo run --release --bin frankenrace
```

```sh
cargo run -q -p frankenrace-sim --example vehicle_test -- \
  --car midnight-club-3-remix/mc3_vp_350z_04 --trace-csv /tmp/350z.csv
cargo run -q -p frankenrace-sim --example stanford_replay -- \
  --trace-csv /tmp/grandsport.csv
```

The flat-road benchmark starts at full throttle from rest. It reports zero-rollout times, time to travel one foot, braking distances, terminal and final-66-ft average quarter-mile speeds, and skidpad laps within a stated path tolerance. Timing gates and tire condition in period road tests introduce uncertainty. Trace columns include commands, velocity, yaw, acceleration, gear, RPM, slip angles, normal loads, realized tire forces and driveline demand. Body forces are model outputs in newtons. The Stanford replay uses recorded handwheel and pedal inputs and compares motion against inertial and position measurements. [Road-test comparisons](vehicle-benchmark-references.md) · [Stanford telemetry, residuals and attribution](stanford-replay.md)

On the previous main revision, the default 350Z reached 60 mph in 0.52 s and completed the quarter in 8.03 s in a flat, dry test. The current model takes approximately 5.46 s and 14.02 s. MotorTrend reported 5.3 s and 13.77 s. Its 0.87 g skidpad result was used to set the estimated lateral grip coefficient, so it is a calibration point. The acceleration and braking measurements were held out of that adjustment. [Original 350Z comparison](https://www.motortrend.com/reviews/2004-honda-s2000-vs-mazda-rx-8-vs-nissan-350z-compact-sport-coupe-comparison)

## Rebuild the stock donor data

With the separately extracted game data in a sibling `carmodels` checkout, regenerate into temporary files and compare. The extraction used checkout `1a283f2463db4f71f73ac15f72d1b93c93e055b6`. Both scripts accept `--carmodels PATH`.

```sh
python3 tools/carmodels/extract_gt_stock.py --output /tmp/gt_stock.json
cmp /tmp/gt_stock.json assets/gt_stock.json
python3 tools/carmodels/extract_additional_stock.py --output /tmp/additional_stock.json
cmp /tmp/additional_stock.json assets/additional_stock.json
```

## Limits of the comparison

Available measurements cover a small subset of the roster and driving conditions. Tire temperature, compound-specific forces, transient slip, damper motion, differential behavior and motorcycle rider inputs have incomplete or absent measurements. Body deformation, steering feedback, a surveyed driving surface and full suspension geometry would require additional models and inputs. The game’s original Dijon loop measures 636.987 m along its sampled centerline. The actual circuit measures 3,801 m. An elevation profile for real Dijon requires an aligned road surface before it can be used to validate grade or camber here. [Circuit geometry](../languages/c/track.c) · [Dijon race briefing](https://www.funcup.net/wp-content/uploads/2025/04/LONG-VERSION-BRIEFING-FC-FRANCE-DIJON-2025.pdf#page=7)
