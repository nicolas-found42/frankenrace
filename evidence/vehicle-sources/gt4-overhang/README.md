# GT4 original body overhang

The donor defines a front overhang fraction for **551 of 730** GT4 catalog bodies. The fraction divides front axle-to-nose distance by the sum of front and rear overhangs. The running gear keeps its selected length and wheelbase and uses the fraction to allocate their difference. A published exact split remains authoritative. A missing fraction keeps the existing body placement.

## Original geometry

The verified sources are the PAL SCES_517.19 GT4 disc, exact `GT4.VOL` CAR4 paths and the retained GT4_EU2560 SpecDB tables. The owned-disc replay reopens the RoFS table, checks the boot and CORE identities against the pinned extraction, verifies both stored and decoded SHA-256 for all 730 race bodies and all 730 showroom bodies, compares the restored SpecDB files with their verified original archive payloads, and checks every showroom GLB against its published digest and exact source code, file and decoded native SHA. The disc SHA in the receipt identifies the original archive inventory. The focused replay checks the exact used files and their volume entries rather than rereading unreferenced disc padding. [Carmodels GT4 extraction](https://github.com/nicolas-found42/carmodels/blob/main/games/gran-turismo-4/README.md) · [Per-body source receipts](body-geometry.json)

The race extractor uses face-referenced positions in the fitted CAR4 body ModelSet2's first two draw groups, LOD0 and the default static command branch. The existing format reader supplies primitives and matrices. The fixed-position unpack multiplies signed packed positions by the **original per-shape float**. Existing float positions retain their numeric value. PAL CORE at `0x49d3c8` loads the shape float at `+4`, then the call at `0x49d3d0` sends it to `0x49e548` for VU upload. The independent ModelSet2 implementation decodes the same float and multiplies integer positions by it. The erroneous universal Q12 factor makes the Acura CL shell about 4.86% longer and the AC Cobra shell about 33.3% longer. Original shape scales reproduce the corresponding showroom endpoints within 0.59 mm across the initial eight-body check. UVs and normals keep their own decoding. [Independent ModelSet2 implementation](https://github.com/dubrovskiy-yevhen-stakelogic/gt-2-pc/blob/main/tools/gt4import/native/gt4formats/mdls.cpp)

The native longitudinal basis faces negative Z. PAL CORE at `0x344d9c–0x344dd0` loads the physics wheelbase at `+0x18`, multiplies by 0.5 and sets sign from a signed layout byte at `+0x3c`. The showroom helper at `0x364f50–0x364f88` has the same signed rule using work `+0x618`. The original normal layout table at `0x620478` describes four wheels with direction bytes `[8,8,-8,-8]`. Thus the original model-space front axle is at negative half the wheelbase and the rear at positive half. The stock wheelbase is the native CHASSIS millimetre short `+4`, corroborated by the stock donor. The native nonstandard wheelbase/layout paths are outside the eligible cohort. [Independent showroom reconstruction](https://github.com/dubrovskiy-yevhen-stakelogic/gt-2-pc/blob/main/tools/gt4import/native/adhoc/showroom_pose.h)

VARIATION supplies independently stored positive front and rear distances from the midpoint, using consecutive original floats at `+0x18` and `+0x1c`. The original parameter builder routes these into its geometry structure. Each paint record for the exact variant was checked for agreement, including every paint on models that share a native row ID. The showroom check measures the untransformed `body` mesh from the separately sourced menu model. Static wheel nodes, unrelated tuner parts and wheel meshes are excluded. Reflection duplicate and shadow draw kinds are excluded using the same declared semantics as the showroom decoder. No geometric clipping, visual body-part labels, PNG bounds or fit to published dimensions enters the fraction. [Native parameter reconstruction](https://github.com/dubrovskiy-yevhen-stakelogic/gt-2-pc/blob/main/tools/gt4import/native/game/physics/carparams.cpp) · [Carmodels showroom limitations](https://github.com/nicolas-found42/carmodels/blob/main/research/gran-turismo-4-previews.md)

## Qualification

Each row joins the exact catalog ID, original raw eight-character model code and native spec label. The projection requires normal layout `[0,0]` from CHASSIS `+0x1f` and GENERIC_CAR `+0x13`, one unanimous paint geometry, and three original/body-derived measurements whose range at each signed endpoint is at most **10 mm**. The race body must enclose both centered axles. Its length, wheelbase and combined overhang must each agree with the active post-overlay dimensions to **50 mm**. This compatibility gate checks transfer of a geometrical split. It leaves OEM grade qualification and physical error to independent tests. For example, two cars can agree over their full length even though one bumper differs.

| Check | Result |
| --- | ---: |
| Exact race archive identities verified | 730 |
| Exact showroom archive and GLB identities verified | 730 |
| Native race LOD0 bodies decoded | 724 |
| Median largest endpoint delta, scaled race versus showroom GLB | 0.087 mm |
| Largest endpoint delta at most 1 mm, scaled race versus showroom GLB | 652 / 724 |
| Median largest endpoint delta, scaled race versus native VARIATION | 0.113 mm |
| Eligible at 1 / 5 / 10 / 25 mm three-source thresholds, with 50 mm active guard | 444 / 522 / 551 / 587 |
| Withheld at selected thresholds | 179 |

Among the withheld rows, 85 failed the three-source bound, 83 failed the active-dimension bound, six used a layout outside the normal cohort, and five otherwise-normal cars failed the strip decoder. Six total race shapes failed the topology decoder, including the alternate-layout Nike One. The six include Audi Le Mans quattro, Cadillac CIEN, Chrysler Crossfire, Mercedes-Benz SLR McLaren, Nike One 2022 and Nissan GT-R Concept TokyoShow. Their native receipts carry the explicit error. The stock 1989 R32 GT-R passes active closure but its front VARIATION endpoint differs by 12.69 mm, so it is withheld. The 1996 Evo IV GSR and 1997 Camaro Z28 Coupe pass and have rear-biased splits. The Focus RS supplies a front-biased check. The 1886 Benz's source layout is outside the normal four-wheel basis. [Per-body native data](body-geometry.json)

The independent physical panel covers 17 exact roster IDs in 15 body groups. Allocating each factory length-minus-wheelbase total using the donor split yielded 11.46 mm mean absolute error, versus 76.31 mm for an equal split and 154.78 mm with orientation reversed. The physical controls are separate from the original source and geometry checks. None supplies an individual donor fraction. [Factory and homologation controls](oem-README.md)

## Replay

The ordinary stock builder uses the compact original facts in `body-geometry.json` and independently re-evaluates the gate with the current active catalog dimensions. The optional proof replay takes an owned PAL disc and the restored sibling extraction. It verifies the source pack and regenerates the receipt in memory.

```sh
python3 -B tools/carmodels/gt4_overhang.py --disc /path/to/owned-pal-gt4.iso --check
python3 -B tools/carmodels/extract_gt_stock.py --output /tmp/gt-stock.json
cmp /tmp/gt-stock.json assets/gt_stock.json
python3 -B -m unittest discover -s tools/carmodels -p test_gt4_overhang.py
```
