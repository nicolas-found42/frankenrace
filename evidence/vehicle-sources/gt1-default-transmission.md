# Gran Turismo direct-stock reverse ratios

The US Rev 1 drivetrain replay qualifies **167 of 178** directly registered GT1 donor rows for a mechanical reverse ratio. This change adds the reverse field. Forward ratios, final drive, torque curves, peak ratings and RPM limits retain their previous values. The ratios represent the game's default drivetrain and remain subject to independently sourced overrides.

## Eligibility and source

The extractor requires an exact SPEC code, one shipped EQUIP table 0 row for that SPEC and the same archive from the original body-selection rule. Without a gearbox kit, the direct SPEC supplies reverse, the seven forward slots, gear count and final drive. A fitted kit sets the count and copies the seven forward slots and final drive from the selected EQUIP record. Reverse precedes that eight-word copy and remains the base SPEC's positive word at `+0x18`. The words are ratios scaled by 1,000. The extractor admits reverse only when the selected forward count, forward slots and final drive agree with the current donor. [GT1 chassis evidence and exact retail revision](gt1-race-bodies.md) · [Matching-build gearbox dispatch](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/build_car_spec_from_parts.c)

The [verifier](../../tools/carmodels/check_gt1_default_reverse.py) executes the original body resolver, active SPEC builder and transmission builder on the **175 shipped exact default rows**. It verifies the original Q12 conversion of reverse × final drive independently of the projection. Eleven direct rows abstain. Three lack exact default EQUIP records and eight preset factory race cars have a different active forward or final-drive tuple. The seven other direct factory race presets have full tuple agreement. [Replay receipt and exclusions](gt1-default-reverse-check.json)

Runtime gearset replacement clears reverse until a compatible ratio is provided. The three external DB7 final-drive overrides therefore supersede those rows' GT1 transmission tuples. Where no compatible reverse is available, the existing fallback uses first gear. [Runtime overlay rules](../../crates/frankenrace-sim/src/vehicle.rs)

## Physical gearbox controls

| Exact stock gearbox | Prior first-gear fallback | GT1 reverse | Physical reverse |
|---|---:|---:|---:|
| Dodge Viper GTS 8.0 L 6MT | 2.660 | 2.900 | 2.900 [Dodge T-56 service manual](https://charm.li/Dodge%20and%20Ram/1997/Viper%20GTS%20V10-488%208.0L/Repair%20and%20Diagnosis/Transmission%20and%20Drivetrain/Manual%20Transmission%2FTransaxle/Description%20and%20Operation/General%20Information/) |
| Honda Integra Type R 96 spec 5MT | 3.230 | 3.000 | 3.000 [Honda Japan launch specifications](https://www.honda.co.jp/factbook/auto/INTEGRA/19950824/in95-012.html) |
| Toyota Supra RZ JZA80 6MT | 3.827 | 3.280 | 3.280 [Toyota Japanese RZ 6MT specification](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-SUPRA/199505/1000972/) |

For these three gearbox families, mean absolute ratio error falls from **0.339** to **0.000**. The Viper service table also agrees on the whole six-speed forward vector. The factory controls and exact replay measure different kinds of agreement and are both recorded. [Replay receipt](gt1-default-reverse-check.json)

## Stock torque sensitivity

Original GTMAIN and GTMENU agreed on **14,164 torque samples** spaced 100 rpm apart across the 175 default engines. The dyno output uses integer mechanical horsepower and tenths of lb-ft. It computes output from fitted parts and can disagree with the game's menu peak ratings. Fifteen defaults are factory race setups with separate road counterparts.

The 1996 Grand Sport's factory LT4 owner's-manual torque trace provides an independent shape control. Eleven points from 1,000 to 6,000 rpm were digitized and checked both as plotted and normalized to GM's tabulated 340 lb-ft. On the normalized trace, mean absolute error was **55.79 N·m** for the incumbent, **83.75 N·m** for native current-selection torque and **85.45 N·m** for the native shape scaled to the incumbent peak-torque and peak-power anchors. The as-plotted curve gives the same ordering. The plot is a period graphical specification with digitization uncertainty. The donor's 8,500 rpm maximum also differs from the actual LT4's 6,300 rpm factory redline and approximate 6,400 rpm fuel shutoff. [Chevrolet owner's manual LT4 chart, PDF p. 309](https://www.dezosmanuals.com/wp-content/uploads/2021/07/1996-Chevrolet-Corvette.pdf#page=309) · [GM technical specification, PDF p. 46](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1996-Chevrolet-Corvette.pdf#page=46) · [Chevrolet owner's manual fuel shutoff, PDF p. 117](https://www.dezosmanuals.com/wp-content/uploads/2021/07/1996-Chevrolet-Corvette.pdf#page=117)

In a 12-ID isolated sensitivity run, native torque and peaks raised mean absolute 0–60 mph error on the three instrumented controls from **0.484 s** to **0.663 s** and quarter-mile error from **0.306 s** to **0.391 s**. The anchored native shape returned **0.659 s** and **0.396 s**. Both GT1 variants improved the Corvette's 0–100 mph agreement by about 0.24 s while worsening its 0–60, quarter-mile and terminal-speed agreement. On the two cars with published terminal speeds, mean absolute error increased from **5.24 mph** to **9.94 mph** with raw native torque. Chassis, losses and forward ratio stacks stayed fixed. Period test rollout may differ from the solver's zero-rollout clock. The comparison supports the reverse-gear correction and retaining existing engine precedence. [Car and Driver Corvette Grand Sport test](https://www.caranddriver.com/reviews/a45192191/1996-chevrolet-corvette-grand-sport-archive-test/) · [MotorTrend DB7 5MT test](https://www.motortrend.com/reviews/aston-martin-db7-and-db7-volante) · [MotorTrend 1997 Viper GTS test](https://www.motortrend.com/reviews/1997-dodge-viper-gts)

## Reproduce the admitted ratios

From the Frankenrace checkout, use an owned US Rev 1 disc, the sibling `carmodels` tables and the [pinned PSLZ unpacker](https://github.com/LorenzoAlfaro/GTStaticRecomp/blob/e5d5d9417a272d9acb8dc34738008d5571aae6d8/tools/extract.py). The verifier checks input hashes and the ratios. The disc and executable bytes stay local.

```bash
python3 -O -m unittest discover -s tools/carmodels -p test_gt1_race_body.py
python3 -O tools/carmodels/extract_gt_stock.py --output /tmp/frankenrace-gt-stock.json
cmp /tmp/frankenrace-gt-stock.json assets/gt_stock.json
uv run --no-project --with 'unicorn==2.1.4' python3 -O \
  tools/carmodels/check_gt1_default_reverse.py \
  --disc "$GT1_US_REV1_DISC" --unpacker "$GT1_PSLZ_UNPACKER" \
  > /tmp/frankenrace-gt1-default-reverse.json
cmp /tmp/frankenrace-gt1-default-reverse.json evidence/vehicle-sources/gt1-default-reverse-check.json
```
