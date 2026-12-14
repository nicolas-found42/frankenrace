# How to measure the missing Forza Motorsport 4 physics

**Start with [FM4 Static Recomp v0.3.3][release] and its built-in physics log.** It can record the time step and substep count used in a car update. The supplied Rev 1 USA play disc passes the project's executable selector. The next test is a stock, single-car run on the Mac with console pacing and hook logging enabled. We have verified the source and release selection. We have yet to build and drive this runtime here.

**The main gap is a shared simulation clock.** In HL360 0.3.11 the per-frame controller rumble routine samples the car. The UDP sender timestamps the result using elapsed host time from a monotonic clock. A regular 60-packet-per-second stream establishes delivery cadence. It cannot tell us how many physics updates ran between packets or when the game applied each input. [Sampler][sampler] · [Sender][clock] · [Current replay convention][replay]

## What is ready on this Mac

The user-supplied play image is `games/forza-4/raw/fm4-disc-1.iso` under the local carmodels checkout. The previous [HL360 setup][baseline] extracted it to `.afk/fm4-runtime/hl/FM4/game` in the Frankenrace worktree. Reading the original ISO again gave byte-identical copies of these files. The executable and database also match the [v0.3.3 release manifest][discs].

| Disc-relative path | Bytes | SHA-256 |
|---|---:|---|
| `default.xex` | 15,187,968 | `e0a93ee8a3e16dbb5c327b940efb38e9d125809a4281ab75cbfa9cd987285d4c` |
| `Media/db/gamedb.slt` | 6,515,712 | `54cf3f4557b5ba613ac12b179d9f11832c6db1c26ea2ada83f5cea5502938619` |
| `Media/physics/PhysicsSettings.ini` | 12,346 | `f71196b763d204e83bca8cc1c4a03a719d98f17d20f250c2a8e52ae6cff6da76` |

The [release selector][selector] identified media `33E7B39F` as Rev 1 USA by the executable digest. Its generated Rev 1 analysis contains `Fm4MainLoopStep`, `Fm4PhysicsLogCar` and `Fm4PhysicsLogOtherCar`. The [release mapping][mapping] relocates the canonical hooks. Runtime execution of the hooks still needs checking. The local tag resolves to commit `160ef51f716ebc6f90692d368d68f3a820fcecfe`.

### First capture

The [Apple Silicon build guide][mac] calls for Command Line Tools, Homebrew, Python, CMake and Ninja. The host check found arm64 macOS 27.0.1, Apple Clang 21.0.0, Python 3.15.3, CMake 4.4.4 and Ninja 1.13.2. The guide records an earlier Apple Clang 21 precompiled-header crash and a subsequent change that still needs a full build test. Preserve both SDK and build receipts in `.local/logs`. Keep saves and caches separate from HL360.

The following procedure starts at the Frankenrace worktree root. The source checkout already exists locally. A fresh setup can obtain it with `git clone --depth 1 --branch v0.3.3 https://github.com/i2kiselev/fm4-static-recomp.git .afk/fm4-runtime/research/static`. The selector command was exercised here. The build and launch commands are proposed for the first instrumented run. [Build script][build] · [Source build and receipts][mac] · [Console timing and diagnostics][timing] · [Hook census][debug]

```sh
export FM4_GAME_ROOT="$PWD/.afk/fm4-runtime/hl/FM4/game"
cd .afk/fm4-runtime/research/static
python3 -I tools/release_analysis.py --game-root "$FM4_GAME_ROOT"
./tools/build-mac.sh

mkdir -p .local/captures
run=$(mktemp -d "$PWD/.local/captures/stock.XXXXXX")
mkdir "$run/user"
out/build/mac-arm64-release/fm4_static_recomp \
  --game_data_root="$FM4_GAME_ROOT" --user_data_root="$run/user" \
  --gpu_backend=vulkan --fm4_console_rate=true --fm4_hook_census=true \
  --fm4_physics_log="$run/physics.csv"
```

