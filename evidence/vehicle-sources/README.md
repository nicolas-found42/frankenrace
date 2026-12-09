# Bulk verification of vehicle physics inputs

The race loads 1,262 catalog IDs. Each active physical field can come from an original game record, an independently sourced vehicle configuration, or an estimate. This audit tests two things that can fail independently. A source may describe the wrong trim or market, and a correctly attributed field may still be lost or converted incorrectly on its way to the solver.

## Choosing the matching method

A 46-pair stress test used 15 actual catalog entries, 37 public vehicle rows and 10 labeled exact matches. The same blind fields went to each method. The strict matcher checked make, year, model, body, market, transmission and production status where required. The Jev replay records the resolved model revision, class probabilities and abstentions. Neither the game nor the offline replay makes an inference request. [Identity fixtures, source links and results](../vehicle-identity/README.md)

| Method on the labeled candidates | Correct exact matches | False exact matches |
| --- | ---: | ---: |
| Normalized name similarity | 5 | 12 |
| Strict identity checks | 8 | 0 |
| TypeSafe Jev with confidence and margin thresholds | 6 | 0 |
| Strict checks with Jev on abstentions | 8 | 0 |

Original game records provide a second way to obtain inputs at scale. A comparison with 1,891 published reference values across 305 catalog IDs tested the original vehicle ID, the class fallback and transfer from another game's nearest name. Against the same 191 wheelbase references, the exact donor ID reduced mean absolute error from 124.74 to 5.99 mm. For mass the corresponding figures were 226.17 and 15.50 kg across 127 cases. For power they were 299.35 and 8.51 kW across 220 cases. Power agreement depended heavily on the game. GT4 had 0.87 kW mean error across 206 examples, while the five MC3 examples averaged 328.55 kW. These rates apply to the reference set and measurement definitions in the report. [Per-source and held-out comparisons](../vehicle-source-comparison.json)

## Results by source

