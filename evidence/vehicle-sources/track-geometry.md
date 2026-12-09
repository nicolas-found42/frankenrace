# Rear track from original donor geometry

The extractors add **337 GT1 native rear treads, 76 Midnight Club 3 rear tracks, and 53 Midnight Club: Los Angeles rear tracks**. The GT1 inputs comprise 178 direct SPEC measurements and 159 [racing-modification chassis measurements](gt1-race-bodies.md). The Midnight Club values measure the stock model’s left-to-right tire midplanes in the neutral render pose. The existing published inputs take precedence. The geometry supplies a track width for the game vehicle, with real-car agreement measured separately.

Each comparison below evaluates the alternatives against the same control rows. The previous fallback is 0.86 times the effective body width, using the existing published, donor, then render width precedence. Errors are absolute differences in millimetres. The 5, 20, and 50 mm thresholds are the dimension tolerances used in the [vehicle-source comparison](../vehicle-source-comparison.json).

| Control group | Rows | Method | MAE mm | Median mm | Maximum mm | Within 5 / 20 / 50 mm |
| --- | ---: | --- | ---: | ---: | ---: | --- |
| GT1 original SPEC rear tread | 178 | Body-width fallback | 29.75 | 18.55 | 267.60 | 30 / 93 / 149 |
| GT1 original SPEC rear tread | 178 | Raw render X anchor spacing | 237.75 | 229.93 | 387.75 | 0 / 0 / 1 |
| GT1 original SPEC rear tread | 178 | Render tire midplanes after native offset | 31.52 | 25.07 | 372.43 | 21 / 76 / 145 |
| GT1 same-year and same-grade manufacturer | 6 | Body-width fallback | 13.45 | 6.60 | 29.30 | 1 / 4 / 6 |
| GT1 same-year and same-grade manufacturer | 6 | Render tire midplanes after native offset | 8.78 | 5.11 | 17.37 | 1 / 6 / 6 |
| GT1 same-year and same-grade manufacturer | 6 | Original SPEC rear tread | 0.00 | 0.00 | 0.00 | 6 / 6 / 6 |
| MC3 2004 350Z Track reference | 1 | Body-width fallback | 21.90 | 21.90 | 21.90 | 0 / 0 / 1 |
| MC3 2004 350Z Track reference | 1 | PCK rear wheel joint spacing | 6.81 | 6.81 | 6.81 | 0 / 1 / 1 |
| MC3 2004 350Z Track reference | 1 | Transformed stock tire midplanes | 1.40 | 1.40 | 1.40 | 1 / 1 / 1 |
| MCLA physical references | 6 | Body-width fallback | 57.14 | 44.50 | 131.92 | 1 / 2 / 4 |
| MCLA physical references | 6 | XRSC axle origins and verified tire midplanes | 30.33 | 36.08 | 52.89 | 1 / 2 / 5 |

The physical values come from the existing [vehicle references](../../assets/vehicle_specs.json). The six exact-grade GT1 rows are `nr02n`, `nv22n`, `nm32n`, `nq13n`, `ns23n` and `nq23n`. Four further same-name, next-year or representative Nissan rows were kept outside the exact-grade comparison. Across all ten, the original SPEC tread equals the published value, render tire midplane MAE is 8.06 mm, and fallback MAE is 21.88 mm. The two transcription paths can agree because the game used the same underlying factory specification.

