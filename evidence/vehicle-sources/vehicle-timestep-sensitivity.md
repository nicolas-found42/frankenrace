# Fleet timestep sensitivity

All 1,262 vehicles were benchmarked at 120 and 240 Hz with the same release binary and copied inputs. A second invocation at each rate reproduced its entire JSON byte for byte. All endpoint availability decisions agreed. The largest discrepancy was the Mazda 787B’s 200-ft skidpad, where the original controller selected different speed targets. Pinning the controller and lap qualification to 120 Hz preserved every default-rate output and brought every paired skidpad result within floating-point roundoff across those two caller rates. In the isolated comparison, which retained the original help text, the entire 120 Hz result was byte-identical before and after the sampling change.

This is a numerical sensitivity test of specific simulated outputs. The production chassis integrator already subdivides steps above 1/240 s, so the original 120 and 240 Hz callers both integrate the chassis at 240 Hz. They differ in how often they apply feedback, sample, interpolate events, and check acceptance. Separate 480 and 960 Hz cases below refine the actual chassis step as well. The study establishes neither an asymptotic error bound nor physical agreement across the fleet. [NASA Glenn temporal verification](https://www.grc.nasa.gov/www/wind/valid/tutorial/tempconv.html) · [NASA Glenn validation assessment](https://www.grc.nasa.gov/www/wind/valid/tutorial/valassess.html) · [Production stepping](../../crates/frankenrace-sim/src/dynamics.rs) · [Benchmark protocol](../../crates/frankenrace-sim/examples/vehicle_test.rs)

The table records the controller experiment's fixed input snapshot. A later repeat with the recovered GT4 CVTs and the Eclipse manual resolved 1,256 rather than 1,253 launches to 60 mph and 1,260 stable terminal speeds. In that repeat both rates reproduced their own outputs byte for byte, every endpoint's availability agreed, and the selected skidpad targets agreed on every vehicle. The retained [fleet export](../vehicle-performance.csv) uses the catalog's stock configuration.

| Metric | Paired IDs | Neither resolved | p95 absolute difference | p99 absolute difference | Largest absolute difference |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0–60 mph | 1,253 | 9 | 0.0000020 s | 0.0000040 s | 0.001441 s |
| 0–100 km/h | 1,253 | 9 | 0.0000022 s | 0.0000044 s | 0.0000158 s |
| 0–100 mph | 1,227 | 35 | 0.0000010 s | 0.0000020 s | 0.0000071 s |
| Quarter-mile elapsed | 1,260 | 2 | 0.00000041 s | 0.00000051 s | 0.00000065 s |
| Final 66-ft average | 1,260 | 2 | 0.000139 mph | 0.000197 mph | 0.000273 mph |
| 60–0 mph | 1,253 | 9 | 0.000266 ft | 0.000279 ft | 0.01522 ft |
| 70–0 mph | 1,248 | 14 | 0.000265 ft | 0.000278 ft | 0.00261 ft |
| 100–0 mph | 1,227 | 35 | 0.000262 ft | 0.000274 ft | 0.000416 ft |
| 200-ft skidpad, original | 1,260 | 2 | 0.000325 g | 0.001107 g | 0.444133 g |
| 200-ft skidpad, fixed controller | 1,260 | 2 | 4.88 × 10⁻¹⁵ g | 2.45 × 10⁻¹⁴ g | 3.63 × 10⁻¹³ g |
| 300-ft skidpad, fixed controller | 13 | 0 | 3.33 × 10⁻¹⁵ g | 3.33 × 10⁻¹⁵ g | 3.33 × 10⁻¹⁵ g |
| Settled terminal speed | 1,259 | 3 | 0.0000212 mph | 0.0000356 mph | 0.031008 mph |

The analyzer checks ID order, metric units, finite values and fixed run inputs. It keeps nulls distinct and uses nearest-rank percentiles on paired results. Across both callers, the Mazda RX-8 2006 MCLA and two Ford Racing 2 ’49 coupes reached the 180 s horizon without qualifying. No terminal-window gear range changed. The Honda Life Step Van `gt4_hond0063` gave the terminal outlier because the first qualifying window moved from 40 to 50 s. Its peak was 63.905316 mph at both rates, and the benchmark means were 63.874309 and 63.905316 mph. For the 2006 MCLA Ford GT, both traces have identical stored speeds at 4.166667 and 4.175 s. The 240 Hz trace adds 26.841093 m/s at 4.170833 s just before the first-to-second shift, which explains the 1.441 ms change in the interpolated 60-mph crossing. Its independent stop then starts from a different sampled dynamic state. The cross-rate outliers examined did not establish a separate chassis integration defect. [Comparison tool](../../scripts/compare-vehicle-timesteps.py)

## Mazda 787B controller and initial conditions

At 120 and 240 Hz the original benchmark both qualified 17.25 m/s and failed 17.50 m/s, but carried distinct last-successful laps forward as the later trials’ seeds. At 21.00 m/s the 120-Hz case never maintained the radius and speed criteria long enough to accumulate any qualifying orbit. The original 240-Hz case recovered its first later qualifying orbit at 19.50 m/s and chained successes through 21.00 m/s. The warm-state selection explains the 0.444 g difference with the same underlying chassis step. Fixed feedback eliminated all six changes in highest qualifying 200-ft speed across the full 120/240 fleet. At 480 and 960 Hz the chassis step itself changes, which still can move a trial between outcomes. On the eight additional straight-line controls, the largest 480-to-960 Hz differences were 0.00140 s to 60 mph, 0.00328 s to 100 mph, 0.05470 ft from 70 mph, and 0.00093 mph for the reported terminal speed.

| Mazda 200-ft protocol | 120 Hz target / result | 240 Hz target / result | 480 Hz target / result | 960 Hz target / result |
| --- | ---: | ---: | ---: | ---: |
| Original cadence and chained starts | 17.25 m/s / 1.00968 g | 21.00 m/s / 1.45381 g | 17.25 m/s / 1.00519 g | 17.25 m/s / 1.00439 g |
| Fixed 120-Hz cadence and chained starts | 17.25 m/s / 1.00968 g | 17.25 m/s / 1.00968 g | 21.00 m/s / 1.45396 g | 20.75 m/s / 1.43447 g |
| Fixed cadence and independent starts, diagnostic | 20.75 m/s / 1.43052 g | 20.75 m/s / 1.43052 g | 20.75 m/s / 1.42951 g | 20.75 m/s / 1.42908 g |

The benchmark exposes the independent-start diagnostic as `--skidpad-start tangent`. Each candidate starts at the circle entrance, with velocity and heading tangent to the circle, initial speed equal to the target, and signed yaw rate equal to speed divided by radius. Each trial resets the powertrain and controller seed. The radius and speed bands, warmup, lap length, speed grid, stock rolling inputs and scoring remain common. JSON records the run’s `skidpad_start` and each winning lap’s `initial_state`, including position, speed, heading, yaw rate, road-wheel angle and both controller integrals. In a CSV trace, each trial’s time-zero row records its starting motion. The exporter reserves canonical results for the default `chained` procedure.

```sh
cargo run --release -p frankenrace-sim --example vehicle_test -- \
  --car gran-turismo-4/gt4_mazd0013 --car gran-turismo-4/gt4_ford0006 \
  --skidpad-start tangent
```

The live CLI reproduced the Mazda’s **20.75 m/s and 1.43052 g** at both 120 and 240 Hz. The same runs returned **0.93870 g** for the Ford GT’s bidirectional 300-ft result against the published **0.94 g**. A controlled tangent seed shows which orbits the model can sustain from that initial state. It does not reconstruct a driver's approach, tire preparation, or a physical car’s limit. The Mazda wind-tunnel measurements describe vertical and drag forces for one race setup. A matching Mazda lateral circle measurement remains unavailable. [Ford GT road test](https://www.caranddriver.com/reviews/comparison-test/a15385739/aston-martin-db9-vs-ferrari-f430-ford-gt-lamborghini-gallardo-m-b-sl65-amg-porsche-911-turbo-s-cabriolet-comparison-tests/) · [Mazda 787B designer’s aero account](https://porschecarshistory.com/wp-content/old/lib/magazines/RE/2018/RE2018-10.pdf#page=46)

### Held-out skidpad comparisons

Across **13 distinct instrumented observations** and **16 asset comparisons**, independent-start mean absolute error fell from **0.07074 to 0.04933 g**. The known Nissan 350Z 200-ft tire calibration target was excluded. Each observation is one published metric and configuration in one source. Errors from duplicate game assets sharing an observation were averaged before aggregating.

| Included observations | Count | Chained MAE | Independent MAE |
| --- | ---: | ---: | ---: |
| Exact-configuration references | 11 | 0.06614 g | 0.04970 g |
| 200-ft, including one adjacent-year comparison | 3 | 0.10706 g | 0.06001 g |
| 300-ft, including partial or representative matches | 10 | 0.05984 g | 0.04613 g |

At 300 ft, the GT4 Ford GT’s result changed from 0.95116 to 0.93870 g versus Car and Driver’s 0.94 g. The 2005 Mustang GT (0.96034 → 0.86766 g versus 0.87 g) and 2004 Pontiac GTO (0.96027 → 0.86759 g versus 0.88 g) also improved. The GT4 2000 SVT Mustang Cobra R worsened from 0.96034 to 0.89098 g against a measured 0.99 g. The related Ford Racing 2 Cobra R shifts slightly closer, 0.96051 → 0.96281 g against the same published result. Test preparation, tire model and temperature, inflation, approach and handling of brief limit excursions differ or lack matched details across the period sources. An additional start procedure can describe a second model outcome. These limited comparisons leave the legacy default in place. [Ford GT road test](https://www.caranddriver.com/reviews/comparison-test/a15385739/aston-martin-db9-vs-ferrari-f430-ford-gt-lamborghini-gallardo-m-b-sl65-amg-porsche-911-turbo-s-cabriolet-comparison-tests/) · [Mustang GT road test](https://www.caranddriver.com/reviews/a15132034/ford-mustang-gt-road-test/) · [Cobra R road test](https://www.caranddriver.com/reviews/comparison-test/a60703249/2001-chevrolet-corvette-zo6-vs-dodge-viper-gts-acr-vs-ford-svt-mustang-cobra-r-archive-test/) · [Pontiac GTO road test](https://www.caranddriver.com/reviews/a15134185/2004-pontiac-gto-road-test/) · [Vehicle test source and configuration table](../../crates/frankenrace-sim/examples/support/vehicle_test_references.rs)

## Running the comparison

Build from a single unchanged checkout or copied snapshot. The verifier accepts one sweep per rate and optional repeat files to verify byte-for-byte results. There is no universal pass threshold.

```sh
cargo build --locked --release -p frankenrace-sim --example vehicle_test
bench=target/release/examples/vehicle_test
"$bench" --all --top-speed --dt 0.008333333333333333 > fleet-120.json
"$bench" --all --top-speed --dt 0.004166666666666667 > fleet-240.json
"$bench" --all --top-speed --dt 0.008333333333333333 > fleet-120-repeat.json
"$bench" --all --top-speed --dt 0.004166666666666667 > fleet-240-repeat.json
python3 scripts/compare-vehicle-timesteps.py assets/cars/catalog.json fleet-120.json fleet-240.json \
  --coarse-repeat fleet-120-repeat.json --fine-repeat fleet-240-repeat.json
```

For the archived working-copy comparison, the base commit is `910da10deba7235518476fbec540835dc4e9fd3e`. The captured inputs include nine changed files spanning local vehicle profiles, catalog, benchmark references and simulator code. Raw runs used the same isolated copy of 2,448 tracked inputs and Rust 1.100.1, aarch64-apple-darwin. The pinned copy captures then-current local inputs on top of that commit. For exact reconstruction within the research workspace, archive the base commit’s `Cargo.toml Cargo.lock crates assets languages` to a temporary directory, apply `.afk/research/fleet-timestep/snapshot-inputs.diff` using `patch -p1` at that temporary checkout root, then build with a separate `--target-dir`. Repeat after applying `fixed-controller.diff`. The research workspace retains the manifest, optional `independent-seed.diff`, and the `skidpad-approach.py` control scorer. Restoration reproduced all 2,448 file hashes. The tracked verifier reads summary JSON files.

This command restores the pre-fix source within the research workspace. Run the four sweep commands above from the resulting scratch checkout. Apply the second patch and rebuild to obtain the post-fix comparison.

```sh
study="$PWD/.afk/research/fleet-timestep"
snapshot=$(mktemp -d)
git archive 910da10deba7235518476fbec540835dc4e9fd3e Cargo.toml Cargo.lock crates assets languages \
  | tar -x -C "$snapshot"
patch -d "$snapshot" -p1 < "$study/snapshot-inputs.diff"
(cd "$snapshot" && cargo build --locked --release -p frankenrace-sim --example vehicle_test)
# After preserving the pre-fix benchmark outputs:
patch -d "$snapshot" -p1 < "$study/fixed-controller.diff"
(cd "$snapshot" && cargo build --locked --release -p frankenrace-sim --example vehicle_test)
```

| Archived artifact | SHA-256 |
| --- | --- |
| Input file manifest | `8652dd9ae4cd48ed976f9257545f67c525785ebccb0cf141cb78e67e53f232ad` |
| Snapshot input patch | `6907175aabba8483f7cefe6dbad8d64206103ff8a2d75b4107f0b2095e77aff8` |
| Catalog | `5af372b15090fb2604dd3523a4a6c077a9347d101b2efab429002f50645a47c0` |
| Original release binary | `7beb4ae962b0371bbd40da3caa592c1053099bf3734db2d8359482e7b44b8582` |
| Original 120 Hz and repeat, fixed 120 Hz | `ce468ccd78101b539b51f0945d86fdc0698fea9c34dd4b5aff1306b763d8899a` |
| Original 240 Hz and repeat | `e274ceb89a556dc6eede927b13c9c4977382c8462f0ec31af14637a01303f232` |
| Fixed-controller snapshot patch | `3d6ed10785524aeebc95e54e5a89cd4329a8511b20e09d133fcf44db3fa1c833` |
| Fixed-controller 240 Hz | `385526403ce013495c7fd48021f079847ff37111a9b6fee09bd8c7a48baf84f4` |
| Independent-seed diagnostic patch | `67f6431d0cd933598c09017fa906ae880af150e05b8dc7c74f01864b68b9e971` |