| Source and tested scope | Qualified result |
| --- | --- |
| [Swiss FEDRO, 128,608 passenger approvals](registry/research.md) | Seven body dimensions across three catalog IDs, checked against original versioned approvals. The vehicle year, European configuration and every applicable body variant constrain each field independently. |
| [US fuel economy, 50,744 configurations](fuel-economy/README.md) | Four driven-axle fields. Five additional catalog identities found by strict family-prefix matching corroborate existing driven axles. Mixed gearboxes and unspecified AWD splits remain open. |
| [US EPA, 52,865 test records](epa/README.md) | Ten additional road-load curves and two stock engine power ratings. These use independently reviewed vehicle configurations. An automatic scan found 124 model-year leads with coefficients. The existing game metadata alone qualified zero for an exact road-load transfer. |
| [Manufacturer engine specifications](oem-engine/README.md) | Seven additional engine speed and peak-torque values for the G500 and Silverado SS, plus the G500’s 5,423 lb US curb weight and the nominal front torque fractions for both trucks (G500 50%, Silverado 38%). A retained G500 manual-page transcription carries its own receipt hash. |
| [Toyota 75 Years and Japanese-market grade catalog](toyota/README.md) | A 627-node family index and a grade-by-grade check across 60 GT4 Toyota IDs qualified the ist 1.5S, Voltz S and Caldina GT-FOUR. Nine physical inputs agree with the original game. Three factory reverse ratios replace estimated ratios. |
| [Honda, Mazda and Nissan grade-catalog comparison](japan-grades/README.md) | Across 266 in-scope IDs, name matching offered 192 candidates and 83 fell outside the model-year window. Fifty IDs had a single strict candidate. Honda’s 2002 NSX-R specifications independently corroborate a 1.540 m rear track already present in GT4. |
| [Japan MLIT, 2004–2007 fuel-efficiency books](japan-mlit/README.md) | Against 399 GT4 entries from Japanese makes, two explicit chassis codes matched the tested calendar window. The original six-speed rows give alternative masses or ranges. Neither yields a grade-specific mass. |
| [Nissan Heritage, 382 exhibits](nissan/README.md) | Nine groups of dimensions corroborated, including nine independent rear-track controls. All qualifying dimensions were already supplied. |
| [Transport Canada CVS, 21,773 relevant vehicle-year rows](canada/README.md) | Nine dimension values corroborate native data across seven vehicles. The market evidence did not qualify any new inputs. |
| [Original MC3 drivetrains](mc3-drivetrain.md) | All 94 stock and upgraded pairs had matching native categories. Sixty-six rear-drive and seven front-drive assignments qualified. The other 21 retain their native codes for inspection. |
| [Original MCLA mass](mcla-mass/README.md) | Decoded distinct base and modified fields for all 64 vehicles. The ordinary passenger base mass agreed more closely with 16 external references than the prior class estimate. The 2009 Eclipse GT Spyder uses the curb weight for the six-speed manual identified in its original DLC tune. |
| [MCLA engines](mcla-engine/README.md) | Eighteen independent controls gave 14.21 kW mean absolute error for original horsepower versus 167.70 kW for class estimates. The Eclipse uses its published engine output. The RX-8 Shinka and 350Z Roadster use explicitly representative factory manual packages. |
| [MCLA transmissions](mcla-drivetrain/README.md) | All 64 original configurations distinguish axle mode, speed targets and gear count. On 18 real gearsets, the native and generic methods both averaged around 31% worst normalized gear error per car. Original Ford and Mercedes data supply the Boss 302 and SL 65 AMG gearsets. |
| [Ford SVT Focus](focus-svt.md) | Both model years reproduce the EPA top-gear relationship of 44.3 engine rpm per mph using Ford’s two output shafts. The inferred rolling radius is 0.29973 m. A blanket replacement from the catalog wheel meshes failed independent tire controls. |
| [South Central Range Rovers](mcla-range-rover.md) | Publisher and native data agree on the two Supercharged grades. Only the Sport’s EPA road-load tuple met the configuration checks. The UK maker’s published acceleration and maximum speeds supply cross-market comparisons for both models. |
| [Publisher performance archives](publisher-road-tests.md) | Searching 32,275 indexed URLs yielded exact period tests for the 2004 GTO and 2003 SRT-4, and a second R32 launch measurement. Multiple publications retain distinct values and timing protocols for one simulated metric. The [full-roster search](fleet-publisher-coverage.md) compares retrieval methods across all 1,262 IDs. |
| [Full-catalog publisher search](fleet-publisher-coverage.md) | A 1,262-ID search compared conservative family matching and raw labels on archived controls. It retains known failures and a separate, source-verified ZR-1/Z06 replay. |
| [GT4 wind resistance](gt4-aero.md) and [BMW manufacturer sheets](bmw-aerodynamics.md) | Two candidate transfers from the original game were tested against the incumbent and a vehicle-width estimate. On five independent road-car drag-area controls, both transfers increased the average error. Four BMW drag areas and the CSL’s measured wind-tunnel axle loads now have vehicle-specific evidence. |
| [GT4 native gearing](gt4-generated-gears.md) | All 730 original stock configurations have forward and reverse gearing, including [three native CVT ranges](gt4-cvt.md). For 127 generated sets, original executable instructions reproduced all 854 active gear slots. [Three conflicting fixed rows](gt4-fixed-gear-conflicts.md) and [positive and negative reverse controls](gt4-stock-reverse/README.md) document the limits of physical transfer. |
| [GT4 reverse and nonconventional powertrains](gt4-reverse.md) | Two explicit no-powered-reverse overrides from the documented 1886 drivetrains. Fixed MG2 reductions corroborated for both Prius generations. |
| [GT1 racing modifications](gt1-race-bodies.md) | Replaying 803 original equipment records and 158 shop configurations resolved 159 racing bodies. All observed configurations selecting each body agreed on mass, body width and both axle tracks. |
| [Axle tracks from GT and Midnight Club](track-geometry.md) | The active catalog supplies 1,202 front tracks. The 130 new Midnight Club rest-pose measurements had 21.78 mm mean absolute error on ten physical controls, including one 85 mm discrepancy. The 129 Midnight Club rear tracks and the directly registered GT1 rear treads remain available. |
| [NHTSA mass properties and rollover testing](nhtsa-inertia/README.md) | The historical tables contain 423 measured yaw inertias. Direct vehicle-specific transfer to this roster qualified zero after identity and loading checks. |
| [NHTSA dynamic maneuver telemetry](nhtsa-maneuvers/README.md) | The 2000–2009 U.S. ratings and public test inventory screen found 96 model-family leads, five with dynamic tip outcomes and zero qualified raw maneuver traces. |

