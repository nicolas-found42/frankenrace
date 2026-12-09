# Gran Turismo race-modification powertrains

Frankenrace uses the stock equipment plus the purchased Racing Modification for **158** body-only GT1 assets. It uses the one shipped equipment preset for the remaining identified body, the Celica `tceer`. These are reproducible game configurations. The retail game allows different engines and gear sets to select the same body. The receipt records the selected recipe by original table and row and retains the observed competing shipped presets. [Body selection evidence](gt1-race-bodies.md) · [Powertrain receipt](gt1-race-powertrain-check.json)

## Selected equipment and alternatives

The US shop's observed instruction path installs the RACING selection, clears Lightweight and sets that part's downforce settings. It preserves the stock engine and gearbox unless the player separately installs tuning parts. The replay applies that transaction to the original default EQUIP row and requires the assembled engine samples and gearbox to match the untouched base row for all 158 paid conversions. It separately replays 30 shipped EQUIP rows for 27 of the recovered bodies. Across the 188 stock or shipped recipes, 23 bodies have different engine outputs and 25 have different gearboxes. An additional controlled replay fitted three separately priced mufflers and three gear kits for each of the 158 owners. Every owner had an offered part that changed engine output and an offered kit that changed gearing while preserving the selected body. [GTMENU part installation source analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMENU/part_install.c) · [Native data and replay inputs](gt1-race-body-check.json)

