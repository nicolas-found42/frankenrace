# Default driver mass feasibility

This study used the profiles before the later Scion tC curb-mass correction. Counts and sensitivity results below refer to that input snapshot.

A nominal driver can be added to a verified unoccupied vehicle for an explicit scenario. The current comparison does not support changing the gameplay default. The tested +75 kg brings the two documented occupied road-test totals closer, but the same addition worsens several measured performance endpoints and has uneven effects across the rest of the catalog.

## Eligibility and model

The audit evaluates the active mass for all 1,262 IDs. Read each donor, compiled bulk and authored layer in solver precedence. Use each layer’s direct mass ahead of its estimate. Filter out explicit motorcycle, race and concept classes. Promote only an active direct mass with affirmative vehicle-specific unoccupied evidence, such as an OEM statement excluding occupants, an exact DIN curb figure, or a documented EU figure with the complete conventional load already subtracted. A display title, a generic showroom label, a numerical match to a real vehicle, and a matching dyno inertia assignment by themselves supply no occupancy evidence. A note about another model or test cannot qualify the active mass. [Solver precedence and operating mass](../../crates/frankenrace-sim/src/vehicle.rs) · [Source profiles](../../assets/vehicle_specs.json) · [Bulk inputs](../../assets/bulk_vehicle_specs.json)

```text
active_mass, source = last applicable mass in fallback → donor → bulk → authored
eligible = stock passenger car AND active direct mass AND supported unoccupied convention
legacy = active operating mass
gated  = legacy + (75 kg when eligible, zero otherwise)
blind  = legacy + 75 kg for every asset, as a stress test
```

| Basis from this conservative pass | IDs |
| --- | ---: |
| Affirmative unoccupied | 24 |
| Donor mass with unresolved occupancy | 955 |
| Authored direct mass with basis unqualified in this pass | 176 |
| Initial handling fallback and unresolved occupancy | 76 |
| Explicit motorcycle, race or concept class | 31 |
| Total | 1,262 |

The 24 is a lower-bound eligibility result, not an estimate of how many real cars have curb figures. Some authored Japanese and U.S. catalog masses have strong identity evidence but no reviewed definition attached to the selected number in this pass. The GT4 E90 330i is a double-counting control. Its original 1,525 kg donor value reproduces BMW's already-loaded figure, while the active 1,450 kg value explicitly removes 75 kg. Motorcycles already have a nominal rider in their operating mass, so the blind method adds a second load on top of that rider. The Mercedes 2006 caption on the S600 does not indicate the older W220. The asset’s W221 body, suffix and launch-year evidence support the 2007 U.S. model-year 221.176 source. [BMW curb and occupied reconciliation](bmw-curb-mass.md) · [2007 S 600 dealer ordering guide](https://manuals.plus/m/063d594e2e47d87941557412d8415ae45344659aaa3b8f9ab) · [Mercedes-Benz U.S. curb table](https://www.auto-brochures.com/makes/Mercedes_Benz/S-Class/Mercedes%20Benz_US%20S-Class_2007_2.pdf#page=40)

The 24 qualified IDs include 19 in GT4, three in MC3 and two in MCLA. The following source families identify the selection. IDs use the exact prefix of their source game:

