# GT1 and GT4 stock steering audit

The games' steering limits are verified behavior for the original controllers. Their limited variation and systematic errors against physical road vehicles give no basis for applying them as physical rack limits across this catalog.

## Native evidence

The catalog includes 339 GT1 and 730 GT4 entries. The audit resolves 336 GT1 IDs and all 730 GT4 IDs. GT1 covers 177 direct SPEC IDs and 159 body-only IDs across 803 shipped-equipment and 158 shop racing-modification recipes. Three codes have no resolved original recipe in this run (a-odn, c-67n, tceen). The exact database and executable checksums are in [native execution receipt](gt-steering-check.json).

- GT1 US Rev 1 builds the angle curve in the original 0x8004eff8 constructor from active SPEC knot count byte +0x44, six speed bytes (+0x45…+0x4a, multiplied by 128) and six angle bytes (+0x4b…+0x50, multiplied by 4096 and integer-divided by 1800). Original player control 0x80065488 reads the curve against positive forward speed using 0x80067d10. Nonpositive speed uses the first knot. Full-scale analog ±4096 reaches the actual angle clamp; tire physics indexes sin and cos with that same angle modulo 4096. Signed velocity is Q12 m/s and an angle turn is 4096 units. [Constructor source](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_physics_reset.c#L569) · [Player control](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_update_time_step.c#L920) · [Tire physics](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/tire_slip_physics.c#L1464) · [Speed conversion](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_collision.c#L40)
- Every GT1 zero-speed result is 580/4096 turn = **50.97656°**. Two full curves occur with first speed knot 0 or 512 and otherwise identical values. The common configuration gives 539 angular units at +1 m/s. For the stock Viper, mutating the original first angle byte from 255 to 150 changes stationary actual angle from 580 to 341 units (29.9707°). Changing the high node leaves rest angle unchanged and changes actual angle at +64 m/s from 45 to 144 units. Analog half input in the Viper gives 145 units in the ordinary squared response or 497 in its alternate response. The test controls zero tire slip and does not extend to high-slip countersteering or full native chassis behavior.
- GT4 PAL stock links all vehicles exactly through GENERIC_CAR → DEFAULT_PARTS → STEER. Original SCUS-97328 CORE 0x4419e0 copies byte 37 to expanded +0x28, 0x362688…0x3626c4 writes cap radians to CarData +0x54, and 0x360488…0x3604fc builds three six-knot curves from km/h and fifth-degree bytes. The 728 ordinary cars share a **40°** virtual cap; Toyota MTRC uses **38°** and Auto Union V16 Type C Streamline **8°**. Their raw curve all starts at about **51°**, so reading its first angle byte gives the wrong hard cap. The original controller applies speed and response mode before the wheel map with Ackermann-like correction, compliance and possible rear steer. For the shared part, all 36 knot values and the cap match the separately executed unmodified M3 Play! constructor bit-for-bit. The replay pins the separate native constructor fixture by SHA-256.

## Physical comparison

For front steer, the equivalent angle is atan2(L, sqrt(R²−L²)−t/2), using wheelbase L, front track t and outer front tire-center radius R. No width is added to a tire-center comparator. A curb or wall figure requires a different envelope convention. [Japanese turning test procedure](https://www.naltec.go.jp/publication/regulation/gtg5d20000000fht-att/gtg5d20000000g4o.pdf#page=1) · [JAMA convention](https://blog.jama.or.jp/?p=9542)

The isolated production-solver tests follow a full circle at 1 m/s at 120/240 Hz in both directions. Outer front tire-center radii are metres. Maximum left/right/timestep spread is below 0.000002 m. The OEM-derived input reuses the source radius, so this column verifies the geometry through the solver. It does not validate a previously withheld radius.

| Physical grade | OEM radius | Generic 0.46 rad | Donor rest cap | Donor at 1 m/s | OEM-derived |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mazda Eunos Roadster ’89 Normal NA6CE, GT1 an16n | 4.600 | 5.743 | 3.411 | 3.599 | 4.605 |
| Honda S2000 ’99 JDM GH-AP1, GT4 hond0049 | 5.400 | 6.077 | 4.329 | 4.329 | 5.404 |
| Toyota ist 1.5S, GT4 toyt0024 | 5.300 | 5.978 | 4.261 | 4.261 | 5.284 |
| Toyota Voltz S, GT4 toyt0050 | 5.400 | 6.520 | 4.640 | 4.640 | 5.384 |
| Toyota Prius G Touring, GT4 toyt0008 | 5.100 | 6.739 | 4.790 | 4.790 | 5.086 |

The Toyotas have production authored steering values already. The shared native input tightens every circle below its target. Absolute error has mixed movement compared with the loose generic baseline. MAE here is 1.052 m for the fallback, 0.874 m for donor rest, 0.836 m for donor at creep and 0.011 m for geometry projected from these same targets. A five-model geometry comparison using the [Ford GT](https://autocatalogarchive.com/wp-content/uploads/2016/09/Ford-GT-2005-USA.pdf#page=2), [BMW E46 M3](https://www.press.bmwgroup.com/italy/article/attachment/T0082320IT/125300#page=10), [Honda NSX Type R](https://www.honda.co.jp/factbook/auto/nsx-r/200205/11.html), [Acura NSX](https://acuranews.com/en-US/releases/1991-acura-nsx-specifications), and [Honda Civic Type R](https://www.honda.co.jp/factbook/auto/civic-r/200110/08.html) reported worsening tire-center diameter MAE from 1.598 to 2.209 m using the donor hard cap. Neither panel is a representative fleet sample. [Toyota source receipt](toyota/STEERING.md)

Factory geometry candidates are **0.5293393223 rad** for the 1999 GH-AP1 S2000 (L=2.400, t=1.470, R=5.4 m) and **0.6013428292 rad** for the 1989 E-NA6CE Eunos Roadster (L=2.265, t=1.405, R=4.6 m). The Honda donor matches exact JDM rating, dimensions and 6MT. The Mazda donor matches launch year, normal grade, wheelbase, track, power/torque ratings, all gears and final drive. Donor length 3.955 vs brochure 3.970 m and donor mass 980 vs brochure 940/970 kg are identity caveats. Independent U.S. factory service angles approximate a 4.566 m tire-center radius, and the period U.S. curb radius of 4.663 m is consistent after adding approximate half section width. These are cross-market corroboration for the Eunos. [Honda 1999 launch fact book](https://www.honda.co.jp/factbook/auto/s2000/199904/050.html) · [Mazda July 1989 factory brochure](https://atelier-nii.com/cars/rs_catalog/jp/1989_07jp_Roadster_brochure.pdf#page=6) · [Mazda service angles](https://workshop-manuals.com/mazda/mx5_na_1990/suspension/pre_inspection_and_front_wheel_alignment/wheel_alignment/) · [Mazda USA curb specification](https://www.motorologist.com/wp-content/uploads/1990-Mazda-Miata-MX5-brochure.pdf#page=9)

The U.S. Acura GS-R coupe published 10.6 m wheel-to-wheel diameter with no explicit center/edge procedure. Wheelbase and front track match GT1 hinsn. Under a center-path assumption its equivalent lock is 0.582929 rad and runtime gives 5.285 m. Generic and GT1 static give 6.436 and 3.813 m. This convention-sensitive row stays outside the aggregate. [Acura factory 1997 specification](https://acuranews.com/en-US/releases/release-1656ba0b4a4b69cbcbd1e0004c34c9a8-1997-acura-integra-specifications) · [GT1 exact regional grade verification](gt1-axle-load.md)

No verified physical full-lock values were identified here for the two special GT4 parts. They are valid options for a hypothetical historical input mode only alongside their steering behavior. This audit makes no physical profile changes.

## Reproduce

Run the following from the repository root with the pinned decompressed GTMAIN, CORE ELF and independently executed M3 constructor receipt. The program uses the existing original-game instruction runners and rejects any discrepancy with the checked-in count and numerical receipt.

```sh
uv run --no-project --with unicorn python tools/carmodels/check_gt_steering.py \
  --gt1-main /path/to/GTMAIN.EXE.img \
  --gt4-core /path/to/CORE.elf \
  --gt4-m3-fixture /path/to/m3-native-constructor.json --check
```

The isolated turning comparison extends the [repository's turning test](../../crates/frankenrace-sim/examples/turning_test.rs). Before calling its per-direction circle function, substitute 0.46 rad for the fallback, the measured original-controller angle in radians for the donor cases, or the factory-derived Ackermann angle for the factory case. The verifier requires separately obtained original-game inputs.