Use a fresh output path on each run. The [writer][writer] opens its file in overwrite mode. Keep the stock setup, leave the minimum substep override at zero and exclude Forza Plus. Confirm the main loop and applicable car hook in the census log. Check file growth during a drive, pause, resume and restart. A car address can recur, so split runs at restarts and record the selected car and player slot separately. A second car-update path can appear for other vehicles. [Hook declarations][analysis] · [Logger implementation][hooks] · [Substep policy][policy]

| CSV record | What the source writes | What to check |
|---|---|---|
| `f` | Measured main-loop milliseconds, game step duration in seconds, host monotonic microseconds | The first number is a duration. Add a monotonically increasing step ID for exact joins. |
| `c` | Car address, update-path flag, reported substeps with a minimum of one, step seconds, cumulative seconds per address | Isolate the player and compare summed durations with the main loop. Count missing, repeated and extra updates. |
| `s` | Car address, cumulative time, 32 unlabeled words interpreted as floats, formatted with five significant digits | The logger schedules another row after at least 0.1 simulated seconds. These are leads for identifying state, with insufficient precision and frequency for a full-rate transient reference. |

The [main-loop annotations][analysis] describe a 1/59.94 s game step for 16 or 17 measured milliseconds. The stock INI says `CarPhysicsUpdateHz 359`. The annotated car path uses the ceiling of rate times step duration, with a separate 239 Hz branch. The [Frankenrace solver][solver] uses its imported rate and subdivides each replay interval. I counted six substeps of 1/360 s in each of the 819 local replay intervals. This measures Frankenrace only. Use the `c` rows to measure FM4 before changing the solver rate. [INI import][import] · [Main-loop log][hooks]

## What the current recordings actually show

