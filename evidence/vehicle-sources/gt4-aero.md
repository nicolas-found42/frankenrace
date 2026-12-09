# GT4 stock aerodynamic force audit

Retail data can reproduce the ordinary GT4 clean-air aerodynamic coefficients for **721 of 730** exact catalog IDs, including a front and rear split on 177. The physical controls disqualify either tested stock transfer as a fleet fallback. The decoded coefficients describe GT4's configuration and force law. Independent road, wind tunnel and coastdown data have priority for physical simulation.

## Original source and force law

The extractor joins the exact catalog label through the PAL `GT4_EU2560` SpecDB stock choice. `RACINGMODIFY` identifies the factory body part. `VARIATIONbritish` byte 32 contains the frontal area in m², matching across every color row of all 730 labels. The constructor truncates `area × 10000` into a signed 16-bit value. The quantized area fits the positive range for this cohort. A native zero-area branch would use width × height. This branch has no inputs in the cohort.

`RACINGMODIFY` byte 12 holds drag in integer percent. Bytes 13–15 and 16–18 respectively hold the minimum, maximum and stock values for front and rear downforce, also in integer percent. The stock choices are clamped by `0x4452a8`. Equipment bytes `0x131–0x132` expand into `0x43–0x44` alongside drag at `0x42`. In `0x361908` (particularly `0x362148–0x362374`), the constructor stores three clean-air coefficients at CarData `0x1068–0x1073`. The pre-expansion paths include `0x444ca0 → 0x442800` and `0x4458d0 → 0x4430f0`. The pinned `CORE.elf` SHA-256 is `7d8359eb1e4807973c96e4a01d3a3abcb0aa5c2707bf18116f376585dbad5825`. Source table and fixture checksums are embedded in `stock-aero.json`.

With quantized area `A`, `Q = 0.5 × 1.199999928 × A`. Set `k_f = Q × front_percent / 100` and `k_r = Q × rear_percent / 100`. Set `k_d = Q × drag_percent / 100 + 0.04 × (k_f + k_r)`. The last factor comes from original global integer 40 scaled by 0.001. Each `k` is in N/(m/s)². `0x3f3090` multiplies by squared longitudinal air speed in its straight clean-air condition and directs drag against the signed motion. Its lateral and yaw handling, high-drag state, draft and aerodynamic attitude logic add conditions. The wheel equilibrium loop distributes each axle coefficient among its respective wheels. Both axle coefficients are positive for downward force because the attitude integrator subtracts them on the upward axis. Their stock input bytes are unsigned. 544 ordinary entries have zero front and rear in the game, which provides no physical test for road-car uplift.

The native US retail BMW E46 M3 GTR ALMS constructor archive independently matches all five expanded input bytes and all 12 coefficient bytes bit for bit. PAL row IDs 1721 and 275 supply stock percentages `[36, 38, 53]` and quantized frontal area 2.0983 m². The coefficient triple is `[0.4990595579147339, 0.4784122705459595, 0.6672592163085938]`. A separate archived original runtime fixture contains 27 nonzero-speed aero probes. Clean air, nonzero airflow angles, reversed longitudinal motion, drafting and the high-drag condition agree within **0.000145 N** at −8, +1 and +20 m/s. The drafting probes use the fixture's captured draft state.

## Extended configurations

All nine retain source row identifiers, mode and raw part record in `stock-aero.json`. Their ordinary coefficient transfer was withheld. The extended routines include vehicle-state-dependent rear force and a clearance-dependent branch for the Chaparral. Its row has zero conventional front/rear coefficients, yet the enabled extension can add roughly 2,940 N and the original code conditions it on front/rear ride-height difference. Extending the data to cover these cars requires the state inputs and their original transitions.

| Mode | Catalog suffix | Factory label |
|---:|---|---|
| 1 | `gt4_audi0013` | Audi Le Mans quattro ’03 |
| 1 | `gt4_chry0002` | Chrysler Crossfire ’04 |
| 1 | `gt4_niss0089` | Nissan GT-R Concept ’01 |
| 1 | `gt4_vw_0008` | Volkswagen W12 Nardo |
| 2 | `gt4_cadi0001` | Cadillac CIEN |
| 4 | `gt4_mits0012` | Mitsubishi HSR-II |
| 5 | `gt4_nike0001` | Nike ONE |
| 6 | `gt4_mbnz0018` | Mercedes-Benz SLR McLaren |
| 7 | `gt4_chap0002` | Chaparral 2J |

## Independent force controls

CdA in m² is evaluated on five exact factory road configurations across four model families. The `GT4 CdA` column factors out the game's density. The isolated simulation uses 1.225 kg/m³, so `GT4 CdA × 1.199999928 / 1.225` preserves the force magnitude. The unweighted mean absolute error is **0.026 m²** for the effective incumbent fields, **0.057 m²** for the width-based default applied to all five including the Acura, **0.076 m²** for the native areas and **0.088 m²** after force-preserving normalization. All five native areas are low. The incumbent uses the already authored Acura value.