The US 2009 Mitsubishi Eclipse previously drove the rear axle. Every matching US configuration drives the front axle. The original 2005 Scion tC drivetrain and both federal rows also identify front drive. Their simulated 0–60 mph times changed from 5.31 to 7.11 s and from 5.39 to 7.07 s respectively. These are simulation outputs. An independent instrumented acceleration test at matching load and on matching tires would be needed to establish their real timing errors. [Per-vehicle benchmark export](../vehicle-performance.csv)

The MC3 G500 and Silverado SS used original-game power ratings of 900 and 1,000 hp. Matching stock powertrains produce **292 hp (217.74 kW)** and **345 hp (257.27 kW)**. The G500 reaches 60 mph in 5.498 s with the original engine data, 8.365 s with the stock engine inputs, 7.546 s after applying the 5,423 lb (2,460 kg) curb mass, and 7.406 s with the nominal 50% front torque fraction. The last two corrections widen the gap to the preliminary manufacturer claim of 10.2 s. The simulation uses curb mass and the published test loading is unspecified. The Silverado SS takes 6.035 s with corrected engine data alone and 5.523 s with the factory 38% front torque fraction, compared with 5.355 s using the original game power. The checked Chevrolet material supplies no timed standing-start comparison. Both simulations use estimated shift behavior. Their normal torque distribution has source support. The G500 differential locks and Silverado slip-dependent viscous coupling response remain unmodeled. [Engine inputs](oem-engine/README.md) · [Mercedes-Benz USA training handout, USA Models table](https://offroad-bulgaria.com/filedata/fetch?d=1330969915&id=5353672#page=3)

Measured road cars also provide a way to test the rectangular-chassis inertia approximation. A wheelbase-based estimate reduced median absolute percentage error from 15.59% to 4.86% on 36 measured historical passenger-car configurations with independent body dimensions. The two closest catalog candidates represent the same 1996 Impala SS. The measured sedans failed to cover that generation and mass together. The candidate inertia model remains available in the offline benchmark. [Model comparison and applicability](yaw-inertia/README.md)

## Reproduce the runtime audit

The [GT4 secondary final-drive reconstruction](gt4-secondary-final-drives.md) documents the original gear-to-shaft mapping for 22 fixed gearsets, independent manufacturer controls and held-out performance comparisons.

The catalog audit finds 434 IDs with a published or qualified bulk physical field. A further Tamora profile uses a documented estimate for its standard gearset. The bulk compiler validates each accepted field against its permitted source and units, preserves row identifiers, rejects conflicting values and prevents an import from overwriting an authored field. The independent Rust export exercises the same lookup as the race. Its checker compares every supported selected source field in the export, including full ratio vectors and torque, hybrid and road-load curves. One vector counts as one comparison. Unmeasured solver defaults have no source reference to compare. [Field totals and mismatches](runtime-checks.json)

```sh
python3 tools/vehicle_specs/compile_profiles.py --check
python3 tools/vehicle_specs/check_federal_receipts.py
python3 tools/vehicle_specs/registry/check_receipts.py
cargo run --locked --quiet -p frankenrace-sim --example vehicle_inputs > /tmp/frankenrace-inputs.json
python3 scripts/verify-vehicle-inputs.py --challenge /tmp/frankenrace-inputs.json > /tmp/frankenrace-checks.json
diff -u evidence/vehicle-sources/runtime-checks.json /tmp/frankenrace-checks.json
python3 scripts/audit-vehicle-specs.py --car midnight-club-los-angeles/mcla_vpd_mit_eclipse_09
```

The challenge mutates wheelbase, road load, engine torque, hybrid tractive effort, stock brake-force capacity, axle-specific lift and the service-braking coefficient. It also changes a secondary reduction, substitutes first gear for every differing reverse ratio among donor and externally sourced reverse profiles, and drops a catalog ID. Each mutation must be detected. The `source_layers_by_field` table counts the effective source for each checked field, including flagged estimates of a donor’s AWD split. Original-source replays independently check identity, dimensions and units. The [instrumented comparisons](../vehicle-benchmark-references.md) and [two recorded steering replays](../stanford-replay.md) evaluate vehicle motion.