- GT4 `gt4_bmw_0002`, `0006`, `0009`, `0011`, `0013`, `0014`. The authored DIN notes and period factory references establish the active unoccupied weights. The CSL and 330i have explicitly documented paired 75 kg running-order figures. [BMW audit and source links](bmw-curb-mass.md)
- GT4 `gt4_mbnz0001`, `0007`, `0008`, `0009`, `0011`, `0012`, `0013`, `0014`, `0016`, `0017`. The exact archive values include 68 kg driver and 7 kg baggage, which the active authored weights subtract. Re-adding 75 kg reproduces that reference convention. It does not define a measured 75 kg driver. [Mercedes-Benz source replay](bmw-curb-mass.md) · [Archive definition example](https://mercedes-benz-publicarchive.com/marsClassic/en/instance/ko/SL-55-AMG--R-230-E-55-ML-2001---2006.xhtml?oid=2461800)
- GT4 `gt4_acra0002`, `gt4_acra0003`, `gt4_chev0013`. The original U.S. Acura tables give curb weights for the respective drivetrain, and Chevrolet's ZR-1 source gives full fluids with no occupants or cargo. [2001 Integra Type R](https://acuranews.com/en-US/releases/2001-acura-integra-type-r-specifications) · [1991 NSX 5MT](https://acuranews.com/en-US/releases/1991-acura-nsx-specifications) · [1990 Chevrolet MVMA kit](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1990-Chevrolet-Corvette.pdf#page=199)
- MC3 `mc3_vp_ctsv_04`, `mc3_vp_d_xlr_04`, `mc3_vp_viper_03`. The Cadillacs use original U.S. base curb figures. The active Viper mass corresponds to Car and Driver’s separately labeled 3,408 lb curb value, near Dodge’s estimated 3,410 lb. It is independent of the later R&T occupied comparison. [Cadillac sources](mc3-2004-cadillac.md) · [Viper curb test](https://www.caranddriver.com/reviews/a15136532/dodge-viper-srt-10-road-test/) · [Dodge technical sheet](https://s3.amazonaws.com/chryslermedia.iconicweb.com/mediasite/attachments/FINALvipersrt10_eng.pdf#page=8)
- MCLA `mcla_vp_mbz_s600_07`, `mcla_vpd_mbz_clk63amg_08`. The U.S. factory documents have a 4,960 lb curb figure for the S 600 and explicitly distinguish the CLK's standard curb and shipping weights. [S 600 brochure](https://www.auto-brochures.com/makes/Mercedes_Benz/S-Class/Mercedes%20Benz_US%20S-Class_2007_2.pdf#page=40) · [CLK registration and license data](https://www.w124performance.com/docs/mb/other/Mercedes_2008_USA_model_specs.pdf#page=1)

75 kg is a standardized or illustrative load. Occupancy and market conventions vary. The U.S. curb definition covers the equipped vehicle and fluids. UN R154 includes a nominal 75 kg driver in its running-order definition, while the Japanese inspection rules distinguish an empty vehicle, a one-driver inspection state, and a separate 55 kg-per-person laden rating convention. Four measured, full-fuel same-family NHTSA 0→1 driver pairs span 76.17–79.84 kg, with a 2.88 kg mean absolute error for +75. That small sample supports the scale of the scenario and supplies no driver mass for a particular period test. [U.S. curb definition](https://www.govinfo.gov/content/pkg/CFR-2025-title49-vol6/pdf/CFR-2025-title49-vol6-sec571-3.pdf#page=1) · [UN R154 §§3.2.4–3.2.5](https://unece.org/sites/default/files/2024-02/R154r1am2e.pdf#page=11) · [Japan MLIT terms](https://www.mlit.go.jp/jidosha/content/S002.pdf#page=2) · [NHTSA measured inertial database](https://static.nhtsa.gov/nhtsa/downloads/NRD/Research/pre-2026/sae1999-01-1336.pdf)

## Replay and external comparisons

At 120 Hz, the 24 gated vehicles’ median simulated changes are **+0.082 s** to 60 mph, **+0.321 s** to 100 mph, **+0.133 s** quarter-mile elapsed, **−1.286 mph** final-66-ft average trap, **+0.046 ft** 60–0 and **+0.00002 g** on the 200-ft skidpad. No gated endpoint became unreachable. Under the blind method the 955 unresolved donor IDs have +0.178 s median and up to +6.19 s absolute change to 60 among 950 paired results. Four assets that reached 100 mph within the baseline benchmark horizon failed to reach it with the blind load. These are simulation sensitivities. There is no independent performance target for most of these IDs.

| Documented test and observable | Publisher | Legacy | +75 kg gated | At published test total |
| --- | ---: | ---: | ---: | ---: |
| Viper mass (kg) | 1,632.93 | 1,545.84 | 1,620.84 | 1,632.93 |
| Viper 100–0 mph (ft) | 290 | 308.27 | 308.64 | 308.69 |
| XLR mass (kg) | 1,741.79 | 1,654.00 | 1,729.00 | 1,741.79 |
| XLR 0–60 mph (s) | 5.60 | 5.894 | 6.050 | 6.078 |
| XLR 0–100 mph (s) | 13.30 | 12.351 | 12.788 | 12.863 |
| XLR quarter mile (s) | 14.00 | 14.236 | 14.417 | 14.449 |
| XLR 60–0 mph (ft) | 122 | 117.31 | 117.42 | 117.44 |
| XLR 200-ft skidpad (g) | 0.880 | 0.9652 | 0.9654 | 0.9654 |

The XLR panel lists distinct 3,660 lb curb and 3,840 lb test weights and a 48/52 split with driver, but does not specify the fuel or instrument load. Its acceleration procedure uses a 2,500 rpm brake-torque launch and the panel reports heavy wind. Replaying its total plus the published front fraction yields 5.953 s to 60, 12.739 s to 100, 14.366 s elapsed, 117.44 ft braking and 0.9648 g. The Viper’s 290 ft comes from the braking segment of a combined 0–100–0 test. The panel does not separately report driver, fuel and instrumentation masses. These panels were used to evaluate the load assumption after eligibility. The XLR speed rows are additional readings from its original test panel and are not production references from this experiment. [XLR original panel](https://www.xlr-net.com/specs/2004/RT_2004-Cadillac-XLR_data.pdf#page=1) · [Viper original test, PDF p. 4](https://www.derekspratt.com/PDFs/Automotive/Other/Road%20%26%20Track%20-%200-100-0%20Comparo%20-%20August%202003.pdf#page=4) · [Existing test-load manifest](../../tools/vehicle_specs/road_tests/test_loads.json)

Two controls expose different limitations. The unknown-basis C4 Grand Sport has an estimated R&T mass and is left unchanged by the gate. Blind +75 worsens its 0–60 residual from +0.219 to +0.360 s while narrowing the 0–100 residual from −1.591 to −1.176 s. For the gated CSL the 0–200 km/h estimate comes closer to Sport Auto, from 15.097 to 15.658 s against 16.7 s, but its 1,460 kg simulated total overshoots the reported 1,421 kg specimen mass by 39 kg. Using the specimen mass gives 15.360 s. Its occupancy breakdown is unstated. Across all replayed conditions and these four panels, the largest 120–240 Hz differences were 0.000002 s, 0.00028 ft, 0.000084 mph and below 0.000001 g. [C4 original estimates](https://www.roadandtrack.com/new-cars/reviews/a9823/1996-chevrolet-corvette-grand-sport/) · [CSL Sport Auto test and limitations](bmw-aerodynamics.md)

## Transfer boundary

A separate driver input becomes physical when it has a documented mass and placement for the scenario. Applying the current payload flag changes body mass and the mass-scaled yaw estimate while keeping the static axle fraction, CG height, and fixed coastdown coefficients. A rigid point mass at a known seat would change CG and the yaw inertia by the parallel-axis formula. Independent van tests support that method for verified placements, but a seat H-point alone does not establish an occupant CG, and the current passenger-car road-test controls provide no same-specimen seat CG. The XLR’s published with-driver axle fraction supports replaying its loaded longitudinal CG, but cannot identify the driver position or yaw inertia from weight alone. Use the existing test-specific absolute mass and measured front fraction where available. These checks support a documented sensitivity and leave the production catalog and gameplay behavior unchanged. [Classical mass and inertia combination](https://ocw.mit.edu/courses/16-07-dynamics-fall-2009/befffaf20475c1a379c3ac52e91a78cb_MIT16_07F09_Lec21.pdf#page=9) · [NHTSA loaded van mass properties and steering](https://rosap.ntl.bts.gov/view/dot/16484) · [Benchmark controls](../../crates/frankenrace-sim/examples/vehicle_test.rs)

Reproduce the paired benchmark inputs from the repository root. The gated result takes the blind run for the 24 listed IDs and the legacy run for every other ID. For documented road tests, use the exact catalog ID and pass `--test-mass-kg` and, if measured, `--test-front-fraction` on separate runs at 120 and 240 Hz.

```sh
cargo build --release -p frankenrace-sim --example vehicle_test
target/release/examples/vehicle_test --all > /tmp/frankenrace-driver-legacy.json
target/release/examples/vehicle_test --all --payload-kg 75 > /tmp/frankenrace-driver-blind.json
target/release/examples/vehicle_test --car midnight-club-3-remix/mc3_vp_d_xlr_04 \
  --test-mass-kg 1741.7947008 --test-front-fraction 0.48
target/release/examples/vehicle_test --car midnight-club-3-remix/mc3_vp_viper_03 \
  --test-mass-kg 1632.932532
```