MC3’s existing 350Z Track value is from the Nissan service-manual Track-size tread and the matching test. The catalog identifies the model and year and leaves the exact trim unresolved. Its 1.539 m reference, 1.532194 m native wheel-joint spacing, 1.537601 m reconstructed midplanes and 1.560900 m fallback establish one plausible physical-scale control. Across 79 four-wheel MC3 models, the stock tire midplane correction changes the rear spacing by 2.39 mm on average and up to 7.71 mm. Native PCK coordinates and the source-pinned GLB wheel placement agree by exact wheel joint. The retained vehicle physics inputs carry no identified mechanical rear track for comparison. [Period Nissan service manual](https://boredmder.com/FSMs/Nissan/350z/2004/GI.pdf#page=46) · [MC3 native preview and wheel sizing evidence](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/midnight-club-3-remix-previews.md)

MCLA’s six controls are the 1999 Skyline GT-R V-spec, Camaro Concept, 2007 Chrysler 300C SRT8, Ford Cobra Concept, 2006 Saleen S7 and 2007 V8 Vantage Roadster. The 300C donor code ends in `06` and the catalog display names the same 2007 SRT8 configuration as the manufacturer record. The S7 game name gives the year and omits the optional engine-package detail. The comparison uses the road Twin Turbo specification. The tire midplane method improves four of six comparisons. The Camaro Concept accounts for the largest gain, with 6.29 mm error versus 131.92 mm for the fallback. The Saleen and Chrysler worsen by 43.81 and 38.23 mm respectively. The original XRSC body bones are preserved through the retained preview source receipts. No identified MCLA mechanical rear track field was available. [MCLA source-bound assembly](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/midnight-club-los-angeles-previews.md) · [XRSC wheel transform](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/tools/mcla_preview.py)

## Platform decisions and coverage

| Game | Catalog | New rear track fields | Existing higher-priority tracks | Withheld |
| --- | ---: | ---: | ---: | --- |
| GT1 | 339 | 337 | 10, also have exact native tread | 2 bodies without a qualified native chassis |
| MC3 | 94 | 76 | 1 | 15 motorcycles and 2 asymmetric four-wheel models |
| MCLA | 64 | 53 | 6 | 4 motorcycles and 1 asymmetric four-wheel model |

**GT1.** For every catalog entry with the exact native SPEC code, use its rear tread at SPEC record offset `0x16`, a little-endian millimetre value. The day and night CAR files agree on the retained wheel header for the 339 roster entries. CAR offsets `0x20` and `0x28` contain the rear lateral Q12 anchors and offset `0x34` contains the rear tire width. The original renderer translates each anchor inward by signed half width in raw units. The principal tire templates have axial bounds from −2048 to +2048, so corrected centres give nominal static tire midplanes. Raw spacing overstates tread, and the corrected render tyre method underperforms the current fallback on the full native SPEC cohort. The Chaser LM stores 1.755 m in SPEC and has corrected render spacing of 1.383 m. A later replay of the original equipment lookup supplies active RACING rear tread for 159 alternate bodies. The two remaining unresolved bodies keep the width fallback for rear track. This decision does not change the existing render wheelbase coverage. [Native SPEC decoding](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/tools/gt_metadata.py) · [GTMAIN and GTMENU wheel placement](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/gran-turismo-wheels.md)

**MC3.** The native PCK declares the four stock wheel joints and the left/right neutral poses. Read the tire meshes attached to both rear joints from the pinned stock preview, verify the main PCK source digest, require exact root-node translations and confirm that the only rotations are identity and the original mirrored-side half turn. Transform each tire mesh's lateral bounds by its native-composed stock scale and mirrored rotation, combine across tire primitives and take the midpoint of the two bounds. Subtract left from right. This avoids measuring a rim face or the external span of two tires. The 1957 Bel Air and 2003 H2 have rear midpoint offsets of 80.0 and 6.67 mm respectively. Both are held because this solver models a centred axle. The 1966 DeVille has a staggered front axle in the original PCK, outside the separate wheelbase tolerance, and a centred rear axle that passes the rear-track checks. [MC3 PCK joint decoder](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/tools/mc3_model.py) · [Executable sizing cross-check](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/evidence/midnight-club-3-remix/previews/packets/wheel-scale-independent-composition.json)

**MCLA.** The two rear `axl_2` and `axl_3` XRSC rest positions match the stock tire nodes’ matrix translations. All 60 four-wheel source previews use the same centred tire lateral geometry. The attachment uses no toe or camber rotation in this neutral export. Under those conditions the exact tire midplanes coincide with the bone translations even though the preview uses an estimated tire width. Taking the signed X difference gives nominal model rear track. The 1966 Pontiac GTO has a 3.35 mm rear midpoint offset and is held. [Native axle translation and preview contract](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/midnight-club-los-angeles-previews.md) · [Stock tire placement implementation](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/tools/mcla_preview.py)

Both Midnight Club paths require positive axle height, a rear axle behind the model origin, opposite left and right lateral positions, and no more than 1 mm disagreement in neutral axle centring, height, or longitudinal position. The original assets use metre scale corroborated independently in the earlier wheelbase audits. Neutral geometric measurements do not include dynamic toe, camber, tire deformation, suspension motion, or per-car tuning. The MC3 and MCLA values can therefore be used as labelled render-rest geometry; the test does not establish that every rendition has an accurate production-car rear track.

## Midnight Club front axle

The stock extractor reads each axle independently. MC3 uses native front wheel joints with the same per-side stock tire transforms as the rear axle. MCLA uses XRSC rest bones `axl_0` and `axl_1` and checks the centred tire bounds and neutral root matrices. Front tire centres must sit ahead of the model origin. The 1 mm symmetry limit covers lateral centring, vertical agreement, and longitudinal stagger. An independent float32 POSITION replay across 79 MC3 and 60 MCLA four-wheel models reproduced both axles, checking 70,152 MC3 and 155,040 MCLA tire vertices against their accessor bounds.

| Game | Four-wheel models | New front tracks | Existing physical references retained | Front excluded |
| --- | ---: | ---: | ---: | --- |
| MC3 | 79 | 76 | 1 | 2 |
| MCLA | 60 | 54 | 6 | 0 |

The MC3 2005 CLS55 has a 5.00 mm front midpoint offset and the 1966 DeVille has a 10.42 mm front longitudinal stagger. Their rear values pass independently. Front tracks for the MC3 1957 Bel Air and 2003 H2 and the MCLA 1966 Pontiac GTO pass while their rear tracks remain excluded. All 19 motorcycles are outside the two-track measurement.

### External front-track controls

The body proxy uses 86% of the published vehicle width. The rear proxy uses the independently reconstructed donor rear track. The figures below are signed errors against the published front track in millimetres. The manufacturer's dimensions were held out of the extraction. The two 350Z references are different body/year configurations from the same Z33 family. The 2004 Track remains representative and the 2006 Saleen comparison uses the Twin Turbo because the catalog does not specify the optional package.

| Game and reference | Published front m | Front model error mm | Body proxy error mm | Rear proxy error mm |
| --- | ---: | ---: | ---: | ---: |
| MC3 2004 Nissan 350Z Track | 1.535 | +2.14 | +25.90 | +2.60 |
| MC3 2003 Mercedes-Benz G 500 | 1.501 | +0.56 | +102.04 | +0.56 |
| MCLA 1999 Nissan Skyline GT-R V-spec | 1.480 | −19.99 | +55.10 | −19.99 |
| MCLA Chevrolet Camaro Concept | 1.620 | −6.71 | +118.92 | −6.71 |
| MCLA 2007 Chrysler 300C SRT8 | 1.600 | −49.89 | +17.66 | −49.89 |
| MCLA Ford Shelby Cobra Concept | 1.53924 | −32.68 | +99.06 | −47.25 |
| MCLA 2006 Saleen S7 Twin Turbo | 1.74752 | −85.06 | −34.95 | −85.06 |
| MCLA 2007 Aston Martin V8 Vantage Roadster | 1.570 | −6.32 | +33.90 | −6.32 |
| MCLA 2006 Nissan 350Z Roadster | 1.536 | −3.81 | +24.90 | −3.81 |
| MCLA US MY2007 Mercedes-Benz S 600 W221 | 1.60528 | −10.67 | +4.64 | −11.28 |
| Mean absolute error | | 21.78 | 51.71 | 23.35 |

The front measurement beats the body proxy on seven of ten comparisons and improves three over the rear proxy, with the other seven equal at the displayed precision. The retained inputs describe the games' original rest-pose geometry. Transfer to production-car dimensions varies substantially, including the Saleen's 85 mm discrepancy. Physically sourced fields retain priority. [Existing manufacturer references](../../assets/vehicle_specs.json) · [US 2003 G-Class operator's manual p. 315](https://www.manualowl.com/am/Mercedes/2003-G-Class/Manual/1388?page=315) · [US 2006.5 350Z owner guide p. 9-9](https://manualzz.com/doc/31121040/2006.5-nissan-350z-owner-guide) · [US 2007 S-Class brochure p. 40](https://www.auto-brochures.com/makes/Mercedes_Benz/S-Class/Mercedes%20Benz_US%20S-Class_2007_2.pdf#page=40)

## Reproduce

The extractors verify the retained CARINF sections or donor indexes and per-model hashes. The GT1 numbers use the same source-pinned SPEC decoder as the other GT1 fields. The MC3 preview index is pinned to `648784ffca2cc15b8b235eaccec0e91e80d32068f05b3c7f14c00b8b23b8ac95`. Separate original and preview pins are checked for MCLA. Run from the repository root with the sibling `carmodels` checkout.

```sh
python3 tools/carmodels/extract_gt_stock.py --output /tmp/gt-track-stock.json
python3 tools/carmodels/extract_additional_stock.py --output /tmp/additional-track-stock.json
cmp /tmp/gt-track-stock.json assets/gt_stock.json
cmp /tmp/additional-track-stock.json assets/additional_stock.json
```

An independent reader replayed the original 307 rear tracks from the direct GT1 and Midnight Club paths and verified 556 stock tire accessor bounds directly against the retained GLB vertex buffers. Both assets reproduced byte for byte. The combined additional asset now has 177 rows. To reconstruct model measurements on the held-out physical controls, copy the published asset to a temporary file, remove only the `front_track_m` and `rear_track_m` keys in that copy, and pass it to the additional extractor with `--published`. Use the original published file and the external dimensions above as the comparison targets. The GT1 rejected render candidates can be reconstructed directly as `(Xright - Xleft - rear_tire_width) / 4096` with the exact signed half-width floor rule described above. [GT extractor](../../tools/carmodels/extract_gt_stock.py) · [Additional extractor](../../tools/carmodels/extract_additional_stock.py)