The 0.660 m² M3 control comes from the indexed official BMW Belgium AM 04 technical table for the 252 kW E46 M3 Coupé with six-speed manual. The direct legacy PDF URL can redirect. The edition, configuration and CdA were verified in the indexed table, and BMW’s AM 06 table independently reports the same CdA. The CSL's value comes from its own factory sheet. The 0.684 m² technical sheet identifies the later E92 M3 V8. [BMW aero source qualification](bmw-aerodynamics.md) · [Contemporary E46 specification](https://www.km77.com/coches/bmw/serie-3/1998/coupe/m3/m3-coupe/datos)

| Vehicle | Physical CdA | Incumbent CdA | GT4 CdA | Physical source |
|---|---:|---:|---:|---|
| BMW M3 E46 6MT ’04 | 0.660 | 0.7018 | 0.58959 | [BMW Belgium AM 04 technical table, p. 6](https://www.press.bmwgroup.com/belux/article/attachment/T0032927FR/53363#page=6) |
| BMW M3 CSL E46 | 0.683 | 0.7073 | 0.59427 | [BMW factory press kit, p. 18](https://www.press.bmwgroup.com/usa/article/attachment/T0022168EN_US/41493/AG030228_M3_CSL_Press_Kit_GB_finalversion.pdf#page=18) |
| BMW M5 E60 | 0.701 | 0.7359 | 0.64078 | [BMW E60 factory specification, p. 47](https://www.press.bmwgroup.com/usa/article/attachment/T0018520EN_US/36431#page=47) |
| BMW Z4 3.0i E85 | 0.6685 | 0.6970 | 0.54081 | [BMW June 2003 technical sheet, p. 1](https://www.treffseiten.de/bmw/info/daten_Z4_2.2i_2.5i_3.0i.pdf#page=1) |
| Acura NSX US ’91 | 0.570 | 0.570 | 0.53699 | [Acura factory introduction](https://acuranews.com/en-US/releases/release-4edb8848ab8a9f2f9a24ee004c34ca7a-1991-acura-nsx-introduction) |

Acura reports Cl +0.05 and area 1.78 m², equivalent to **−0.089 m²** when positive means downforce. Both GT4 axle values are zero on that exact ID. The original *sport auto* CSL test separately measured upward loads of **1 kgf front and 10 kgf rear at 200 km/h**, equivalent to −0.0052 and −0.0519 m² at assumed 1.225 kg/m³. Both GT4 CSL values are also zero. [Instrumented CSL test](https://www.auto-motor-und-sport.de/test/bmw-m3-im-supertest-die-fantastischen-vier-bmw-m3-generationen/technische-daten/)

The adjacent Ford GT ’05 records `gt4_ford0006` and `gt4_ford0015` both identify the road GT. Their native drag areas are 0.53644 and 0.50323 m² and their rear downforce areas are 0.34834 and 0.08922 m², respectively. Each uses different body/variation records and both have front zero. Ford’s engineering paper describes positive loads on both axles and roughly a 40:60 front-to-rear load split on the final 45%-scale aero package. Its normalized data give no absolute production CdA for selecting a twin. [Ford engineering paper SAE 2004-01-1254](https://saemobilus.sae.org/papers/2005-ford-gt-vehicle-aerodynamics-updating-a-legend-2004-01-1254)

Mazda 787B designer Nigel Stroud reported full-size-equivalent results at 200 mph from a MIRA development test at 4.5° wing angle and with a 2.5 mm Gurney. This yields approximately 4,195 N drag and 21,080 N combined downforce. At the same speed GT4 produces 2,846 N drag (32% lower) and 11,602 N combined downforce (45% lower), with effective native areas 0.59338 and 2.41902 m². The real test has a specified setup and aggregate downforce. It cannot qualify either GT4 axle independently or a universal real setup. [Racecar Engineering, October 2018, pp. 46–47](https://porschecarshistory.com/wp-content/old/lib/magazines/RE/2018/RE2018-10.pdf#page=46)

## Isolated runtime experiment

An isolated copy of `vehicle_test` ran the 18 preset catalog IDs in `compare.py` under all three input paths. `baseline` is the incumbent. `drag` injects force-preserving GT4 drag only when the profile has neither authored drag nor a coastdown vector. `split` also adds GT4 positive downforce at the encoded axle proportions when no authored lift field exists. Existing engine, tire and gearing inputs stay in place. The experimental planar solver still uses speed magnitude for this force and does not exercise the original three-dimensional draft or attitude logic.

| Terminal speed control | Instrumented mph | Baseline | GT4 drag | GT4 drag and split |
|---|---:|---:|---:|---:|
| Ford GT ’05 | 205 | 195.94 | 227.08 | 226.60 [Period C/D road test](https://www.caranddriver.com/reviews/comparison-test/a15385739/aston-martin-db9-vs-ferrari-f430-ford-gt-lamborghini-gallardo-m-b-sl65-amg-porsche-911-turbo-s-cabriolet-comparison-tests/) |
| BMW Z4 3.0i ’03 | 152 | 153.05 | 169.00 | 169.00 [Period C/D road test](https://www.caranddriver.com/reviews/comparison-test/a15144597/2003-audi-tt-vsbmw-z4-honda-s2000-nissan-350z-porsche-boxster-comparison-tests/) |
| Acura NSX ’91 | 163 | 173.90 | 173.90 | 173.90 [C/D instrumented NSX test](https://www.caranddriver.com/reviews/comparison-test/a28930414/2019-honda-civic-type-r-vs-1991-acura-nsx/) |

Ford's measured 3.6 s to 60 mph moves from 4.297 s to 4.280/4.255 s in the variants. Its measured 12.0 s quarter mile moves from 12.025 s to 11.943/11.917 s. Z4's measured 5.3 s to 60 mph and 14.0 s quarter move from 5.732 and 14.291 s to 5.707 and 14.221 s in both variants. The Acura and Mazda authored aero fields survive both experimental paths. Mercedes SLR also remains unchanged because of its extended mode. Independently, all three GT4 road-load-vector input records remain unchanged under the experiment.

Drag changed for 15 of 18. Split affected Ford GT, BMW M3 GTR and Nissan R34. Median terminal-speed changes across all 18 were +0.30 and +0.28 mph, with ranges −8.01 to +34.14 and −9.58 to +34.14 mph. Median 0–100 mph times moved −0.106 and −0.122 s. The largest increase in measured simulation skidpad peak was +0.023 g in split. The two variants are sensitivity tests for a selected road and race cohort. Fleet predictive accuracy would require more independent controls, especially wind-tunnel axle balances for the race models. Treat the stock rows as donor-game evidence and leave both runtime imports disabled.

## Reproduction

The [extractor](../../tools/carmodels/gt4_aero/extract.py) requires a local copy of the pinned PAL SpecDB, the matching decoder and two archived native receipts. It checks hashes, original coefficient bytes and the force envelope. Its report gives source row IDs and hashes, without distributing the original game data.

```bash
aero_tools="$PWD/tools/carmodels/gt4_aero"
aero_lab=$(mktemp -d)
python3 "$aero_tools/extract.py" \
  --specdb ../carmodels/games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560 \
  --decoder ../carmodels/tools/gt4_specdb.py \
  --m3-receipt ../neural-games/car/docs/reference/gt4/m3-native-constructor.json \
  --m3-preparation ../neural-games/car/crates/neural_racing_core/tests/fixtures/gt4_original_preparation.json \
  --output "$aero_lab/stock-aero.json"
git archive 910da10deba7235518476fbec540835dc4e9fd3e | tar -x -C "$aero_lab"
patch -d "$aero_lab" -p1 -i "$aero_tools/benchmark.patch"
python3 -c 'import json,sys; print(json.dumps(json.load(open(sys.argv[1]))["ordinary"]))' \
  "$aero_lab/stock-aero.json" > "$aero_lab/assets/gt4-aero-probe.json"
cargo build --release --manifest-path "$aero_lab/Cargo.toml" -p frankenrace-sim \
  --example vehicle_inputs --example vehicle_test
python3 "$aero_tools/compare.py" --binary-dir "$aero_lab/target/release/examples" \
  --stock-aero "$aero_lab/stock-aero.json" \
  > "$aero_lab/comparison.json"
```

The [benchmark driver](../../tools/carmodels/gt4_aero/compare.py) requires the same vehicle input IDs in each mode and exactly one result for each of the 18 benchmark IDs. It records the effective inputs, output metrics and paired differences. The [isolated patch](../../tools/carmodels/gt4_aero/benchmark.patch) applies to the pinned pre-admission revision, which preserves the incumbent profiles used here. The ordinary stock file is generated inside the lab; the experiment adds no runtime dependency on it.

Two extraction runs using the recorded filenames produced SHA-256 `9a2da4e1925992a0a3c82d46e3e15244e126631d7bf28532f280886e3c21fb38`. Building the original benchmark revision from an isolated archive reproduced the cohort inputs and metrics exactly. The comparison output with the automatically calculated physical control errors produced SHA-256 `2ba57ab17810f01b90ac524a6091343dbaa6d91d4799421fd01849ccec3378f2` on arm64 macOS.
