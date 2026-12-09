# GT4 stock generated forward and reverse gears

GT4 builds the stock ratios for **127 of 730** vehicles from factory settings. The extractor now reconstructs each of these forward arrays and its native reverse ratio. Of the other **603** direct-format rows, 600 use discrete slots and three use [two forward bounds for a continuously variable transmission](gt4-cvt.md). These paths give forward and reverse coverage across all **730** GT4 profiles. GT4's gearing is game evidence, with independently verified physical ratios retaining precedence. [Generated stock data](../../assets/gt_stock.json) · [Roster extractor](../../tools/carmodels/extract_gt_stock.py) · [Numeric implementation](../../tools/carmodels/gt4_generated_gears.py)

## Original stock path

The PAL SCES-51719 `GT4_EU2560` source joins `GENERIC_CAR → DEFAULT_PARTS → GEAR`, with the stock `ENGINE`, `DRIVETRAIN` and axle tire equipment resolved by their original identity keys. All 127 cases have GEAR byte 37 equal to 1. Original constructor `0x443240` checks that byte, expands the stock parts and calls `0x354ff8` with its reset argument set. The latter call builds the stock ratios before any garage tuning and writes the equipment slots consumed by the drivetrain. It uses the following inputs.

| Input | Stock database | Native use |
| --- | --- | --- |
| Gear count | GEAR byte 36 | Expanded `0x155`, with original spacing tables selected for counts clamped to 5–7. The output uses the actual count. |
| Stock speed setting | GEAR byte 40, clamped to bytes 38–39 | Equipment `0x12a`, multiplied by 10 to obtain the builder's km/h setting. This is a calibration setting rather than an assertion of achieved top speed. |
| Primary final reduction | GEAR little-endian word 28, clamped to words 24–26 | Equipment `0x128`, expanded `0x150`, in thousandths. The 127 defaults are already within their clamp ranges. |
| Engine limit | ENGINE byte 81 | Expanded `0xbd`, in hundreds of rpm. |
| Selected radius | Front and rear stock tire-size parts and DRIVETRAIN bytes 16–17 | Original `0x34bc98` selects the axle and `0x34ba30` calculates the nominal radius. FF and AWD submodes 0 and 6 select the front. The other admitted layouts select the rear. |

The builder calculates the top ratio from engine speed, selected radius, stock speed and final drive. It constructs progressively spaced lower ratios and truncates them to signed thousandths using the original bounded scalar-float arithmetic. Reverse slot zero uses integer `(3 × first + second) / 4` on the generated thousandths. The roster stores its positive magnitude and the driving code applies the direction. All 127 rows use the ordinary radius branch and primary reduction. Their counts are 3, 5, 6 or 7. The Nissan GT-R Concept LM uses transmission type 2 and retains its seven original slots. No setup slider adjustment, aftermarket gearset, garage override or event tuning enters this export. [Pinned PAL extraction inventory](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/gran-turismo-4-extraction.md) · [Pinned SpecDB decoder](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/tools/gt4_specdb.py)

## Executed controls

