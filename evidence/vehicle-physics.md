# Vehicle physics and verification

Frankenrace advances every garage vehicle using its selected dimensions, mass and drivetrain. Evidence varies by vehicle and field. The garage identifies the profile, and the catalog audit exposes its inputs and source links. The simulation still has measurable errors against instrumented cars.

## Look up a vehicle

```sh
python3 scripts/audit-vehicle-specs.py
python3 scripts/audit-vehicle-specs.py --car midnight-club-3-remix/mc3_vp_350z_04
```

The garage contains 1,262 entries from five games. The stock donor layer includes 730 Gran Turismo 4, 178 Gran Turismo, 94 Midnight Club 3 and 35 Ford Racing 2 entries. A further 161 Gran Turismo entries have a wheelbase calculated from their own front and rear wheel centers in the original day and night graphics. Their underlying drivetrain and mass still start from class estimates. The 64 Midnight Club Los Angeles entries start from class and mesh data. Twelve without a published wheelbase use the axle positions in the corresponding vehicle’s source-pinned model. Across 48 other four-wheel entries with a published comparison, the median absolute wheelbase difference was 10.9 mm and the largest was 220.3 mm. The four DUB variants have distinct native body and configuration files, even where their wheelbase matches another model. Published records can supply individual fields on top of either base. Run the audit for current field counts, or pass `--list` to see the layers for every ID. [Published configurations and primary references](../assets/vehicle_specs.json)

