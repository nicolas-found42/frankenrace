# Midnight Club body overhang relative to the original axles

The donor supplies **53 stock MC3 overhang fractions**. Five exact factory MC3 profiles take precedence over donor geometry when both exist. The MCLA addition is the exact factory profile for the standard S600. The simulator keeps its selected length, wheelbase, width and mass. It applies the overhang fraction only to the difference between length and wheelbase to place the exterior relative to the axles. The runtime audit across all 158 Midnight Club entries found **50 active original MC3 splits, five factory MC3 splits and one factory MCLA split**.

## Native geometry and admission

Both original model frames point forward along negative Z. The extractor joins the exact vehicle code to its pinned high-LOD stock model and reads the native neutral axle anchors. It rejects opposed axle-side errors and left/right longitudinal disagreement beyond 1 mm. It measures face-indexed vertices through their neutral part transforms and excludes wheels, suspension arms and dormant effects. To verify the extrema, it checks the original PCK resources and the VIF packets at their recorded offsets, reconstructs the signed vertex coordinates with their original scale words, and checks the extremum-bearing part nodes against the native skeleton transforms. The fleet probe verified all 156 such MC3 nodes. [Original MC3 high-LOD source assembly](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/midnight-club-3-remix-previews.md), [signed coordinates and active dimensions for all 53 admitted records](mc3-projection.json).

The fleet probe measured 78 of 94 MC3 entries. Fifteen motorcycles and the staggered 1966 DeVille front axle are outside this symmetrical car-body model. The original model length, axle spacing and total overhang must each fall within 50 mm of the selected dimensions after bulk and authored overlays. This is a shape compatibility screen. The active length and wheelbase can come from the same original source, so passing it is no guarantee of production-car accuracy. The guard and source exclusions admit 53 MC3 bodies. It excludes the two G-Class bodies whose spoiler-labelled attachment defines the tail 256 mm beyond nearby panels, and it cannot borrow a factory overhang from the standard Impala for a police body that happens to pass the dimensional screen. [Factory controls and identity rejects](oem-controls.json), [full pilot comparison](comparison.json).

For MCLA the fleet probe measured 60 four-wheel bodies from the original LOD0 XRSC resources. It checked 176 exact original asset records, including all 64 roster body resources, and confirmed all 120 indexed extrema against the raw geometry and pinned neutral transforms. The separate stock bumpers furnish both longitudinal extremes on 51 of the 60 bodies. The source body shell alone does not contain those panels. MCLA yields 43 original rendered shapes after the same guard and configuration exclusions. Just one exact factory control passes that guard, so the production addition uses the standard S600 factory drawing. The S600 DUB package has its own bumpers and is held. [MCLA original stock component assembly](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/midnight-club-los-angeles-previews.md), [factory edition controls and configuration negatives](comparison.json).

## Factory comparisons

All values are mean absolute error in millimetres per extent. The eight platform-specific references cover six independently documented body families. The 1970 Chevelle and 1964 Impala each appear in both games and share their factory measurement. The equal-axle baseline halves the factory total overhang, while the existing CG-centred baseline uses the active load split and active geometry. Normalized donor uses the original axle-to-body fraction with the active total overhang. [Per-end and per-configuration errors](comparison.json).

| Control cohort | Cars | Raw game geometry | Normalized donor | Equal axle split | Current CG-centred |
| --- | ---: | ---: | ---: | ---: | ---: |
| MC3, all factory references | 5 | 35.18 | 20.43 | 185.48 | 262.90 |
| MC3, retained by the 50 mm guard | 3 | 19.84 | 12.56 | 143.59 | 198.63 |
| MCLA, all factory references | 3 | 51.00 | 22.94 | 196.43 | 256.64 |
| MCLA, retained by the 50 mm guard | 1 | 3.44 | 1.35 | 151.13 | 214.43 |

The broader MCLA sample improves on average after normalization. Its front MAE rises from 19.00 to 23.12 mm while the rear decreases from 83.00 to 22.76 mm. Both MCLA classic Chevrolet controls remain outside the game-geometry transfer gate due to substantial differences in length and wheelbase. The factory MC3 Chevelle and Impala controls identify the conventional production body and stock bumpers independently. For the six factory overrides, the current published length and wheelbase already agree with that factory body, and the resulting bumper-to-axle projections are within **1.55 mm** of the original dimensions. The US S600 is the ordinary 2007 factory configuration sold from 2006, matching the native standard code rather than the DUB package. No width or weight is inferred from these overhang measurements. [Authored-field receipt and source-PDF hashes](oem-admission.json), [US Mercedes-Benz S-Class factory diagram](https://www.auto-brochures.com/makes/Mercedes_Benz/S-Class/Mercedes%20Benz_US%20S-Class_2007_2.pdf#page=43).

## Reproduction

Run with the pinned local sibling carmodels extraction. The generated receipt stores only numerical geometry, model identity and source digests. The carmodels test suite verifies all 53 ratios and their signed geometry offline and checks the six authored factory projections and package exclusions.

```sh
python3 -BO tools/carmodels/extract_additional_stock.py \
  --output /tmp/midnight-additional-stock.json \
  --mc3-overhang-receipt /tmp/mc3-overhang-projection.json
cmp /tmp/midnight-additional-stock.json assets/additional_stock.json
cmp /tmp/mc3-overhang-projection.json evidence/vehicle-sources/midnight-overhang/mc3-projection.json
python3 -BO -m unittest discover -s tools/carmodels -p test_mc3_overhang.py -v
```
