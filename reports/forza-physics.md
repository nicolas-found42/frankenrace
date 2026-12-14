# Forza Motorsport 4 stock physics evidence

The supplied Xbox 360 discs give us stock-car data and stored performance summaries. A car-by-car comparison can use those summaries for calibration. Matching steering, braking, and throttle response requires controlled driving traces from both games.

## What the discs contain

- **Stock vehicle inputs.** The play-disc database has 503 `Data_Car` rows, of which 501 are marked drivable. The table contains tire sizes, weight distribution, steering and assist parameters, body-aero terms, and game-specific torque and drag scales. Other tables contain body geometry, engine and motor properties, torque curves, stock transmission and differential selections, brake settings, spring and damper characteristics, anti-roll bars, and tire friction curves with separate load, temperature, pressure, wear, and camber effects. The schema identifies which data are present. Some units, curve axes, signs, and the runtime order of operations still need verification. [Disc database source](#source-manifest)
- **Other local inputs.** The extracted play disc includes `Media/physics/surfaceTypes.xml`. The inspected `ACU_NSX_97.zip` has a `physics/maxdata.xml` member with wheelbase, front and rear track and ride height, wheelbase reference position, and bounding-box and collision-sphere geometry. The existing local XML copy matches the member’s length and CRC. Turn 10 describes custom Pirelli tire tests, along with its own suspension-kinematics work and shared ABS, traction-control, and stability-control logic across cars. The measured force surfaces and runtime equations were unavailable in the reviewed material. [Disc database source](#source-manifest), [Turn 10 physics documentary](https://www.youtube.com/watch?v=nDKDWae-7UU), [Developer Q&A](https://www.pistonheads.com/news/general-pistonheads/forza-4--your-questions-answered/24511)
- **Stored benchmarks.** `Data_Car` provides separate 0–60 mph, 0–100 mph, quarter-mile and top-speed fields and a `Sim*` group with additional braking-distance and steady lateral-g summaries. All 501 drivable rows have positive 0–60 mph times, quarter-mile times, simulated top speeds, 60–0 mph braking distances, and lateral-g readings at 60 and 120 mph. The `SimTimeTo100MPH` and `SimBrakeDistance100MPH` fields are positive for 497 cars. Both are zero for the four cars whose simulated top speeds are below 100 mph. The stock 2010 Audi TT RS (`AUD_TTRS_10`) supplies a concrete example of why field provenance matters. The nominal and simulation 0–60 values are 4.4 s and 3.983330 s. The nominal top speed is 177 mph, while raw `SimTopSpeed` of 81.277649 converts from m/s to 181.8 mph, matching the community transcription. Two other fields agree with the transcription after conversion. Raw 60–0 brake distance of 39.894531 converts from metres to 130.9 ft, and raw curb weight of 14.94 converts from 100 kg units to about 3,294 lb. The sheet labels its second lateral result at 100 mph while the database field says 120 mph, so that comparison remains unresolved. [Disc database source](#source-manifest), [ManteoMax FM4 car sheet](https://docs.google.com/spreadsheets/d/1f5ySif3pvtyDkJiDcVXlJ6gE9qemmxFcdjZ4jP-qaVc/edit)

## What a driving comparison can establish

- **Published live evidence is limited.** Microsoft's manual documents the in-game telemetry control. Microsoft Research analyzed data from more than 200,000 players and 24 million races, and the published paper reports assist use and player progression. It does not provide matched, timestamped steering and chassis traces for these cars. A contemporary reviewer measured about 6 s to 60 mph on a stock 2011 Tesla Roadster in FM4, with insufficient run conditions for a repeatable benchmark. The community sheet helps check how summaries were presented. [FM4 manual](https://download.microsoft.com/download/F/9/9/F99AB8F0-5191-4EDD-B312-7A9B9E4784FA/Forza4_MNL_EN-US.pdf), [Microsoft Research paper](https://www.microsoft.com/en-us/research/wp-content/uploads/2016/02/debeauvais-fdg-2014.pdf), [Contemporary Tesla Roadster test](https://www.greencarreports.com/news/1067908_want-to-race-an-electric-car-or-hybrid-now-you-can-with-forza-motorsport-4), [ManteoMax FM4 car sheet](https://docs.google.com/spreadsheets/d/1f5ySif3pvtyDkJiDcVXlJ6gE9qemmxFcdjZ4jP-qaVc/edit)
- **Capture routes.** The retail telemetry display can be recorded from the Xbox 360. A third-party Windows port documents SimHub-compatible UDP output. Its measurements and the availability and calibration of individual channels would need checking against the retail Xbox build before using them as reference data. [FM4 manual](https://download.microsoft.com/download/F/9/9/F99AB8F0-5191-4EDD-B312-7A9B9E4784FA/Forza4_MNL_EN-US.pdf), [HL360 FM4 release notes](https://github.com/0herculabs/hl360-forza4/releases)
- **Use repeatable maneuvers to measure handling.** Record the FM4 build, exact car and stock tune, assists and steering mode, test surface, initial tire state, and maneuver inputs. Compare traces for straight-line launch and shifts, braking from fixed speed, steady cornering at two speeds, a steering step with and without braking, and throttle application while cornering. Report time, distance, speed, wheel slip, lateral acceleration, and yaw response where both games expose the channel. Repeat the runs and choose tolerances based on capture resolution and repeatability. A car that matches launch and skidpad summaries can still differ in turn-in, breakaway, and recovery. Use “matches the measured maneuvers within the stated tolerances” as the result of a completed comparison. Driving equivalence remains unverified until those captures exist.

## Source manifest

- User-supplied play/install images `games/forza-4/raw/fm4-disc-1.iso` and `fm4-disc-2.iso` under the local `carmodels` checkout. Both have the Xbox media signature at their game-partition descriptors and are 8,738,846,720 bytes each. The Disc 1 database at byte offset `0x7d80a800`, `Media/physics/surfaceTypes.xml`, and `Media/cars/ACU_NSX_97.zip` are byte-identical to their existing local extractions. The NSX XML was inspected at `.scratch/fm4/sample/physics/maxdata.xml` (4,720 bytes, ZIP CRC-32 `495a8e06`). The install-disc directory `content/0000000000000000/4d530910/00000002/` contains four PIRS packages, which were outside the database query. The queried extraction at `games/forza-4/cars/disc1/Media/db/gamedb.slt` is 6,515,712 bytes with SHA-256 `54cf3f4557b5ba613ac12b179d9f11832c6db1c26ea2ada83f5cea5502938619`.
- Turn 10 documentary and Microsoft manual for the tire-model collaboration and telemetry control. [Turn 10 documentary](https://www.youtube.com/watch?v=nDKDWae-7UU), [Microsoft manual](https://download.microsoft.com/download/F/9/9/F99AB8F0-5191-4EDD-B312-7A9B9E4784FA/Forza4_MNL_EN-US.pdf)
- Microsoft Research for the scope of its telemetry study, ManteoMax for displayed car summary cross-checks, and Green Car Reports for a firsthand road-test observation inside FM4. [Microsoft Research paper](https://www.microsoft.com/en-us/research/wp-content/uploads/2016/02/debeauvais-fdg-2014.pdf), [ManteoMax FM4 car sheet](https://docs.google.com/spreadsheets/d/1f5ySif3pvtyDkJiDcVXlJ6gE9qemmxFcdjZ4jP-qaVc/edit), [Green Car Reports FM4 test](https://www.greencarreports.com/news/1067908_want-to-race-an-electric-car-or-hybrid-now-you-can-with-forza-motorsport-4)
- Turn 10 developer Q&A for suspension and assist behavior, and the third-party port release notes for an untested capture option. [Developer Q&A](https://www.pistonheads.com/news/general-pistonheads/forza-4--your-questions-answered/24511), [HL360 FM4 release notes](https://github.com/0herculabs/hl360-forza4/releases)

## Running the local garage

The optional pack adds 523 selectable models to the original 1,262. There are 500 distinct stock cars and 23 Autovista alternatives that share their base car's setup. The importer excludes the NULL CAR placeholder and the two display-only vehicles, the Bentley 8 Litre and Warthog. The [importer](../tools/carmodels/import_forza.py) checks both ISO hashes against the supplied preview manifest, reads the database and physics settings directly from Disc 1, and checks the GLB digest, media code and native identity before conversion. The source images, model files, database, calibrated JSON and individual target values stay local.

Use the existing Frankenrace build environment, Python 3.11 or later with the car exporter dependencies, and the carmodels checkout containing both raw images, its XDVDFS reader and the corresponding `dealership/public/forza-4` previews. Allow about 32 GiB for converted models in addition to the existing tracks and cars. From the Frankenrace repository root, run the following once to build and calibrate the pack. Reimporting replaces local tuning. Add `--reuse-models` to the import when only refreshing physics for the same set of converted meshes.

```sh
python3 tools/carmodels/import_forza.py ../carmodels
cargo build --release -p frankenrace-sim --example forza_compare --example forza_trace
python3 tools/carmodels/calibrate_forza.py
target/release/examples/forza_compare > /tmp/fm4-results.csv
cargo run --release -p frankenrace-render3d --example check_forza_models
cargo run --release --bin frankenrace
```

Press **Tab** and search the garage for **FM4** or **FM4 NSX**. The [catalog](../crates/frankenrace-sim/src/car_catalog.rs) loads the pack once per process. To switch back, point `FRANKENRACE_ASSETS3D_DIR` at the original asset directory without the pack and restart. A missing manifest, invalid profile or missing model file disables the pack. Use the [native decoder check](../crates/frankenrace-render3d/examples/check_forza_models.rs) to check the files themselves. It loaded all 523 models, checked finite vertices and UVs, node and index ranges, hub and caliper alignment, and compared wheelbases. Switching to the same authored hub positions as the previews reduced the worst discrepancy from 80 mm to 2.3 mm. Headless Metal captures showed the NSX on track and a Ferrari 458 Autovista model. Some rear lamp materials appear unusually dark. No complete visual equivalence review was performed.

## What drives the car

The [stock profile](../tools/carmodels/import_forza.py) supplies dimensions, mass, front weight fraction, driven wheels, gearing, stock torque curve shape, springs, damping, axle geometry, tire dimensions, brake scaling, and aerodynamic inputs. The importer blends hybrid torque before normalizing to the stock peak. The [wheel solver](../crates/frankenrace-sim/src/driveline.rs) uses [disc friction curves](../crates/frankenrace-sim/src/forza.rs) interpolated over slip and load, with temperature, wear and camber corrections. With the pack enabled, other four-wheel cars use a compound family selected by grip and retain their own powertrain and geometry. Motorcycles retain their original handling. The disc setting of 359 Hz limits the maximum substep duration to 1/359 s. A 120 Hz update therefore uses three substeps, effectively 360 Hz.

Frankenrace still executes its own chassis, combined-slip, heat, collision, assist, and surface logic. The projection of simultaneous slip, pressure effects, drivetrain losses, aero reference speed, suspension conversions and differential scaling remain sources of uncertainty. The [manual input path](../crates/frankenrace-sim/src/weekend.rs) uses the car's filtered angle and a speed-dependent curvature estimate for keyboard and gamepad. Wheel inputs retain the mechanical range. The stock NSX input test exercises 29° and 42° at rest. The underlying retail equations and steering response over time remain unverified.

## Measured performance

The [comparison](../crates/frankenrace-sim/examples/forza_compare.rs) runs the actual dynamics on level dry pavement at 120 Hz. It measures interpolated standing-start crossings without rollout, peak speed over at most 180 seconds, and full braking from initialized rolling conditions to below 0.1 m/s. The cornering proxy measures the best half-second block during a steering ramp within 3.5% of the requested speed. Rolling starts allow the 120 mph test even for cars unable to accelerate to that speed. The exact retail test protocol is unknown.

The [six-pass calibration](../tools/carmodels/calibrate_forza.py) adjusts drive efficiency, drag, clutch engagement and grip multipliers within bounds. Only five metrics enter the per-car loss. The other four were monitored during development, so they are useful cross-checks with no claim of blind validation. The runtime does not look up benchmark outcomes. Here, before means the current importer before fitting. All errors are absolute percentages relative to the positive disc simulation fields.

| Metric | Comparisons | Used in fit | Median before | Median after | 90th percentile after |
|---|---:|:---:|---:|---:|---:|
| 0–60 mph | 500 | Yes | 4.36% | 0.11% | 4.19% |
| 0–100 mph | 496 | No | 3.35% | 1.52% | 4.24% |
| Quarter-mile time | 500 | No | 1.49% | 0.74% | 2.04% |
| Quarter-mile speed | 500 | Yes | 1.51% | 0.04% | 0.69% |
| 60–0 mph distance | 500 | Yes | 2.37% | <0.01% | 0.04% |
| 100–0 mph distance | 496 | No | 2.85% | 1.67% | 5.93% |
| Peak speed | 500 | Yes | 1.65% | 0.01% | 3.56% |
| Lateral g at 60 mph | 500 | Yes | 2.50% | 0.01% | 0.13% |
| Lateral g at 120 mph | 500 | No | 3.23% | 2.26% | 4.05% |

All 4,492 eligible comparisons produced measurements. Four cars have zero 100 mph references, excluding eight comparisons. There were 34 errors over 10%. For example, the 2009 Mercedes ML 63 AMG stopped from 60 mph in 52.39 m against 94.32 m stored on disc. The 1992 Bugatti EB110 SS reached 60 mph in 3.49 s against 3.03 s. Exact parity fails even on the summaries.

## Replaying a reference run

Run `target/release/examples/forza_trace capture.json > errors.csv` with one fixed-rate JSON record per run, beginning at rest on level dry tarmac. Use normalized controls at the dynamics input, after any device filtering, and end-of-interval observations in SI units. A minimal synthetic format example follows.

```json
{
  "car": "forza-4/acu_nsx_97",
  "source": "synthetic stationary example",
  "hz": 60,
  "samples": [
    {"throttle": 0, "brake": 0, "steer": 0, "speed_mps": 0, "yaw_rad_s": 0, "lateral_mps2": 0}
  ]
}
```

The [replay tool](../crates/frankenrace-sim/examples/forza_trace.rs) reports signed residuals, RMS and peak absolute errors. A 550-sample synthetic NSX launch, turn and stop round-tripped within floating-point precision. Injecting a uniform 1 m/s speed offset yielded 1 m/s RMS error. This verifies the measuring tool. No equivalent synchronized retail capture was available for this comparison.