Model year, trim, transmission, market and mass definition can change the answer. The 2004 350Z asset uses the US Track six-speed as a representative configuration. The 2007 Vantage Roadster has a 1.865 m body and spans 2.025 m across the mirrors. Contact uses the body width and artwork uses the visible width. Mazda’s reported 845 kg for the No. 55 787B is the 1991 Le Mans regulatory minimum. Fuel, driver and race setup affect its operating mass. Its R26B torque curve uses approximate readings from Mazda’s engine paper and its aero coefficients reproduce the designer’s scale-model test at an assumed air density. The RX-7 A spec LM Edition uses a Gran Turismo specification. A corresponding physical test vehicle has yet to be identified. [Nissan instrumented test](https://www.motortrend.com/reviews/2004-honda-s2000-vs-mazda-rx-8-vs-nissan-350z-compact-sport-coupe-comparison) · [Aston Martin brochure](https://xr793.com/wp-content/uploads/2022/01/2007-Aston-Martin-Vantage-Roadster.pdf#page=30) · [Mazda Le Mans history](https://www.mazda.com.au/mazda-news/mazda-787b-35-years-le-mans-win/) · [Mazda R26B engine paper](https://doi.org/10.4271/920309)

The GT1 wheelbase extraction uses the mean longitudinal position of each axle’s matching wheel anchors. In the 178 stock cars with a separate specification, the mean absolute difference between rendered and specified wheelbase is 10.9 mm and the largest is 213.6 mm.

For 57 Midnight Club 3 entries without a published wheelbase, the simulation uses the axle midpoints from each vehicle’s original model alongside its donor handling. Across 21 four-wheel entries with a published control, the median absolute difference was 52 mm. The 1966 DeVille’s front wheel centers differ longitudinally by 10.4 mm, so its nominal axle position remains unresolved. The original models also identify 15 motorcycles in this game, including all three custom choppers.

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

### Experiments with wheel rotation and suspension

An isolated wheel-rotation model evaluated before the final Ford gearing update coupled axle torque and tire slip using stock GT4 wheel inertias and a generic dry-tarmac tire curve. For both 2005 Ford GT assets the final 66-ft mean improved from 131.53 to 126.16 mph against a published 123 mph. With idealized ABS the 0–60 mph launch worsened from 4.23 to 4.75 s against 3.60 s. Disabling ABS gave a 173.91 ft stop against 173 ft, with the rear axle locked for 271 of 343 sampled braking frames above 5 m/s. The production car has four-wheel ABS. The Mazda 787B prototype’s 200-ft skidpad result also changed from 1.438 to 0.969 g when the internal step halved from 1/240 to 1/480 s. These results kept the prototype out of the production solver. [Ford owner guide](https://www.fordservicecontent.com/Ford_Content/Catalog/owner_information/2005-Ford-GT-Owners-Manual-version-1_om_EN-US_05_2004.pdf#page=104) · [Ford GT instrumented test](https://www.caranddriver.com/reviews/comparison-test/a15385739/aston-martin-db9-vs-ferrari-f430-ford-gt-lamborghini-gallardo-m-b-sl65-amg-porsche-911-turbo-s-cabriolet-comparison-tests/)

For 727 conventional GT4 wheel layouts the stock data also includes per-wheel spring rates and rotating wheel inertias in SI units. The BMW M3 GTR ALMS control reproduced the two original-game spring coefficients of 99,224.96 N/m and the two effective wheel inertias of 3.85 and 4.55 kg·m². A four-contact suspension experiment using those rates and reconstructed nonlinear dampers satisfied static force and moment balance. With unknown real roll inertia varied between half and twice the assumed value, the predicted roll frequency spanned 3.31–6.61 Hz. Identifying real transient behavior requires measurements of sprung mass, inertia, suspension geometry, anti-roll bars, tires and wheel inputs. [Data extractor](../tools/carmodels/extract_gt_stock.py)

### Production grip cross-checks

An isolated run of the combined-grip solver used the current vehicle profiles and full-throttle shift behavior. The trial coefficients fit Car and Driver’s 70–0 mph stops and 300-ft skidpads. The primary comparisons agreed at 120 and 240 Hz. The coefficients scale the solver’s available grip and do not measure tire force curves. The simulated quarter-mile trap averages the final 66 ft. The period articles leave their trap timing windows unspecified. [Benchmark protocol](vehicle-benchmark-references.md)

**2003 Dodge Viper SRT-10.** The trial fit used longitudinal and lateral coefficients of 1.042 and 1.050. It shortened the 70–0 mph stop to 153.00 ft and raised 300-ft roadholding to 1.002 g, against 153 ft and 1.00 g. Both publications documented factory-size Michelin Pilot Sport run-flats. Against AutoWeek’s results, the simulated 60–0 mph stop improved from 117.40 to 112.76 ft against 109 ft, and 0–60 mph improved from 4.842 to 4.675 s against 4.42 s. The 200-ft skidpad moved from 0.958 to 0.996 g against 0.97 g, and the quarter moved from 12.520 s at 123.77 mph to 12.398 s at 124.10 mph against 12.48 s at 116.9 mph. Road & Track’s 100–0 mph result of 290 ft also favored the shorter simulated stop of 308.27 ft over 320.72 ft. The braking improvement did not carry across all held-out results, and the lateral fit varied with skidpad speed increments. The existing estimates were retained. [Car and Driver](https://www.caranddriver.com/reviews/a15136532/dodge-viper-srt-10-road-test/) · [AutoWeek](https://www.autoweek.com/news/a2098471/2003-dodge-viper-srt-10-once-bitten-no-one-wants-antidote-vipers-venom/) · [Road & Track](https://www.derekspratt.com/PDFs/Automotive/Other/Road%20%26%20Track%20-%200-100-0%20Comparo%20-%20August%202003.pdf#page=4)

**2007 Chevrolet Corvette Z06.** The trial fit used longitudinal and lateral coefficients of 1.0395 and 1.035. It reached 153.01 ft and 0.984 g against Car and Driver’s 153 ft and 0.99 g. Against MotorTrend’s separate 2007 test, simulated 0–60 mph moved from 4.652 to 4.437 s against 3.70 s. Quarter-mile elapsed time improved from 12.432 to 12.225 s against 11.80 s, but the trap rose from 126.95 to 127.70 mph against 121.6 mph. MotorTrend’s exact-year row omits braking and skidpad results, and Road & Track’s January 2007 test data leave the test car’s model year unconfirmed. Against Road & Track’s 113-ft stop and 0.96 g on the 200-ft pad, the fit shortened the simulated stop from 117.19 to 112.84 ft and moved roadholding farther from the reference, from 0.968 to 0.996 g. The existing estimates were retained pending an independent stop and skidpad comparison for the exact configuration. [Car and Driver](https://www.caranddriver.com/reviews/comparison-test/a15389157/2007-chevrolet-corvette-z06-vs-2007-lotus-exige-s-2007-porsche-911-gt3-comparison-tests/) · [MotorTrend](https://www.motortrend.com/features/chevrolet-corvette-performance-history) · [Road & Track](https://www.roadandtrack.com/new-cars/car-comparison-tests/reviews/a20269/evil-twins-2009-chevrolet-corvette-z06-vs-zr1/)