The archived, complete stock BMW M3 GTR ALMS constructor on the American executable provides a model-identity control. PAL GEAR row 3852, the six-speed count, stock 340 km/h setting, 3.353 final, 9000 rpm source limit and 0.3365999758 m rear radius reproduce original equipment words `[3793, 4144, 2742, 1981, 1503, 1197, 1001]`. Those are the reverse slot and the six forward slots, positive before the drivetrain adds the reverse direction. All seven little-endian words agree bit for bit. The native target SHA-256 is `e0db8fec04eec28594c9d6946567d0bd7c6b1b50177427204e054fa34fcf7804`. The executed equipment and expanded equipment hashes are `baacfdd365fd7e9440039334b21bf40f47a28c6513aa393ce92c10a744008500` and `cf842a38d73103304e2da2b9316e099adf0ea85ab6411e7118189b3bcae88bdf`. [Pinned upstream Play! revision](https://github.com/jpd002/Play-/commit/1f27232772e484bfb79364b751b84f41f4c87481)

The portable replay also checks all output gear words from 24 independently executed original numeric controls across four gear counts and six speed settings. A separate bounded R5900 interpreter fetched original opcodes and data tables from the locally retained CORE ELF (SHA-256 `7d8359eb1e4807973c96e4a01d3a3abcb0aa5c2707bf18116f376585dbad5825`). It ran original `0x354ff8`, axle selection `0x34bc98` and tire geometry `0x34ba30` with all 127 independently assembled PAL stock parameter blocks. All **854 forward and reverse words** matched the published extraction exactly, with unused slots untouched. Those runs verify the selected routines under controlled inputs. The BMW control independently executes the complete original stock equipment constructor. [Full stock opcode verifier](../../tools/carmodels/check_gt4_original_gears.py) · [Verification receipt](gt4-original-gears-check.json)

Negative tests reject an unflagged record, an auxiliary reduction in the generated path, and an unsupported transmission selector. A separate test forces two stock AWD branches to use different axle radii. [Portable native-output controls](../../tools/carmodels/test_gt4_generated_gears.py)

## Real gearbox evidence and simulator behavior

The FIA Panoz homologation gear vector is **2.733 / 2.063 / 1.684 / 1.429 / 1.217 / 1.045** with 2.800 final and 2.111 reverse. The GT4 Panoz donor generates **3.831 / 2.490 / 1.780 / 1.338 / 1.057 / 0.878** with 3.070 final and 3.495 reverse. The geometric fallback and native donor have mean absolute forward-ratio differences from the FIA vector of **17.63%** and **17.02%**, respectively. Both differ materially from the homologation sheet. The runtime retains the already authored FIA vector. A homologation sheet specifies the submitted combination. It gives no record of every race setup. [FIA Panoz GT1 form](https://historicdb.fia.com/sites/default/files/car_attachment/1601073601/homologation_form_number_4_group_g.pdf#page=5)

Mazda documents the 787B's five-speed Mazda–Porsche transmission and reverse but supplies no individual gear ratios in its public model summary. The two previous gearbox estimates on that profile are replaced together by the coherent GT4 set **3.884 / 2.430 / 1.686 / 1.242 / 0.972**, **3.800 final**, **3.520 reverse**. The other authored physical fields and five-speed identification still apply. A separate solver run with those overrides removed moved 0–60 mph from **2.934 to 3.085 s**, the quarter mile from **9.827 to 9.866 s**, and the modeled terminal speed from **205.76 to 202.87 mph**. These are model sensitivity results. [Mazda factory 787B specifications](https://www.mazda.com/en/experience/mspr/motorsports/lemans/mazda787b/)

A 127-car simulator A/B compared only the generated donor tuple against the prior generic forward/reverse fallback, holding vehicle physics and authored overrides fixed. All 127 produced paired values. Median changes were **−0.0001 s** to 60 mph, **−0.026 s** to 100 mph, **−0.043 s** over a quarter mile and **+0.010 mph** at terminal speed. Model-specific changes varied. Top speed moved by **−45.15 to +24.14 mph**. For the native M3 GTR control, the quarter mile went from **12.465 to 12.488 s**, and terminal speed from **190.03 to 192.61 mph**. This demonstrates the effect of ratio selection. The physical tests reviewed here did not provide comparable instrumented starts with verified race gearing, so these changes carry no measured accuracy claim. [Benchmark](../../crates/frankenrace-sim/examples/vehicle_test.rs) · [BMW Motorsport ALMS release](https://newsroom.bmwgroup.com/global/new-bmw-m3-gtr-unveiled-for-alms)

## Reproduce

The portable tests compare every shipped generated ratio with the digest of all 854 original outputs recorded by the independent interpreter. A scoped receipt also covers the declared gear counts, exact final drives, the three mode-1 CVT bounds and reverse ratios, and the 730 GT4 catalog IDs and variant codes used for the stock joins. The 603 flag-zero rows contribute to source coverage counts. The original opcode check does not exercise their fixed transmission ratios. Unrelated fields such as body geometry do not affect the receipt. The tests run from this checkout in the existing carmodels CI step. Full regeneration uses the sibling `carmodels` checkout or the path supplied with `--carmodels`.

```sh
python3 -B -m unittest discover -s tools/carmodels -v
python3 -B tools/carmodels/extract_gt_stock.py --output /tmp/frankenrace-gt4-recheck.json
cmp assets/gt_stock.json /tmp/frankenrace-gt4-recheck.json
```

With a local copy of the original CORE ELF and the archived emulator receipts, the independent opcode verifier rebuilds the 127 stock equipment inputs and compares every output word to the published asset. The last two arguments point to the retained emulator receipts. The portable tests above also work without these local inputs.

```sh
python3 -B tools/carmodels/check_gt4_original_gears.py \
  --elf ../granturecomp-4/analysis-inputs/CORE.elf \
  --specdb ../carmodels/games/gran-turismo-4/cars/provenance/specdb/GT4_EU2560 \
  --decoder ../carmodels/tools/gt4_specdb.py \
  --play-controls ../neural-games/car/crates/neural_racing_core/tests/fixtures/gt4_original_calibration.json \
  --m3-receipt ../neural-games/car/docs/reference/gt4/m3-native-constructor.json \
  > /tmp/frankenrace-gt4-original-gears.json
cmp /tmp/frankenrace-gt4-original-gears.json evidence/vehicle-sources/gt4-original-gears-check.json
```
