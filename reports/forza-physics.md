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

The [stock profile](../tools/carmodels/import_forza.py) supplies dimensions, mass, front weight fraction, driven wheels, gearing, stock torque curve shape, springs, damping, axle geometry, tire dimensions, brake scaling, and aerodynamic inputs. The importer blends hybrid torque before normalizing to the stock peak. For 72 of the 74 AWD profiles, the selected differential has a nonzero center coupling. The solver transfers torque toward the slower axle according to the stock capacity, input reference and relative-speed limit. The coupling law is an approximation. The remaining two profiles retain their fixed stock splits.

The stock torque maps continue past nominal redline. At the nominal shift speed, top gear falls more than 5% short of the stored peak speed for 42 cars. In final gear, the engine now follows the stock torque curve to its zero endpoint with an estimated quadratic power reduction above redline. The lower gears continue shifting at their regular limits.

The [wheel solver](../crates/frankenrace-sim/src/driveline.rs) uses [disc friction curves](../crates/frankenrace-sim/src/forza.rs) interpolated over slip and load, with temperature, wear and camber corrections. With the pack enabled, other four-wheel cars use a compound family selected by grip and retain their own powertrain and geometry. Motorcycles retain their original handling. The disc setting of 359 Hz limits the maximum substep duration to 1/359 s. A 120 Hz update therefore uses three substeps, effectively 360 Hz.

The [race wake model](../crates/frankenrace-sim/src/forza/aero.rs) reads separate front and rear downforce changes for both cars, a drag reduction, speed-dependent wake dimensions and an independent high-speed drag ramp from `Media/physics/PhysicsSettings.ini`. It interpolates between the authored endpoints, assumes the force inputs refer to 50 mph and takes the strongest aligned wake. The interpolation, fade at close range, heading and elevation checks and choice of a single wake are estimates. Earlier packs without this section keep the original drag-only slipstream until reimported.

In a paired race test at 50 m/s, the Acura ARX-01b carried 1,811 N at the front and 2,942 N at the rear in clean air. With another ARX-01b six metres ahead, these dropped to 893 N and 1,848 N. With the other car six metres behind, the loads were 1,793 N and 2,795 N. These are simulated loads. The disc provides no matching race trace. The high-speed drag ramp changed the solo fit only for the SSC Ultimate Aero. Its top speed error increased from 0.61% to 0.69%.

Frankenrace still executes its own chassis, combined-slip, heat, collision, assist, and surface logic. The projection of simultaneous slip, pressure effects, drivetrain losses, aero reference speed, suspension conversions and differential scaling remain sources of uncertainty. The [manual input path](../crates/frankenrace-sim/src/weekend.rs) uses the car's filtered angle and a speed-dependent curvature estimate for keyboard and gamepad. Wheel inputs retain the mechanical range. The stock NSX input test exercises 29° and 42° at rest. The underlying retail equations and steering response over time remain unverified.

## Measured performance

The [comparison](../crates/frankenrace-sim/examples/forza_compare.rs) runs the actual dynamics on level dry pavement at 120 Hz. It measures interpolated standing-start crossings without rollout, peak speed over at most 180 seconds, and full braking from initialized rolling conditions to below 0.1 m/s. The cornering proxy measures the best sliding half-second window during a steering ramp within 3.5% of the requested speed. Rolling starts allow the 120 mph test even for cars unable to accelerate to that speed. The exact retail test protocol is unknown.

The [offline calibration](../tools/carmodels/calibrate_forza.py) adjusts drive efficiency, drag, clutch engagement and grip multipliers within bounds. After six passes the next four allow a separate first-gear efficiency for launches that reach full clutch engagement. This preserves the stock gears and torque map and bounds the first-gear efficiency at 98%. The runtime does not look up target performance. Quarter-mile time, 0–100 mph time and lateral g at 120 mph are excluded from the per-car loss, though they were monitored during development. These are cross-checks, with no claim of blind validation.

The braking fit uses both measured stopping distances where available. It adjusts the high-speed coefficient from the difference between the two distances. The solver blends the two coefficients continuously between 15 and 35 m/s, regardless of starting speed. Both the blend and the coefficients are estimates. To test with the 100 mph result held out, add `--single-brake` to the calibration command after a fresh import. With one coefficient the 100 mph stopping-distance median absolute error was 1.63% and the 90th percentile was 5.86%. The two-coefficient fit should be assessed separately since it directly uses these observations.

Here, before means the current importer before fitting. All errors are absolute percentages relative to the positive disc simulation fields. Peak speed and lateral g are proxies under the conditions above.

| Metric | Comparisons | Used in fit | Median before | Median after | 90th percentile after |
|---|---:|:---:|---:|---:|---:|
| 0–60 mph | 500 | Yes | 4.31% | 0.02% | 0.43% |
| 0–100 mph | 496 | No | 3.33% | 1.51% | 4.40% |
| Quarter-mile time | 500 | No | 1.48% | 0.50% | 1.63% |
| Quarter-mile speed | 500 | Yes | 1.51% | 0.01% | 0.29% |
| 60–0 mph distance | 500 | Yes | 2.37% | <0.01% | 0.03% |
| 100–0 mph distance | 496 | Yes | 2.85% | <0.01% | 0.34% |
| Peak speed | 500 | Yes | 1.54% | <0.01% | 0.12% |
| Lateral g at 60 mph | 500 | Yes | 2.69% | <0.01% | 0.01% |
| Lateral g at 120 mph | 500 | No | 3.17% | 1.86% | 3.43% |

All 4,492 eligible comparisons produced measurements. Four cars have zero 100 mph references, excluding eight comparisons. Of the measurements, 3,553 were within 1% and 4,429 within 5%. Three exceeded 10% error, all on the 0–100 mph cross-check.

| Car | Disc time | Measured time | Signed error |
|---|---:|---:|---:|
| 2011 Ford Ka | 77.70 s | 89.18 s | +14.77% |
| 2011 Vauxhall Agila | 48.92 s | 55.92 s | +14.33% |
| 1998 TVR Cerbera | 7.50 s | 6.73 s | −10.23% |

To test sensitivity, I repeated the three 0–100 mph runs with drag area decreased and increased by 0.5%, leaving all other values fixed. The Ka took 86.29–92.63 s and the Agila took 55.33–56.55 s. Their target top speeds are only 100.69 and 103.29 mph. The Cerbera shifted by less than 0.001 s in either direction. None of those perturbations explains the full discrepancy. The installed pack retains the fleet calibration, without car-specific overrides.

The initial six-pass implementation at commit `448aa7a` had 34 errors above 10%. Both the measurement and the fit changed during the second pass. In particular, the earlier lateral test discarded the final incomplete block before breakaway. The sliding window includes that portion if there is a full half-second of qualifying samples. On the Ferrari FXX the 120 mph proxy increased from 1.076 g to 1.279 g against 1.380 g on disc. This difference partly reflects the improved measurement. The Mercedes ML 63 AMG now stops from 60 mph in 94.32 m versus 52.39 m previously, directly fitted to the disc target of 94.32 m. Exact parity remains unverified.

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
