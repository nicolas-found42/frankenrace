# Stanford Corvette Grand Sport trace replay

The benchmark replays two seconds of an instrumented **1963 Chevrolet Corvette Grand Sport, chassis 004**, at Laguna Seca. It advances the production planar chassis with the recorded driver commands and compares the resulting vehicle motion with the recorded response. The replay uses a separate physical profile for chassis 004, independent of the Corvette assets in the game catalog.

## Reproduce the comparison

From the repository root, use the committed fixture without a network connection:

```sh
cargo run -q -p frankenrace-sim --example stanford_replay
```

To regenerate the fixture from Stanford and write per-sample measured and simulated values:

```sh
python3 scripts/prepare-stanford-replay.py /tmp/stanford-grandsport.json
cmp /tmp/stanford-grandsport.json evidence/fixtures/stanford-grandsport.json
cargo run -q -p frankenrace-sim --example stanford_replay -- \
  --input /tmp/stanford-grandsport.json --trace-csv /tmp/stanford-replay.csv
```

The [preparation script](../scripts/prepare-stanford-replay.py) verifies HTTP partial-response ranges, lengths, and SHA-256 digests for the original CSV header, the 660,248-byte source slice, and the car setup file. It validates continuity at the original 1 ms row spacing before selecting every tenth row. The committed [prepared fixture](fixtures/stanford-grandsport.json) contains 201 rows and has SHA-256 `d12dd08ce362a682992cdbf22070a81fbf94ea9512e8ec3baf1dbaf361f9994a`. Stanford reports 100 Hz for INS channels and 500 Hz for the controls. The 100 Hz replay uses an unfiltered decimation of the controls, held constant over each 10 ms interval.

## Source and segment