| Body | Selected original recipe | Competing result or road-car control |
|---|---|---|
| `dvpgr` Viper GTS | Default SPEC 163 plus RACING 163. 447 hp at 5,000 rpm, 493.2 lb-ft at 3,500 rpm, six gears, 3.070 final. | Shipped EQUIP 05 row 15 gives the same output but seven gears and 3.371 final. Dodge lists 450 hp at 5,200 rpm, 490 lb-ft at 3,700 rpm and a 6,200 rpm fuel shutoff for the MY1997 road GTS. [Dodge brochure](https://xr793.com/wp-content/uploads/2017/01/1997-Dodge.pdf#page=4) · [Dodge T-56 service information](https://charm.li/Dodge%20and%20Ram/1997/Viper%20GTS%20V10-488%208.0L/Repair%20and%20Diagnosis/Transmission%20and%20Drivetrain/Manual%20Transmission%2FTransaxle/Description%20and%20Operation/General%20Information/) |
| `hinsr` Acura Integra GS-R | Default equipment plus RACING 100. 174 hp at 7,500 rpm, 128.7 lb-ft at 6,000 rpm, five gears, 4.400 final. | Acura lists 170 hp at 7,600 rpm and 128 lb-ft at 6,200 rpm. All five gearbox ratios, reverse and the final drive agree. [Acura GS-R factory specifications](https://acuranews.com/en-US/releases/release-6283b2b02a3a80cc1e0b08004c34ca11-1995-acura-integra-specifications) |
| `n-00r` Nismo 400R | Default equipment plus RACING 64. 417 hp, five gears, 4.111 final. | Shipped EQUIP 05 row 4 gives 476 hp, six gears and 4.292 final. [Exact recipes](gt1-race-powertrain-check.json) |
| `tceer` Toyota Celica GT-FOUR | Shipped EQUIP 12 row 2. SPEC 178 uses RACING 6 from a different base owner. 447 hp at 6,500 rpm, six gears, 4.474 final. | This archive resolves from one shipped competition preset and has no matching paid RACING recipe. The published Japanese street ST205 rating is 255 PS. [Toyota ST205 launch release](https://global.toyota/en/detail/7856970) |

The 116 two-wheel-drive rows use the native driven axle. The 43 verified AWD rows use the existing equal front/rear estimate and carry the explicit estimated-fraction flag. The original distinguishes front-biased, rear-biased and active AWD modes. The nominal split slot can contain zero in an AWD configuration, and this adapter does not interpret it as a two-wheel-drive result. `a-odn` and `c-67n` still have no resolved equipment recipe.

## Dyno units and operating limit

Both GTMAIN and GTMENU produce the same US chart readings for each selected assembly. The verifier reproduces the native integer power and torque formulas at the plotted RPMs and the reported peak RPMs. US code converts the power channel by multiplying the intermediate PS reading by 1,000 and dividing by 1,014 before integer display. The road-test conversion uses one mechanical hp = 0.74569987 kW. The torque conversion multiplies the US chart's integer tenths of lb-ft by 0.13558179 N·m. These are independently rounded output channels. At indicated peak-power RPM, deriving power directly from converted torque gives 0.64–3.54% more than the US power channel across the selected recipes. The 1.38697% PS/hp unit difference alone does not explain that range. The native coefficients differ from exact SI relationships by about 0.5% before the integer steps, which also discard fractional intermediate values. [US dyno computation analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/engine_torque_curve.c) · [US display unit strings](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMENU/is_special_race_car.c)

GT1's sampled chart spans 1,000–8,500 rpm on these configurations. The two native evaluators agree at the chart knots, the exact torque and power peak RPMs and the low-speed probes at 600 and 850 rpm. The first three points have the same torque on each row. The dataset preserves those observed values. Frankenrace applies its existing engine torque and power ceilings to interpolated torque. Its power ceiling clips 303 stored knots across the 159 rows, including the last point for `h-vrr`, `hcvrr`, `hderr` and `hinrr`. The reported torque peak remains attainable on every row. The static map represents steady engine torque. Turbo spool, native gearing logic and race transients are outside this input transfer.

GTMAIN's race physics constructor at `0x8004eff8` loads the configured limit from SPEC byte `0x32` into live car state. The original torque function at `0x80067570` produces positive shaft torque at 8,499 rpm, engine braking only at 8,500 and 8,501 rpm, and restores positive torque below 8,000 rpm. All 159 selected recipes pass. For `dvpgr` the outputs in native units are +1,093, −1,416, −1,416, −1,333 and +1,230 at 8,499, 8,500, 8,501, 8,000 and 7,999 rpm. Mutating only the loaded Viper limit byte to 62 moves the cutoff to 6,200 and reactivation below 5,700 rpm. This controlled component replay implements the GTE leading-zero read used by an unrelated constructor square root. Frankenrace imports the 8,500 rpm threshold but retains its own shift scheduler and overrun response. [GT1 torque and shift logic analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_engine_torque.c) · [Pinned replay](gt1-race-powertrain-check.json)

## Matched Frankenrace runs

Both variants used the same solver and chassis profiles. The only change was the selected donor powertrain. The 120 Hz and 240 Hz runs agreed to 0.000002 s and 0.00005 mph for the shown timing and terminal metrics across both variants. Five no-change controls returned identical benchmark JSON between variants at each rate. They covered unresolved `a-odn` and `c-67n`, directly registered race assets `a-a7r` and `d-pgr`, and the directly registered road Viper `dvpgn`.

| Body | Class / selected powertrain 0–60 mph | Class / selected powertrain terminal speed |
|---|---:|---:|
| `a-emr` | 5.323 / 7.128 s | 166.14 / 118.56 mph |
| `hinsr` | 5.342 / 6.916 s | 166.20 / 144.44 mph |
| `dvpgr` | 5.300 / 4.751 s | 166.03 / 193.07 mph |
| `n-00r` | 5.396 / 3.473 s | 166.08 / 182.98 mph |
| `tceer` | 5.308 / 3.897 s | 166.15 / 173.63 mph |

These are solver predictions. No original GT1 full-race traces or road-car tests of the game-specific modifications were used to validate acceleration or terminal speed.

## Stock controls and limiter behavior in the solver

A separate original-executable replay selected default EQUIP for the direct GT1 C4 Grand Sport, C4 Coupe and Viper GTS (SPEC 167, 168 and 163). In the original race torque routine all three use **8500 rpm cutoff and resume strictly below 8000 rpm**. The Grand Sport supplies +816 native shaft-torque units at 8499 rpm, −1416 at cutoff, −1333 at 8000, and +929 at 7999. Viper supplies +1093, −1416, −1333 and +1230 respectively. The latch sets even with the accelerator released. Reapplying the accelerator in the cut band leaves the engine braking at the full overrun term until re-enable. [GT1 torque routine analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_engine_torque.c#L64-L77)

The street data give different thresholds. Chevrolet specifies 6300 rpm redline and about 6400 fuel shutoff for the MY1996 LT4. Dodge specifies 6000 rpm redline and 6200 fuel shutoff for the MY1997 GTS. Neither source specifies re-enable. Using the game cutoff as a street engine limit would also move the automatic results away from the period tests. The no-donor-cutoff Grand Sport terminal prediction is 174.03 mph and the native-cut setting is 177.05 mph, against a drag-limited 168 mph for the Z51-equipped test car. The stock Viper predictions are 182.85 and 193.69 mph, against the 1996 GTS test's 177 mph. Differences in aero, gearing and tested configuration also enter those comparisons. [Chevrolet redline specification](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1996-Chevrolet-Corvette.pdf#page=46) · [Chevrolet owner’s manual](https://www.dezosmanuals.com/wp-content/uploads/2021/07/1996-Chevrolet-Corvette.pdf#page=117) · [Dodge GTS specification](https://xr793.com/wp-content/uploads/2017/01/1997-Dodge.pdf#page=4) · [Grand Sport test](https://www.caranddriver.com/reviews/a45192191/1996-chevrolet-corvette-grand-sport-archive-test/) · [Viper GTS test](https://www.caranddriver.com/reviews/comparison-test/a15141362/car-vs-bike-dodge-viper-gts-vs-yamaha-yzf1000r-comparison-test/)

In an isolated chassis-model test, holding third gear at full throttle with the native pair produces an 8.35–8.37 mph oscillation band for C4 and 9.40–9.41 mph for Viper across 60, 120, 240 and 480 Hz. The scratch latch keeps the existing simulator engine-braking estimate. Importing the original stronger drag during cutoff changes the cycle duration with little effect on its extrema. Substituting each street cutoff alone and re-enabling at the same threshold creates thousands of timestep-dependent cut events. These results support retaining the smooth fallback for physical profiles without a documented resume behavior.

At 120 and 240 Hz the scratch latch leaves all 159 GT1 recipe acceleration results identical to the 8500 rpm taper at displayed precision, and leaves terminal behavior unchanged for 158 recipes. The short-geared Celica preset tceer reaches cutoff 28 times in 180 s. Its 240 Hz peak is 173.05 mph and the final window spans 9.85 mph, versus a stable 173.63 mph with the taper. The current terminal benchmark requires successive windows to stay within 1 mph and would return a time limit for that case. The experiment leaves the production taper in place.

## Reproduce

To repeat the A/B comparison, use the same checkout and build the vehicle test with the chassis-only donor asset from commit `d52be22`, then with the donor asset containing the pinned powertrains. Run `vehicle_test --top-speed --car gran-turismo/gt_simulation_dvpgr` from each build with `--dt 0.008333333333333333` and `--dt 0.004166666666666667`. The same command takes the other asset IDs shown above.

The normal extractor checks each pinned powertrain recipe against the original CARINF equipment and archive identity and reads the pinned numeric samples. Run the optional owned-disc replay to recompute the dyno units, gears and race torque cutoff from the original routines.

```sh
python3 -O tools/carmodels/extract_gt_stock.py --output /tmp/frankenrace-gt-stock.json
cmp /tmp/frankenrace-gt-stock.json assets/gt_stock.json
python3 -m unittest discover -s tools/carmodels
uv run --with 'unicorn==2.1.4' python3 -B tools/carmodels/check_gt1_race_powertrain.py \
  --disc "$GT1_US_REV1_DISC" --unpacker "$GT1_PSLZ_UNPACKER"
```