The local [inspector][inspector] stores two captures in `.afk/physics/physics.sqlite`. Reconstructing each source stream in `run, frame` order using the [recorder's header][replay] and the original packet blob reproduced both files byte for byte.

| Capture | Sessions and packet counts | SHA-256 |
|---|---|---|
| `20261214-005323.dat` | 0, 1, 2 with 1,133, 1,711 and 7,139 packets | `36d7b2c338b45efa455f78f86b17850b58d3ed066ff1ac84b2a2f214467af356` |
| `turn.dat` | 3 with 1,682 packets | `01426124d5fe3e1f6583d1d3f26af6f4930e0d3165d48215c9868485774d5d28` |

The following checks used packet order within each session. Endpoints are inclusive. Arrival intervals use the receiver's monotonic clock. The inspector's replay also checks cumulative timing, first gear, stationary start, forward driving and supported controls. [Cadence checks][replay] · [Prior comparisons][baseline]

| Session and frames | Intervals | Sender range | Receiver range | Intervals outside 16–17 ms |
|---|---:|---:|---:|---:|
| 2, 4150–4663 | 513 | 16–17 ms | 16.37–17.01 ms | 0 |
| 2, 6585–6891 | 306 | 16–17 ms | 16.34–17.07 ms | 0 |
| 3, 1282–1579 | 297 | 7–38 ms | 5.41–37.90 ms | 25 |
| 3, 1450–1488 | 38 | 16–17 ms | 16.14–17.20 ms | 0 |

**The steering reversal itself has regular sender timing.** The shorter interval contains the 33 nonzero steering samples, with six centered samples between directions. Frame 1450 starts at 14.45 m/s. Inspect the steering and per-wheel response directly in Session 3. A quantitative rolling replay needs the starting chassis, wheel, tire, controller and drivetrain states or continuous valid pre-roll. The 38 ms interval ends at frame 1503, after the reversal. The available clocks cannot distinguish a missed update from delayed sampling.

To reproduce the interval counts, open the snapshot with SQLite and change the run and frame bounds for each row.

```sql
WITH samples AS (
  SELECT frame, timestamp_ms - lag(timestamp_ms) OVER (ORDER BY frame) AS dt,
         1000 * (arrival_s - lag(arrival_s) OVER (ORDER BY frame)) AS arrival,
         steer
  FROM inspector_packets WHERE run = 3 AND frame BETWEEN 1450 AND 1488
)
SELECT count(dt), min(dt), max(dt), min(arrival), max(arrival),
       sum(dt NOT IN (16,17)), sum(steer != 0) FROM samples;
```

## How to obtain the missing channels

1. **Keep the useful HL360 baseline.** Reuse [HL360 0.3.11][hl] with its 311-byte Dash format for speed, RPM, gear, pedals and wheel rotation. Comparing the release with [upstream 3b636188][compare] showed three intervening commits and no changes to the telemetry files. The 324-byte Horizon option inserts padding. Changing packet format or installing a different dashboard cannot recover the missing values. [Encoder][encoder] · [Telemetry guide][guide]
2. **Record the player and inputs in the same process as the physics step.** Add a versioned stream keyed by run, car identity, step ID and simulation time. Capture controls before and after assists, steering rack or road-wheel angle, brake demand, gear and clutch state. Verify which input interval drives the first observable response. The Static Recomp [script reader][script] supports timed trigger and stick values via [FM4_STATIC_RECOMP_INPUT_SCRIPT][env]. Its script syntax differs from [HL360's timed pad][pad]. Never pair independent drives by host timestamp alone.
3. **Find body motion in FM4.** Follow the car update and the producer behind the retail telemetry display. Seek orientation, world velocity, body angular velocity, acceleration at the center of mass and the road normal. Log channels at the same update as inputs, with original values, units, axis order and validity flags. Verify the local frame and gravity treatment on level and banked surfaces. [Forza Support's later Dash specification][layout] gives layout conventions only. Microsoft's [FM4 manual][manual] confirms the telemetry toggle. [XeniOS][xenios] booted the supplied disc in the earlier [visual check][baseline]. Use visible values for independent checks where the display actually exposes them.
4. **Verify the interpretation.** At rest, check drift and offsets. On mirrored constant-radius turns check signs and compare yaw rate magnitude to speed divided by radius and lateral acceleration magnitude to speed squared divided by radius, assuming a level circular path, steady speed and constant sideslip. For transient yaw, differentiate unwrapped body heading against simulation time. A moving chase camera or path direction alone cannot establish body heading under changing sideslip. Check throttle lift, trail braking and reversal separately. The [Frankenrace replay][trace] can already score optional yaw rate and lateral acceleration in SI units.
5. **Validate tire and suspension data before fitting.** HL360 derives forward velocity by applying the gear sign to speed. In all 11,663 driving packets that relation held exactly. It adds no independent information about sideslip. Its sampler zeroes slip when contact is absent and normalizes suspension against observed extrema. The header describes peak-normalized slip. Preserve contact, surface, raw travel and load separately, and establish units before comparing with simulation angles in radians. The sampler can fall back to the first car if no player is identified. Flag that case. [Car selection and conversions][sampler] · [Channel definitions][header]

An independent byte check across 11,665 packets found zeroes throughout acceleration, angular velocity, orientation, surface rumble and the car metadata/position block. The [encoder][encoder] and [field layout][layout] explain the gaps. Treat unsupported channels as missing, including in imports and error statistics.

### Alternative sources and requirements

- **If the Mac build fails**, a modified HL360 build requires the [Windows toolchain][hlbuild], ReXGlue SDK and runtime patches, with a matching SDL build for haptics. Keep that build's results separate from the native Mac port. The earlier Wine run used the prebuilt Windows port.
- **If the FM4 motion fields remain unidentified**, [Pinyon Shift's FH1 findings][pose] document a presentation transform and [instrumented physics and wheel paths][fhphysics]. These are cross-title leads. The [FH1 encoder][fhencoder] omits body motion and its [probe][fhprobe] uses a host clock. HL360's [matching procedure][guide] needs a base FH1 executable as well as FM4 Rev 1. The [matcher][match] reads image and section files from both titles, and the [alignment tool][align] imports Capstone. Only FM4 was present among the Forza titles in the checked carmodels game directories. The existing timing logger can be tested with FM4 alone.
- **For validation**, repeat the Ferrari 458 Italia, then test the Ford Ka and Audi TT RS. Hold back the Acura ARX-01b from tuning. The [inspector][inspector] reports front drive fractions of 0, 1, 0.45 and 0 respectively for those four stock profiles. Record build, car ID, tuning, assists, steering mode, surface, grade and initial tire state. Use repeated runs to set error limits before scoring the held-out car. Report timing, longitudinal, yaw and lateral errors separately. The [published FM4 study][study] provides aggregate assist and progression data. It does not supply the synchronized per-car reference needed for this comparison.

## Source and verification scope

The [Static Recomp release][release], [HL360 release][hl] and [Pinyon Shift findings][fhphysics] supply the source evidence for each runtime. The [Frankenrace comparison][baseline] and local checks above establish the measured baseline. No new driving run, chassis field identification or runtime-equivalence claim is part of this research.

[release]: https://github.com/i2kiselev/fm4-static-recomp/releases/tag/v0.3.3
[discs]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/config/supported-discs.json#L1050-L1398
[selector]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/tools/release_analysis.py#L128-L157
[mapping]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/config/rexglue/releases/rev1.toml
[mac]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/guide/macos.md
[build]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/tools/build-mac.sh
[timing]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/guide/high-frame-rate.md#diagnostics
[debug]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/DEBUG_OPTIONS.md#L77-L83
[writer]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/src/game_hooks.cpp#L692-L737
[hooks]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/src/game_hooks.cpp#L753-L785
[policy]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/src/game_hooks.cpp#L116-L121
[analysis]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/config/rexglue/analysis/main-xex.toml#L199-L218
[script]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/src/scripted_input.cpp#L115-L183
[env]: https://github.com/i2kiselev/fm4-static-recomp/blob/v0.3.3/src/scripted_input.cpp#L756-L791
[hl]: https://github.com/0herculabs/hl360-forza4/releases/tag/v0.3.11
[compare]: https://github.com/0herculabs/hl360-forza4/compare/v0.3.11...3b636188e5717fe09103df3b557ff6c25418ebda
[guide]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/doc/telemetry.md
[clock]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/src/telemetry/telemetry_out.cpp#L114-L138
[sampler]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/src/telemetry/fm4_car.cpp#L75-L176
[encoder]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/src/telemetry/forza_dash.cpp#L65-L108
[header]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/src/telemetry/forza_dash.h#L8-L49
[pad]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/src/scripted_input.cpp#L1-L10
[hlbuild]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/README.md#L148-L183
[match]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/tools/fh1-match/match_funcs.py#L1-L35
[align]: https://github.com/0herculabs/hl360-forza4/blob/v0.3.11/tools/fh1-match/align_funcs.py#L1-L15
[pose]: https://github.com/arcanite24/pinyon-shift/blob/v0.9.4/site/findings/objects.toml#L95-L103
[fhphysics]: https://github.com/arcanite24/pinyon-shift/blob/v0.9.4/site/findings/objects.toml#L188-L222
[fhencoder]: https://github.com/arcanite24/pinyon-shift/blob/v0.9.4/src/telemetry/forza_dash.cpp#L65-L108
[fhprobe]: https://github.com/arcanite24/pinyon-shift/blob/v0.9.4/src/telemetry/telemetry_probe.cpp#L28-L64
[manual]: https://download.microsoft.com/download/F/9/9/F99AB8F0-5191-4EDD-B312-7A9B9E4784FA/Forza4_MNL_EN-US.pdf
[xenios]: https://github.com/xenios-jp/XeniOS/releases/tag/release-v2.3.5-build-12326
[layout]: https://support.forza.net/hc/en-us/articles/21742934024211-Forza-Motorsport-Data-Out-Documentation
[study]: https://www.microsoft.com/en-us/research/wp-content/uploads/2016/02/debeauvais-fdg-2014.pdf
[replay]: ../tools/carmodels/forza_telemetry.py
[inspector]: ../tools/carmodels/physics_inspector.py
[trace]: ../crates/frankenrace-sim/examples/forza_trace.rs
[import]: ../tools/carmodels/import_forza.py#L402
[solver]: ../crates/frankenrace-sim/src/dynamics.rs#L23-L27
[baseline]: forza-physics.md#what-the-december-14-recording-established