The input is session 02, outing 01 on 11 August 2013 at the Monterey Motorsports Reunion. The window runs from **1,245.500 through 1,247.500 s** in the source session. It was selected before running the model as the first 2 s window on a quarter-second boundary from 1,240.000 s satisfying these input and observation checks: speed at least 15 m/s, at least 30° of handwheel excursion within the measured steering table, brake below 1%, clutch below 8%, and consistent gear inferred as described below. The selected slice actually records no brake or clutch engagement at the original 1 ms row spacing. Forward speed spans 30.21–31.63 m/s, handwheel angle −86.2° to −15.8°, and indicated throttle 0.5–44.7%. It captures a sustained right turn with a steering transient. No test parameters were fit to the selected response. [Stanford archive record](https://purl.stanford.edu/tt103jr6546) · [Exact source session CSV](https://stacks.stanford.edu/file/druid:tt103jr6546/20130811_02_01_01_grandsport.csv) · [Channel dictionary](https://stacks.stanford.edu/file/druid:tt103jr6546/channels.txt) · [Instrumentation paper](https://doi.org/10.1080/00423114.2016.1249893)

## Configuration and replay

- **Measured setup.** Use 1,014 kg, 526 kg on the front axle, 2.49 m wheelbase, rear rolling circumference 2.01 m, gearbox ratios 2.43/1.61/1.23/1.00 and final drive 3.77. The setup CSV supplies the specific mass and axle measurements used here, while the paper gives a 975 kg summary value. Record the published 362 kW at 6,000 rpm. The measured track of 1.45 m front and rear accompanies the fixture, while the planar two-axle solver has no individual wheel tracks. [Setup and measured steering table](https://stacks.stanford.edu/file/druid:tt103jr6546/grandsport.csv) · [Authors' Table 2](https://ddl.stanford.edu/sites/g/files/sbiybj25996/files/media/file/kegelman_harbott_gerdes_2017_0.pdf#page=7) · [Revs Institute chassis 004](https://revsinstitute.org/vehicle/1963-chevrolet-corvette-grand-sport)
- **Steering and pedals.** Interpolate the measured left and right road-wheel angles at the logged handwheel angle and average them for the single-track front axle. Convert the resulting radians to the solver's normalized command using its 0.46 rad full-scale value. Initialize the actual road-wheel angle to the first recorded equivalent, then retain the production steering filter. Use the throttle linkage percentage as normalized throttle. Brake and clutch are force-sensitive engagement sensors and have no hydraulic calibration. Both reported pedal engagements are zero throughout the selected interval. [Measured road-wheel calibration](https://stacks.stanford.edu/file/druid:tt103jr6546/grandsport.csv) · [Instrumentation paper §2.1](https://ddl.stanford.edu/sites/g/files/sbiybj25996/files/media/file/kegelman_harbott_gerdes_2017_0.pdf)
- **Initial state and scoring.** Initialize pose, body-frame CG speed and yaw rate once from the first row. Estimate initial gear by choosing the measured ratio whose locked-wheel RPM is nearest the first tachometer reading. The same inference identifies third throughout the slice, and the automatic model reported no shift. Rotate WGS84 positions into the starting heading frame with positive lateral to the left. As a sign check, transforming measured CG velocities into north/west using measured yaw agrees with logged horizontal velocity components within 0.101 m/s over the prepared fixture. Advance from each row's controls and score against the following row. Heading and pose use one common starting reference. There is no in-run state correction or time alignment by output fit.
- **Unmeasured model inputs.** Length 4.4 m and width 1.8 m set the model's yaw inertia approximation. CG height 0.50 m, drag area 0.70 m², zero aero lift, rolling coefficient 0.013, tire friction coefficient 1.0, 0.90 drivetrain efficiency, and 0.25 s shift interruption are explicit assumptions. Torque at the published power point is derived as 576.1 N·m; the shape of the production fallback curve and the 6,600 rpm limit are estimates. The trace includes pitch and roll, but the simulation uses a flat uniform surface with unit grip, no draft, and no speed cap. Effective road grade/camber, tire compound/condition/temperature, aero, brake hydraulics, and measured yaw inertia are unavailable to this replay.

## Measured and simulated results

200 scored samples at 100 Hz. Bias is simulated minus measured. Position coordinates are local to the initial car heading. Signed residual percentiles use linear interpolation between sample ranks. The optional CSV includes each timestep’s observed value, simulation value, and signed residual.

| Channel | Measured range | Simulated range | RMSE | Bias | Residual P05 / P50 / P95 |
|---|---:|---:|---:|---:|---:|
| Forward speed (m/s) | 30.21 to 31.63 | 27.31 to 30.96 | 2.046 | −1.509 | −3.954 / −1.235 / +0.214 |
| Lateral speed (m/s) | 1.13 to 2.15 | 1.34 to 5.05 | 2.133 | +1.961 | +0.566 / +1.997 / +3.538 |
| Yaw rate (°/s) | −28.49 to −14.60 | −23.62 to −19.97 | 2.944 | −0.215 | −5.127 / −0.259 / +4.394 |
| Heading change (°) | −43.87 to −0.22 | −44.04 to −0.21 | 0.874 | −0.571 | −1.552 / −0.760 / +0.468 |
| Longitudinal acceleration (m/s²) | −4.54 to 4.02 | −1.18 to 0.54 | 1.779 | −0.768 | −3.258 / −0.839 / +2.220 |
| Lateral acceleration (m/s²) | −18.51 to −6.24 | −9.84 to −4.72 | 3.340 | +2.143 | −2.162 / +1.991 / +6.631 |
| Forward position (m) | 0.31 to 56.82 | 0.31 to 56.24 | 0.246 | −0.075 | −0.528 / +0.016 / +0.174 |
| Lateral position (m) | −18.23 to 0.11 | −14.24 to 0.14 | 1.576 | +1.122 | +0.013 / +0.681 / +3.459 |

Position error from the same initial state was **0.288 m at 0.5 s**, **0.678 m at 1 s**, **1.791 m at 1.5 s**, and **4.035 m at 2 s**, by which point the measured car had moved about 59.7 m. Heading change ended within 0.18° on this window while the model accumulated excess lateral body speed and lower forward speed. The lower simulated lateral-acceleration peak occurs in a setup with assumed tire friction and a flat track. The logged body acceleration is compared as published, without trying to infer gravity compensation from the pitch/roll channels. Track attitude, sensor reference offsets, input calibration, and unmeasured tire and powertrain parameters can all affect the residual. No acceptance bands were inferred from this single window. The additional same-turn pass below checks whether the residuals persist in another outing.

## Held-out pass on the same turn

A second pass uses **993.500–995.500 s from 11 August session 01, outing 01**, driven by the same participant. The original pass is from session 02. Before running the simulator on the other outing, I scanned the 7 MB byte range 300,000,000–306,999,999 for the first two-second window aligned to a quarter second with speed at least 15 m/s, handwheel excursion at least 30° within the calibrated range, neither pedal engaged, finite telemetry, usable GNSS mode and consistent inferred gear. Both windows independently imply third gear. Neither model replay shifted, and the holdout did not inform any physical parameters or controller settings. [Stanford session index](https://stacks.stanford.edu/file/druid:tt103jr6546/README.txt) · [Session 01 CSV](https://stacks.stanford.edu/file/druid:tt103jr6546/20130811_01_01_01_grandsport.csv)

The measured start and end points are 1.54 m and 0.44 m apart, respectively, when corresponding endpoints are compared in the same WGS84 local tangent plane. Projecting the 199 holdout samples inside the original path’s endpoint stations onto its measured position polyline gives **0.641 m RMS and 0.930 m maximum point-to-path separation** across 59.77 m of common station. This is a two-pass comparison without trajectory warping or separate translation. The authors’ broader track-centreline analysis covers 26 and 30 retained laps from the two participants and shows that observed path variation depends on both location and driver. The local two-pass separation is descriptive and supplies no statistical confidence interval or simulator tolerance. [Authors’ path dispersion method and results, §§3–4](https://doi.org/10.1080/00423114.2016.1249893)

Run the [second fixture](fixtures/stanford-grandsport-same-turn-holdout.json) with the same executable, and optionally regenerate it:

```sh
cargo run -q -p frankenrace-sim --example stanford_replay --   --input evidence/fixtures/stanford-grandsport-same-turn-holdout.json
python3 scripts/prepare-stanford-replay.py /tmp/stanford-holdout.json --window same-turn-holdout
cmp /tmp/stanford-holdout.json evidence/fixtures/stanford-grandsport-same-turn-holdout.json
```

Regeneration uses the 4,096-byte header, 658,787 source bytes at offsets 303,224,691–303,883,477 inclusive, and the common setup CSV. Prepared fixture SHA-256 is `b58035daa5367792a6389a605c215ca210b615bbee34cc2db6df9a9c7588ad98`. Each run scores 200 rows at 100 Hz after initializing only once from that run’s initial measured state.

| Output | Original RMSE | Held-out RMSE | Held-out bias |
|---|---:|---:|---:|
| Forward speed (m/s) | 2.046 | 2.490 | −1.896 |
| Lateral speed (m/s) | 2.133 | 2.098 | +1.905 |
| Yaw rate (°/s) | 2.944 | 5.694 | +0.572 |
| Heading change (°) | 0.874 | 1.180 | −0.714 |
| Longitudinal acceleration (m/s²) | 1.779 | 2.001 | −1.132 |
| Lateral acceleration (m/s²) | 3.340 | 3.345 | +1.963 |
| Forward position (m) | 0.246 | 0.564 | −0.302 |
| Lateral position (m) | 1.576 | 1.720 | +1.225 |

Held-out absolute position errors were **0.256, 0.736, 2.111 and 4.463 m** at 0.5, 1.0, 1.5 and 2.0 s. The lateral speed overprediction and forward speed underprediction recur in both outings. Yaw-rate error grows from 2.944 to 5.694°/s when the recorded yaw-rate range expands from −28.49…−14.60 to −33.02…−10.80°/s. Both measured traces reach about −18.5 m/s² lateral acceleration. The speed, acceleration, yaw and path results show a repeatable model shortfall on this turn under these assumptions. They cannot identify which missing tire, steering, aero, road, or mass-property data would account for it. Two small ranges inspected in the 15 August session with the second participant contained no contiguous candidate meeting the selection criteria, including the zero-pedal guard, so they were left outside this comparison.

## Measured parameter gap

- The data owners identify chassis 004 and publish the corner weights, steering mapping, rolling circumferences, gearing, and instrumented body motion. The public Laguna Seca setup CSV and channel dictionary contain no yaw polar moment, measured tire force curves, cornering or longitudinal stiffness, or tire–road friction coefficients. The CSV channels available here describe motion and controls and contain neither per-wheel tire forces nor wheel speeds. The paper’s wider instrumentation overview includes Hall-effect wheel-speed sensors. [Setup CSV](https://stacks.stanford.edu/file/druid:tt103jr6546/grandsport.csv) · [Channel dictionary](https://stacks.stanford.edu/file/druid:tt103jr6546/channels.txt) · [Data owners' instrumentation paper](https://doi.org/10.1080/00423114.2016.1249893)
- Kegelman’s dissertation confirms the same chassis and Laguna Seca event in the “1963 Corvette Grand Sport” subsection of §2.2 and reports its racing trajectories in Chapter 3. The yaw inertia, axle cornering stiffness, and friction coefficients in Table 5.1 describe *Shelley*, the lab’s autonomous 2009 Audi TTS. Chapter 4 identifies that test vehicle. Those values do not establish Corvette tire characteristics or inertia. [Stanford dissertation record](https://purl.stanford.edu/jh569zw7186) · [Stanford dissertation PDF](https://stacks.stanford.edu/file/druid:jh569zw7186/KegelmanThesis-augmented.pdf)
- The Revs Institute’s chassis 004 record identifies its historical configuration and power rating, and its collection finding aid lists Gulf Oil chassis 004 research binders (Box 4, items 43–44) with technical engine drawings and competition entries. The finding aid describes research access but does not expose any relevant measurements. A period tire or setup record would still need to be matched to the 2013 running configuration. [Revs chassis 004 record](https://revsinstitute.org/vehicle/1963-chevrolet-corvette-grand-sport) · [Miles Collier Collections, Archival Collection 86](https://revsinstitute.org/WMS/Revscat117677.pdf#page=5)
- The sources establish the event dates, track, instrumented body pitch and roll, and GNSS path. I found no synchronized tire make or compound, state/temperature/pressure, pavement temperature or grip, test fuel load, or surveyed grade and banking for the selected windows. Body pitch/roll and measured positional elevation are signals with chassis motion and sensor offsets, so they cannot substitute for road-plane measurements without additional calibration. No measured coefficients were added to the model.

### Attribution

Contains information from Kegelman, John C., Lene K. Harbott, and J. Christian Gerdes (2016), *2013 Monterey Motorsports Reunion*, Stanford Digital Repository, available under the Open Data Commons Attribution License 1.0. The redistributed fixture extracts a subset of the time series and setup measurements without personal identifiers or video. Its license URI and attribution are included in the fixture and the JSON replay summary. Keep that notice alongside any shared comparison CSV. The replay and extraction code use the project’s [MIT license declaration](../Cargo.toml). [Stanford dataset and attribution](https://purl.stanford.edu/tt103jr6546) · [License](https://opendatacommons.org/licenses/by/1-0/)
