# GT1 body overhang relative to the original axles

The donor adds a longitudinal overhang split to **322 of 339** Gran Turismo bodies. It keeps the active wheelbase and length. The optional front_overhang_fraction is the original model's front axle-to-nose distance divided by the sum of its front and rear overhangs. The tagged source, **GT1 original render body LOD0 and CAR wheel anchors**, describes game geometry. An exact factory value has priority. An absent point retains the existing center convention. Even an explicit 0.5 has meaning because it places the body midpoint halfway between the axles.

## Original archive and coordinate basis

The source is the exact regional Simulation-body day/night pair in the restored US Rev 1 CAR.DAT. The disc and CAR.DAT SHA-256 digests are in the receipt. The generator reads the exact catalog code and both asset manifests, checks filename, original archive role, ordinal uniqueness, decoded size and local SHA-256, then parses both native bodies. The optional original-disc replay re-read CAR.DAT directly and verified **678 of 678** stored and decoded payload hashes at their original archive ordinals. [Pinned GT1 revision and build identities](../gt1-race-bodies.md), [geometry receipt](comparison.json).

GTMAIN at 0x8007144c and GTMENU at 0x80033860 consume four signed wheel anchors, beginning at CAR +0x10 with an 8-byte stride. GTMAIN at 0x80071554–0x8007155c loads the signed X, Y and Z members and adds the half-wheel-width correction to X at 0x80071574. The Z member stays on the original longitudinal coordinate. The native anchors are Q12 in metres. Body vertices use signed local coordinates * 2^(lod_scale−16) / 4096. The imported body parser reflects Z for drawing, and the probe reverses that reflection so the largest original Z is the nose. The 1996 C4 coupe control has longitudinal wheel words 5004, 5004, −5004, −5004. They yield a 2443.359 mm wheelbase and 1057.617 / 1038.086 mm front/rear overhangs. The original GM sheet reports 2444 and 1056 / 1035 mm. [Native C4 factory comparison](oem-controls.json), [native wheel conversion evidence](https://github.com/nicolas-found42/carmodels/blob/main/research/gran-turismo-wheels.md).

The extractor measures only face-referenced vertices of the exact fitted body at LOD0. It does not add wheel meshes, shadow mesh, nearby archive parts, optional tuner bumpers or wings, or parts inferred from cosmetic labels. A spoiler or bumper already baked into that exact body remains part of its geometric extent. The original body mesh does not identify an independently removable spoiler, so the probe makes no claim about the detached road shell beneath it. Racing Modification keeps its own body ordinal, including its own nose geometry. All 339 day/night endpoint and wheel-anchor records agree. Coarser body LODs can move an endpoint by 280.273 mm and are unsuitable as a substitute for LOD0.

## Qualification

Identity comes from the original regional asset code and body ordinal. Positive longitudinal spans, signed axle order and arithmetic closure are checked first. The model's mesh length, wheelbase and combined overhang must each differ by at most 50 mm from the respective active dimensions after donor, bulk and published overlays. This is an empirical transfer guard. It does not bound physical error, qualify an OEM alias, or certify the neutral bumper shape for a road or race class. Large conflicts such as the DB7 bodies (132 mm length discrepancy) and one Integra Type-R (146 mm length, 55 mm wheelbase) keep the previous center behavior. A factory override can supply a separate exact split, as on a body held by this donor guard.

Seven independent road-body controls compare exact factory or manufacturer homologation dimensions in the original units. Nine negative pairings exercise variant, road/race and market differences. Four comparably shaped repeats or unqualified variants do not enter the independent denominator. Normalized donor geometry estimates the overhang split over the manufacturer total, holding that total constant for all methods. Equal split is an axle-midpoint reference. The runtime's existing absent-data center is relative to the center of gravity, whose physical position is outside this panel. [Factory and falsification sources](oem-controls.json), [panel replay and per-car errors](comparison.json).

| Transfer guard | Donor fleet eligible | Positive controls retained | Normalized MAE | Equal split MAE | False OEM aliases surviving geometry alone |
| --- | ---: | ---: | ---: | ---: | ---: |
| 25 mm | 275/339 | 3/7 | 6.40 mm | 21.83 mm | 6/9 |
| 50 mm | 322/339 | 6/7 | 13.86 mm | 48.40 mm | 8/9 |
| 75 mm | 334/339 | 7/7 | 15.08 mm | 59.63 mm | 8/9 |

On the full independent panel the raw bumper-to-axle MAE is **18.15 mm**, normalized MAE **15.08 mm**, and equal-split MAE **59.63 mm** over 14 extents. The normalized method improves all seven cases on that comparison. Swapping front and rear yields **116.29 mm** MAE. The 50 mm rule keeps six controls while withholding the original Viper GTS donor shape that disagrees with the active length by 60.83 mm. Applying the 1996 Corvette street split as a family alias to its Racing Modification would shift the render-derived front extent by 38.88 mm at the same active total. The exact join blocks all nine false OEM aliases regardless of closure. That rule still permits a negative-control body to contribute its own exact original render geometry when its own dimensions close.

## Reproduction

Use the restored local carmodels checkout with the stock donor extractor. No game binaries or original models are required in this repository. To check raw archive provenance, pass the path of an owned US Rev 1 disc to the comparison tool with --disc.

```sh
python3 -BO tools/carmodels/extract_gt_stock.py \
  --output /tmp/gt-stock.json --gt1-overhang-receipt /tmp/gt1-overhang-full.json
python3 -BO tools/carmodels/check_gt1_overhang.py \
  --receipt /tmp/gt1-overhang-full.json > /tmp/gt1-overhang-comparison.json
cmp /tmp/gt-stock.json assets/gt_stock.json
cmp /tmp/gt1-overhang-comparison.json evidence/vehicle-sources/gt1-overhang/comparison.json
python3 -B -m unittest discover -s tools/carmodels -p test_gt1_overhang.py -v
```

## Authored factory overrides

Seven stock profiles use the front share calculated directly from the identified manufacturer's front and rear overhangs. The three Chevrolet records use their exact production-body specifications. The 30th Anniversary Z28 designation identifies MY1997. The four other records use the original manufacturer submissions for the named production bodies, including the 1989 BNR32 road-based homologation that became effective in March 1990. FIA article 209 supplies front and rear overhang for those four cars. The links for the exact source pages are in the [OEM controls](oem-controls.json).

| GT1 suffix | Factory front share | Effective projection error front / rear |
|---|---:|---:|
| `ccrcn`, 1996 Corvette C4 coupe | 0.505021521 | 0 / 0 mm |
| `cc67n`, 1967 Corvette 427 coupe | 0.413748379 | +0.27 / +0.39 mm |
| `c_30n`, 1997 Camaro Z28 30th Anniversary | 0.491033305 | +1.47 / +1.53 mm |
| `nr02n`, 1989 Skyline GT-R BNR32 | 0.492227979 | 0 / 0 mm |
| `mlnnn`, Lancer Evolution IV GSR CN9A | 0.478021978 | 0 / 0 mm |
| `sipzn`, 1994 Impreza WRX Sedan GC8 | 0.480769231 | 0 / 0 mm |
| `dvpgn`, 1996 Viper GTS production coupe | 0.437866928 | +0.44 / +0.56 mm |

Projection error compares the factory distances with runtime allocation over the active `length_m - wheelbase_m`. The C2 uses retained millimeter-rounded inputs for dimensions originally printed in inches. The active Camaro length and wheelbase differ from AAMA by +2 and −1 mm. The Viper retains its existing wheelbase, 1 mm shorter than the original sheet. All three preserve the existing dimensions, with a maximum per-end projection difference of 1.53 mm. The Viper gets its exact production fraction independently of its conflicting native render dimensions. The geometry indicates the axle-relative body midpoint only. Any center-of-mass offset continues to depend on the active front weight, for which this work supplies no new estimate.

The authorship checker recomputes the fraction from the original units, verifies exact catalog ID, year and variant label, checks the distinct authored and effective provenance, and checks active envelope closure. It prevents the nine negative controls and four shared or unqualified bodies from taking the reviewed sources. Values enter through the authored layer and the bulk compiler output stays byte-identical.

```sh
cargo run --locked -q -p frankenrace-sim --example vehicle_inputs > /tmp/gt1-live-overhangs.json
python3 -B tools/vehicle_specs/check_oem_overhangs.py --effective /tmp/gt1-live-overhangs.json
python3 -B tools/vehicle_specs/compile_profiles.py --check
```
