# Deep Jev audit of car models

## GT4 headlamps

**The [20 rebuilt cars](gt4-headlamp-ratings.csv) rose from 78.18 to 78.66 against the 36 real-car panels.** Twelve improved and eight declined. On criteria visible in both versions the mean gain was 0.48 points. Against all 585 photos the batch mean went from 74.365 to 74.852. Across 730 GT4 cars the new means are **84.04** and **80.25**.

We ranked the cars with previously reviewed lens cutouts plus the Mazda and Panoz with opaque covers, then took the lowest 20 in that group. The exporter moved 25 covers to the windscreen draw so the renderer can show both the lamps and the reflections. On 14 cars, 19 separate textured reflector passes now brighten with the headlamp switch. Wheel pivots, indexed wheel and caliper data, packed textures and the combined body and glazing index counts matched the previous archives on all 20.

| Selected changes | Before | After | Change |
| --- | ---: | ---: | ---: |
| Panoz Esperante GTR-1 Race Car | 76.56 | 78.82 | +2.26 |
| Mitsubishi FTO GP Version R ’99 | 79.63 | 81.44 | +1.81 |
| Mazda RX-8 Concept LM Race Car | 76.08 | 77.15 | +1.07 |
| Ford Model T Tourer | 77.08 | 76.53 | −0.55 |
| Ford Escort Rally Car | 77.01 | 76.26 | −0.75 |

**What the close-ups show.** Jev compared six views per car in both row orders, with different distances, angles, wetness and time of day. Both orders had to agree to count a preference. In the CSV, `trial` means the new version, `native` means the previous version, and `mixed` means the two orders disagreed.

| Headlamp question | New preferred | Previous preferred | Tie | Mixed |
| --- | ---: | ---: | ---: | ---: |
| Distinct internal elements | 4 | 1 | 8 | 7 |
| Intact cover | 5 | 3 | 2 | 10 |
| Reflections | 5 | 0 | 1 | 14 |
| Overall realism | 3 | 0 | 2 | 15 |

**Limits.** The full-car lamp comparison tied 15 times and split five times. The Panoz gained distinct bulbs but both close-up orders preferred the previous cover for continuity. In separate comparisons with three photos per family, Jev preferred the new [RX-8](https://commons.wikimedia.org/wiki/Category:Mazda_RX-8_Concept_at_IAA_2001) and [Panoz](https://commons.wikimedia.org/wiki/Category:Panoz_Esperante_GTR-1) on all four questions. The three [FTO](https://www.j-spec.com.au/featured/1997-Mitsubishi-FTO-GP_Version_R-16920.html) comparisons split. These family references are supplementary and do not change the nine real-car controls. The renderer still approximates reflector lighting from baked textures. It adds no optical geometry.

## GT4 windscreens

**The three-car average rose from 73.46 to 75.57** against the same 36 real-car panels. The lowest 22 at the start of this pass rose from 75.45 to 75.74. The 730 GT4 cars now average **84.03**, or 80.24 across all 585 individual photos. The combined fleet still rounds to 81.13 and 77.37. No model reached 100. The new lowest GT4 cars are the Benz (65.07), Daimler (67.40) and Tank Car (73.90).

| [Fresh ratings](gt4-windscreen-ratings.csv) | Matched panels | All photos | Same visible criteria | Visible count |
| --- | ---: | ---: | ---: | ---: |
| Toyota Motor Triathlon Race Car | 72.99 → 75.72 | 70.38 → 72.45 | +0.71 | 21 → 20 |
| Ford Model T Tourer | 73.68 → 77.08 | 70.57 → 73.44 | +0.98 | 22 → 21 |
| Jay Leno Tank Car | 73.70 → 73.90 | 72.41 → 72.75 | +0.58 | 19 → 18 |

**How much came from visibility?** The mean improvement on criteria visible in both versions was 0.76 points, smaller than the 2.11-point headline gain. Jev rated Ford windscreen shading higher but marked its visibility at 0.65, below the 0.70 threshold. That rating drops out of the new score. The Model T lost the paired whole-car panel continuity comparison. All three overall exterior comparisons tied in both row orders.

**What changed in the captures?** The original glass blocked the cockpit. Removing low-alpha pixels exposed the steering wheels but also removed the reflections. A second draw now blends sky and environment reflections into the view through the pane. The original trim still writes depth. This applies only to four reviewed materials on three exact body revisions. The Tank Car also had a second opaque layer over the windscreen. All 12 sets of indexed wheel vertices, pivots and the three packed texture blocks matched the previous archives byte for byte.

**Additional reference checks.** The references below inform separate close-ups and do not enter the 100-point controls. With the [1915 Ford gallery](https://www.leftcoastclassics.com/1915-ford-model-t-touring/) above the two rows of renders, Jev preferred the new split windscreen in both orders. The [Tank Car road photo](https://www.joyride.com/celebrities/jay-leno-blastolene-special-tank-car) yielded mixed choices. [Toyota’s promotional front view](https://media.toyota.co.uk/vehicles/mtrc/) yielded ties. On three frames from each moving orbit, both orders favored the new Ford and Tank Car glass. The Tank Car trim favored the previous version. Toyota glass preference depended on row order.

**Limits.** The shader approximates tint from texture opacity. The frame and glass share a range that does not cast shadows. Transparent draws sort by vehicle center, so intersecting windscreens have no per-pixel ordering guarantee. With the existing archives, all 730 GT4 front three-quarter views matched their archived PNGs byte for byte. Rain, low light, daylight, a paint override and motion were checked locally. Reproducing these screenshots requires the rebuilt exporter output and the updated renderer.

## Combined GT1 and GT4 results

**The 1,248 eligible cars averaged 81.14 against the 36 real-car panels and 77.38 against all 585 photographs.** The baseline averages were 80.21 and 76.46. Across the two projects, 770 cars improved, 264 declined and 214 tied. The highest score was 92.71. **No model reached the real-car target of 100.**

These results combine the latest saved Jev ratings for 278 GT1 surfaces, 730 GT4 models and 27 other cars with shared bodies. All 1,035 installed archives matched the SHA-256 hashes of their latest measurements. The other 213 cars retained their baseline ratings. The earlier reviews below also show the effect of each project in isolation. Within GT4, the Benz (65.07) and Daimler (67.40) remain lowest.

Replay both projects together in capture order. The later axle, door, windscreen and headlamp measurements replace earlier ratings for those cars.

```sh
python3 tools/carmodels/car_photo_audit.py \
  --updates reports/gt1-surface-ratings.csv \
  --updates reports/gt4-material-ratings.csv \
  --updates reports/gt4-wheel-ratings.csv \
  --updates reports/gt4-axle-ratings.csv \
  --updates reports/gt4-door-ratings.csv \
  --updates reports/gt4-windscreen-ratings.csv \
  --updates reports/gt4-headlamp-ratings.csv
```

## GT1 body refinement

**12 December 2026 · [Exporter 20433e8](https://github.com/nicolas-found42/frankenrace/commit/20433e8) · [278 new measurements](gt1-surface-ratings.csv)**

**The lowest nine improved from 65.10 to 68.11.** The fixed photo comparison rose on 208 of the 278 rebuilt cars and fell on 70. The updated ranking combines their new measurements with the previous 970 unchanged entries. **None of the 1,248 scored 100.** The 14 models outside the four-wheel-node audit remain outside this ranking.

| Original selection | Matched before | Matched after | All photos before | All photos after |
| --- | ---: | ---: | ---: | ---: |
| Lowest nine | 65.10 | 68.11 | 61.19 | 64.28 |
| Next 36 native GT1 | 67.66 | 71.12 | 63.85 | 67.29 |
| Remaining 233 native GT1 | 72.72 | 73.86 | 68.84 | 69.97 |
| All 278 rebuilt | 71.81 | 73.32 | 67.94 | 69.44 |
| Updated fleet | 80.21 | 80.54 | 76.46 | 76.79 |

**What changed.** The GT1 source puts several palette passes on identical triangles. Welding the surfaces could discard a pass or leave a flat decal cutting through the curved shell. The exporter now orders overlapping passes by transparency, uses strong contrast to resolve ambiguous opaque pairs and retains separate UV coordinates on a shared surface. Blender corrects inconsistent winding before placing the artwork. A linear copy of the original cage limits how far subdivision can slide graphics along the panel. Rebuild with Blender enabled to see these changes.

**How the decisions changed between batches.** Disabling subdivision raised the first nine to 66.35 but lost graphics on the Demio. The first layered pass reached 67.50 and exposed inward-facing lamps. Correcting winding restored the lenses. Adding wheel-well liners moved a 27-car sample from 70.22 to 70.20 and left a visible edge, so those liners were dropped. After reranking, a stronger curvature adjustment with revised layer ordering gained 1.88 on 24 selected cars but only 0.06 on a separate random sample of 36. I kept the original curvature adjustment and narrowed the opaque-layer change to 11 affected cars. That restored the Civic sedan's headlamps and the full width of the Demio's rear lamps. Several iterations share cars, so these are diagnostic comparisons.

**What Jev saw.** Each car has a body sheet, a separate pair of wheel crops and its original 13-question score. The [reference panels](photo-panels.csv), [585 individual views](photo-views.csv), questions and visibility threshold stayed fixed. Restricting each comparison to features visible in both builds gave a mean gain of 1.56. The largest improvements on those shared features were shell closure, graphic edges and graphic shape. Mean visible coverage rose from 28.85 to 28.93 of 30. The original composite rose from 23.78 to 26.07 on the affected cars.

For a second check, Jev compared the before and after screenshots in both row orders. A win or loss requires agreement in both orders. The table counts matching ties separately from disagreement. The 1,946 retained response IDs cover three scoring calls and four paired calls per car. Identical requests reused their response.

| Paired question | New preferred | Old preferred | Tie | Mixed |
| --- | ---: | ---: | ---: | ---: |
| Overall exterior | 67 | 1 | 113 | 97 |
| Shell continuity | 83 | 11 | 57 | 127 |
| Graphic shape | 150 | 21 | 12 | 95 |
| Lamp detail | 57 | 1 | 133 | 87 |
| Arch fit | 32 | 2 | 146 | 98 |
| Overall wheels | 0 | 0 | 246 | 32 |
| Rim appearance | 2 | 6 | 141 | 129 |

**Original rims.** All 1,112 wheel assemblies retained their original pivots and indexed vertex data, including positions, normals, UVs, materials and tangents. All 278 texture blocks matched byte for byte. A second export matched all 278 reviewed archives. The CSV includes SHA-256 hashes for each archive, body sheet and axle crop. Wheel appearance votes can change when the surrounding body changes.

**Remaining problems.** The Viper GTS-R (`gt_simulation_d_pgr`) fell from 64.40 to 63.83 despite the closed gap behind its flag. Both row orders preferred its new shell. Overall preference was mixed. The largest numerical drop was `gt_simulation_ccrcn`, down 5.57 to 67.75. The only consistent overall preference for the old exterior was `gt_simulation_vgr5r`. The next low group includes the Viper, both Demios and the Supra `gt_simulation_tspnr`. Inspect the roof profile, soft lettering and wheel openings. The open Benz carriage remains fourth-lowest with just 11 usable criteria.

Reproduce the GT1-only update offline with the following command. Omit the update file for the frozen baseline below.

```sh
python3 tools/carmodels/car_photo_audit.py --updates reports/gt1-surface-ratings.csv
```

## Baseline before GT1 body refinement

**12 December 2026 · Expanded rubric · [Merged build 0236ed4](https://github.com/nicolas-found42/frankenrace/commit/0236ed4d358c72333ba224fcc3158cb053ed0727)**

**The baseline prioritized GT1.** They account for 48 of the 50 lowest scores against matched photographs and all 50 against the larger photo collection. The two lists share 47 IDs. On GT1, the biggest average gaps are visible wheel depth and door seams. Across the fleet, upper body contours, headlamp detail and windscreen shading are furthest from the real cars.

**100 represents a real car.** The 1,248 eligible models averaged **80.21** against comparable photo panels and **76.46** against the full collection of **585 photographs of nine cars**. No model reached 100. Even held-out real photos averaged 96.64. Use this comparison to choose what to inspect. It cannot certify photorealism.

**The baseline assets stayed fixed.** I reran the 13 original questions and added [30 criteria](car-criteria.csv), each with an independent visibility check. The old composite went from 40.59 to 40.55 on the same images. The much higher photo comparison uses a different zero point and different questions. It measures no gain in the build.

[All vehicle ratings, lowest first](car-ratings.csv) · [Matched controls](photo-panels.csv) · [Individual photographs and ratings](photo-views.csv) · [Rendering research](car-audit-research.md) · [Original audit](#historical-results-for-pr-17)

## GT4 results before the windscreen pass

**730 GT4 models average 84.02 against 36 matched real-car panels and 80.23 against the 585 individual photographs.** Compared with the original GT4 fleet, 534 improved, 194 declined and two tied. The full 1,248-car fleet averages **80.79** and **77.03**, respectively. No car reached 100. These figures include the material, wheel, axle and door work below and exclude the independent GT1 experiment.

### Model T follow-up

The next lowest 22 included the 1915 Ford Model T. The rear axle appeared above the windshield and the front beam projected out to the side. I moved the complete front assembly back between the original hubs and rotated the rear assembly with its shaft under the chassis. The angle is a fit to the mesh, not a factory measurement. Both wheel pairs shifted laterally with the recentered body by 356 mm. Packed rim positions in wheel space, normals, tangents, materials and texture blocks were unchanged.

The [Model T row](gt4-axle-ratings.csv) fell from 77.05 to **73.68** against matched panels and from 73.67 to **70.57** across individual photographs. Visibility changed from 19 criteria to 22. The common-criteria difference was +0.02. The 22-car batch went from 75.61 to 75.45. Jev favored the new panel continuity and wheel openings in both row orders. Overall fixed-view preference was mixed. For three moving close-ups with steering and braking, both orders favored attachment, fewer stray parts and overall realism. The windscreen still looks opaque.

A related trial combined the Daihatsu Midget’s two overlapping front draws. [M+ documents the original single front wheel](https://www.mplus.org.hk/en/collection/objects/midget-three-wheeled-truck-model-mp5-2016682/). The parked comparison tied and the motion review changed with row order. I kept its existing archive. The trial does not enter the scores.

### Doors in driving position

After the axle pass, the Suzuki GSX-R/4 was among the lowest 22. Checking all 730 sets of packed wheel pivots revealed another large lateral offset on the Toyota Sera. Their static source models had an open door on one side. The exporter centered each car using its widest points, so the open door also shifted the entire chassis relative to its driving line.

I fitted a rigid transform to corresponding points on the opposite closed side, rotating the original door and its normals before centering. The Suzuki swings horizontally. The Sera also needs vertical rotation. I omitted the Sera’s extended supports and a translucent black shadow that rendered as an opaque patch. Both corrections require the exact source file and leave the wheel-only import path alone.

| [Two fresh ratings](gt4-door-ratings.csv) | Matched panels | Individual photos | Visible criteria |
| --- | ---: | ---: | ---: |
| Suzuki GSX-R/4 | 77.41 → 82.26 | 74.38 → 79.29 | 20 |
| Toyota Sera | 83.76 → 78.08 | 79.96 → 74.20 | 28 |

The original lowest 22 for this pass moved from 75.58 to 75.80. Across the two corrected vehicles the mean fell by 0.42 points. On criteria visible in both versions the changes were +4.67 and −4.74. In both row orders Jev preferred both corrected exteriors for continuity, shape and overall appearance. Additional views from four angles favored door fit on both cars. Those views tied on overall appearance for the Suzuki and favored the revised Toyota. The Sera still has a weak pillar edge. The independent comparisons do not enter the score.

All eight wheels kept their original texture blocks, normals, tangents, UVs and materials. Local vertex differences stayed below 0.000001 m. The chassis and wheel pivots moved together by 364 mm on the Suzuki and 164 mm on the Sera. A second export reproduced both archives and the two four-view sheets byte for byte.

Replay the GT4 updates in isolation. The axle file includes the later Model T follow-up. The door file covers two other IDs, so applying it last gives the same ranking.

```sh
python3 tools/carmodels/car_photo_audit.py \
  --updates reports/gt4-material-ratings.csv \
  --updates reports/gt4-wheel-ratings.csv \
  --updates reports/gt4-axle-ratings.csv \
  --updates reports/gt4-door-ratings.csv
```

### Initial axle placement

**[Axle corrections 9d2b1f3](https://github.com/nicolas-found42/frankenrace/commit/9d2b1f327056cfce5c9a336378aa71b0d237941d) · [Axle ratings and paired comparisons](gt4-axle-ratings.csv)**

After all three passes, **GT4 averages 84.03** against the matched panels and **80.24** across the 585 photographs. Against the original 730 GT4 entries, 534 rose, 194 fell and two tied. The full eligible fleet averages **80.80** and **77.04** respectively. No entry reached 100. The following stage reports preserve intermediate results.

Reranking after the wheel pass exposed three placement errors among the bottom four. The original rims were present, but the front wheels or axle sat outside the supporting structure. [Mercedes-Benz documents the three-wheel Benz and four-wheel Daimler layouts](https://media.mercedes-benz.com/en/article/a46ba4bd-44a0-4e65-98b6-6ac83a38ff20). The exact positions below come from the local meshes.

| Model | Wheel pass → current | Visible criteria | Change |
| --- | ---: | ---: | --- |
| Benz Patent Motor Wagen | 69.02 → 65.07 | 11 | Move both wire faces into the central fork. Use one tire and one steering and spin transform. |
| Daimler Motor Carriage | 69.54 → 67.40 | 13 | Centre the front springs and beam, then place the original spoke faces against the two tire shoulders. Front pivot spacing rises from 45 mm to 1,165 mm. |
| Jay Leno Tank Car | 73.35 → 73.70 | 19 | Move the displaced beam between the front hubs and omit detached strips that protruded above the cockpit and below the road. |

**The three-car mean fell from 70.64 to 68.72.** On criteria visible in both captures, the mean change was −1.69. The fixed camera clips part of the Tank Car, and the central Benz wheel is now further from the side camera. The comparison still uses the same 30 criteria, visibility threshold and photo controls. Both carriage scores include fewer than half the criteria. The Toyota Motor Triathlon remains third at 72.99.

**Why retain this change?** In both row orders, Jev preferred the corrected exterior continuity and wheel openings for all three cars. Four supplemental full-vehicle views per version at different distances and times of day also favored all three for front-wheel attachment and fewer floating parts. Overall, those views favored the Benz and Tank Car in both orders and were mixed for the Daimler. These targeted questions never enter the score.

The corrections require the reviewed GLB hashes. Comparing packed triangles confirmed unchanged rim shape, normals, UVs, color, material data and texture blocks. The Benz still has four simulation slots. Its empty left-front draw range avoids drawing the duplicate tire, and the right-front transform drives both original faces together. The change is visual only. The static captures do not verify suspension travel under load.

I also captured 24 frames with braking and steering inputs or autodrive at Dijon. Jev preferred the corrected Benz and Tank Car for attachment, fewer floating parts and overall appearance in both orders. The Daimler attachment comparison changed with row order and the other two questions tied. These sampled frames cannot establish continuous suspension contact.

## GT4 wheel review

**[Export d0db0b0](https://github.com/nicolas-found42/frankenrace/commit/d0db0b06576ccead49145145c3280df949adf76e) · [730 wheel ratings, paired judgments and capture hashes](gt4-wheel-ratings.csv)**

GT4 now averages **84.03** against the same 36 real-car panels. Its original average was 83.07. The previous [material pass](#gt4-material-review) raised that to 83.64. After reranking, the lowest 22 cars gained another 0.94 points on average. The improvement is easiest to see on the edge of the rim and in the shading between spokes. **No vehicle reached 100.**

| Comparison | Cars | Matched panels | All 585 photos | Up / same / down |
| --- | ---: | ---: | ---: | ---: |
| Lowest GT4 batch after materials → wheels | 22 | 75.21 → 76.15 | 71.83 → 72.78 | 17 / 0 / 5 |
| GT4 after materials → wheels | 730 | 83.64 → 84.03 | 79.86 → 80.25 | 453 / 2 / 275 |
| GT4 baseline → both passes | 730 | 83.07 → 84.03 | 79.30 → 80.25 | 536 / 2 / 192 |
| Eligible fleet baseline → both passes | 1,248 | 80.21 → 80.80 | 76.46 → 77.04 | 561 / 493 / 194 |

The final row retains the 27 shared-body updates and excludes the independent GT1 experiment. Each car counts once. Restricting each comparison to criteria visible in both captures gives a gain of 0.39 across GT4 for wheel shading alone and 0.71 for the lowest 22.

### Why the wheels looked flat

The source tread normals pointed radially outwards, but both sidewalls pointed towards the wheel centre along the axle. The shader turns a normal towards the viewer when necessary. That reverses all three components together and can put the highlight on the wrong side of a curved rim. Correcting only the axial component improved alignment with the indexed surfaces on all 2,920 GT4 wheels. The mean area-weighted absolute dot product of each triangle normal with its averaged vertex normal rose from 0.879 to 0.964. This measures geometric agreement, independent of Jev.

The exporter checks both sides of each centred tire before changing textured and alloy normals. It regenerates tangents before packing. Comparing all 730 archives with the material pass found identical positions, UVs, colors, material parameters, indices, pivots and texture blocks. Body and brake vertices were unchanged. All original rims remain in place.

### What Jev could see

The same pinned Jev model rated fresh three-quarter, side and wheel views. Each paired comparison ran in both row orders. A win or loss requires agreement in both orders. On the Nissan R390 road car, the lower lip and spoke edges became clearer and the score rose from 74.14 to 75.58. The Fairlady Z Concept LM fell from 81.37 to 78.65 and lost both wheel comparisons. Its outer ring still looks very bright against the sidewall.

| Paired judgment | New | Prior | Tie | Mixed |
| --- | ---: | ---: | ---: | ---: |
| Rim detail | 312 | 39 | 18 | 361 |
| Overall wheel appearance | 212 | 33 | 59 | 426 |
| Wheel fit | 133 | 60 | 0 | 537 |
| Overall exterior | 2 | 1 | 643 | 84 |

Where visible in both captures, the lip edge rose from 1.35 to 1.44 on 727 cars, spoke relief from 1.19 to 1.26 on 728, and metal finish from 1.30 to 1.38 on 729. Rubber finish fell from 1.38 to 1.35 on 702. The legacy clipping estimate rose from 0.47 to 0.49 even though geometry was fixed. In the reranked bottom 22, a separate opposite-side check at two distances in morning and evening light returned 20 exterior ties and two mixed results.

**Limits.** The early 22-car trial and the full rebuild used different surrounding cars. Even where wheel crops were identical, background pixels on the full sheets changed. The trial had 15 gains and the final capture had 17. Small differences in individual scores need visual inspection. The Tank Car's standard crop cuts off part of one wheel. The Benz and Daimler remain lowest at 69.02 and 69.54 with 12 and 13 visible criteria. The Toyota Motor Triathlon (72.99) and Tank Car (73.35) both declined.

**Follow-up trials on the new lowest 22.** Some tire lettering reads backwards. Reversing the full texture also reversed tread direction. Reversing just the sidewall improved the matched mean by 0.30, but the paired wheel verdicts included three losses and one win. Extra tire segments reduced that gain to a 0.02 decline. Moving lettering out from behind the lip produced seven consistent wheel losses. These experimental mappings and geometry are excluded.

Replay both stages in order. The second CSV compares against the material stage. Its `prior` column is the previous legacy score. The `before_archive_sha256` and `archive_sha256` fields identify the input and output archives.

```sh
python3 tools/carmodels/car_photo_audit.py \
  --updates reports/gt4-material-ratings.csv \
  --updates reports/gt4-wheel-ratings.csv
```

## GT4 material review

**[Export c71740a](https://github.com/nicolas-found42/frankenrace/commit/c71740ad5448ba1d9623fe9a192c7a243edae96d) · [363 fresh ratings and paired comparisons](gt4-material-ratings.csv) · [Reviewed materials](../tools/carmodels/gt4_materials.json)**

GT4 moved from **83.07 to 83.64** against the same real cars. The first 14 entries in the original GT4 ranking moved from 73.58 to 75.41 as a group. Seven improved, six kept their previous exports and the Daimler fell 0.06 points. The comparison below starts from the fixed audit above and includes only this GT4 change. The separate GT1 surface experiment is excluded.

| Population | Entries | Matched panels before → after | All photos before → after | Up / same / down |
| --- | ---: | ---: | ---: | ---: |
| Changed GT4 entries | 336 | 83.39 → 84.63 | 79.58 → 80.80 | 273 / 0 / 63 |
| All GT4 entries | 730 | 83.07 → 83.64 | 79.30 → 79.86 | 273 / 394 / 63 |
| All changed entries including shared bodies | 363 | 83.12 → 84.37 | 79.31 → 80.55 | 298 / 0 / 65 |
| Full eligible fleet | 1,248 | 80.21 → 80.57 | 76.46 → 76.81 | 298 / 885 / 65 |

The 27 shared-body entries comprise 16 GT1, ten MC3 and one Ford Racing 2 car. The 363 entries gained 1.28 points on average when comparing only criteria visible in both captures of each car. Each unchanged entry keeps its saved ratings. **Zero entries reached 100.** A real car remains the target.

### What the renders showed

- **Headlamps.** The exporter treated some low-alpha covers as solid bodywork. A broad cutout trial exposed original projectors on some cars and left gaps in painted lamps on others. The retained pass uses the existing strict mask on 378 reviewed materials. It reveals baked optics or geometry, without simulating lens refraction. On the 311 changed GT4 cars with visible optics in both captures, headlamp detail rose from 0.92 to 1.40 on the 0–2 scale.
- **Paint.** White reflection layers hid the body colors on two TVRs. Removing their draw indices recovered the original red and blue-green surfaces. The two scores went from 75.16 and 75.29 to 81.56 and 82.48. Keeping those layers in placement and atlas calculations avoided a wheel-pivot shift of up to 1.2 mm seen in the first attempt.
- **Original rims.** After reranking, a five-car test found that black-and-white passes hid shaded wheel faces. Jev preferred the restored Mazda Kusabi and Lexus rims in both row orders. The other three retained their stock passes. The Kusabi moved from 71.78 to 76.46. Across 350 cars, pivots, indexed wheel attributes and texture blocks matched the baseline exactly. On the Mazda and Lexus, all eight wheel assemblies matched outside the removed mask triangles, including original texture blocks and pivots.
- **Blue paint and lettering.** In the next batch, a color test mistook 102 textured surfaces on 11 vehicles for glass. It hid the Calsonic graphics on the Nissan (77.78 → 79.14) and the blue paint on one Subaru (80.79 → 88.33). Three cars also received lamp changes. Keeping the original texture on the Daimler improved material fidelity while its score fell from 68.73 to 68.67 and one fewer criterion was visible. All 44 wheels kept their pivot and indexed geometry. Five cars repacked the atlas. The wheel UVs moved by whole texels to within 0.002 texel, and sampled wheel colors matched at each indexed corner and its four adjacent texels.

### Review limits and remaining work

The audit used the fixed 36 panels and 585 individual photographs of nine real vehicles. The same pinned Jev model reviewed the four-view sheets and separate wheel crops. Two extra comparisons swapped before and after rows. The 363 exterior comparisons produced 128 consistent wins, five consistent losses, 97 ties and 133 mixed results. Light detail had 135 consistent wins, zero consistent losses, 109 ties and 119 mixed results. The comparison columns in the CSV record both-order decisions and signed probability differences. Positive differences favor the new export. The archive, sheet and axle hashes identify the local evidence.

A morning and evening check covered 45 candidates from the opposite side, including the largest first-pass declines and all consistent exterior losses. Three changes were excluded after close inspection. The later blue-paint pass used the standard audit cameras. Its largest decline was 2.27 points on the Minolta Toyota. The largest retained decline was the striped Ford GT (`gt4_ford0014`, 83.66 → 80.08). Its projectors are visible but dark and both exterior comparisons were ties. The separate stock GT (`gt4_ford0015`) rose from 75.55 to 77.88. These are selected visual repairs. Comparisons made during selection do not establish how a new car will perform.

The Benz and Daimler carriages remain lowest at 66.34 and 68.67, with only 11 and 12 applicable visible criteria. They remain in the totals. Next in the GT4 ranking are `gt4_niss0114` (74.14), `gt4_toyt0030` (74.33), `gt4_hond0026` (74.66) and `gt4_org_0001` (74.83). The open-wheel vehicles and race liveries need separate inspection. A source revision with a different SHA-256 uses the previous export rules until reviewed.

Reproduce the fleet comparison offline with `python3 tools/carmodels/car_photo_audit.py --updates reports/gt4-material-ratings.csv`. This validates the saved scores and reranks all 1,248 eligible IDs. It does not capture new frames or contact Jev.

## Baseline fleet results

| Family | IDs | Prior 13 | Fresh 13 | Raw 30 | Matched photos | All photos | Visible / 30 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| MCLA | 61 | 50.13 | 50.14 | 63.63 | 85.17 | 81.64 | 27.67 |
| MC3 | 83 | 43.87 | 44.03 | 58.91 | 80.34 | 76.89 | 26.95 |
| GT4 | 730 | 45.78 | 45.72 | 61.11 | 83.07 | 79.30 | 28.28 |
| GT1 | 339 | 26.65 | 26.64 | 50.79 | 73.06 | 69.20 | 28.78 |
| FR2 | 35 | 42.89 | 42.70 | 59.53 | 80.68 | 77.27 | 26.97 |
| All | 1248 | 40.59 | 40.55 | 58.24 | 80.21 | 76.46 | 28.26 |

**Prior 13 and Fresh 13** use the original scoring formula. Only the six ratings and four defect probabilities affect that number. The rerun’s mean absolute per-car change was 0.91, the median was 0.72 and 96 grades changed. The same 235-car subset averaged 41.90 on this rerun. The original blur question flagged 1,216 sheets at or above 0.50. The best legacy rerun score was 65.10.

**Raw 30** is the average visible rating multiplied by 50. **Matched photos** uses four sets of front, side, rear and wheel views per real vehicle. **All photos** uses the full set of 585 individual images at varied scales. The latter asks about the feature in a single image, without a panel name. Camera distance, subject mix, background, lighting, cropping and question context all vary. The 3.75-point difference measures sensitivity to that choice.

Of 37,440 possible new ratings, 35,269 met the visibility threshold. All 30 were usable on 347 entries. Their matched mean was 79.25. The 1,222 entries with at least 24 usable ratings averaged 80.25. The other 26 remain in the fleet figures and need a framing or applicability check before scheduling work. The historical eligibility rule counts wheel nodes and includes some motorcycles.

## Which batches to improve first

I compared the three lowest matched results and the highest in each family with the actual renders and separate axle views. The suggestions below are experiments for a future build.

1. **GT1 graphics and wheel faces.** The red graphics on the Demio (`gt_simulation_a_emr`, 64.16, 29 visible) break up around the front arch. On the Supra (`gt_simulation_tsprr`, 64.39, 30 visible), door lettering bleeds into gray and the five-spoke face loses its edge against the dark tire. On `gt_simulation_d_pgr` (64.40, 28 visible), the fine gold pattern reads much better than the panel lines beneath the window. Inspect the original texture and UV seams before filtering. Keep each source rim, isolate rubber from metal and verify relief in a second oblique view. These three scores span less than the median change on repeat.
2. **GT4 lamps and wheel shading.** On `gt4_mazd0006` (71.78), the bright spoke faces show almost no depth and the lamps fade into the nose. Inspect the wheel material, normal directions and lens separation in the same light. The top result, `gt4_mini0003` (92.82, 28 visible), retains distinct lamp rings and wheel detail, while its windshield still reads as a dark sheet.
3. **MCLA and MC3 glass and trim.** The white lamp rectangles on `mcla_vp_vw_scirocco_88` and the nearly uniform dark glass on `mc3_vp_slr_mclaren_04` are useful comparisons for lens and reflection work. Check the open cockpit of `mcla_vp_frd_cobra_04` against a matching design before interpreting a low windscreen rating.
4. **FR2 curved bodywork and tire profiles.** `49_coupe_movie` (69.42, 23 visible) has flat bands across the hood and a whitewall with little rim contrast. On `focus_fr200` (75.17), the lower body edge kinks between the axles. Compare silhouettes, tire circles and side lighting without changing the original wheel covers.
5. **Set aside low-coverage outliers for separate review.** The open carriages `gt4_benz0001` and `gt4_dmlr0001` have just 11 and 13 usable checks. The chopper `mc3_vp_delegance_03` has 17. Jev still returned headlamp or windscreen ratings on some unsuitable designs. A visibility estimate cannot guarantee that the vehicle should have a feature.

## The 30 additional criteria

Each row uses the same 1,248 eligible IDs. **Seen** counts ratings with visibility of at least 0.70. Columns use the native 0–2 scale. **Gap** is matched target minus fleet mean among visible cases, sorted largest first. The [rubric](car-criteria.csv) gives each view and all three anchors. The zero anchor describes a conspicuous problem, one an intermediate treatment and two a well-resolved feature.

| # | Key | What to inspect | Seen | Fleet | Matched | All photos | Gap |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `roof_curve` | Upper silhouette | 1210 | 0.773 | 1.505 | 1.650 | 0.732 |
| 6 | `headlight_optics` | Visible headlamp lens detail | 1110 | 0.959 | 1.685 | 1.915 | 0.726 |
| 13 | `windscreen` | Windscreen shading | 1243 | 1.024 | 1.750 | 1.770 | 0.726 |
| 24 | `face_relief` | Rim face shading | 1246 | 1.066 | 1.710 | 1.770 | 0.644 |
| 11 | `door_lines` | Door shut lines | 1215 | 1.060 | 1.675 | 1.700 | 0.615 |
| 25 | `metal_finish` | Rim surface finish | 1247 | 1.306 | 1.875 | 1.880 | 0.569 |
| 28 | `tire_roundness` | Visible outer tire arc | 1248 | 1.054 | 1.610 | 1.560 | 0.556 |
| 2 | `nose_contour` | Front bumper corners | 1173 | 0.569 | 1.100 | 1.225 | 0.531 |
| 9 | `mirror_form` | Near side mirror housing | 1143 | 1.052 | 1.530 | 1.690 | 0.478 |
| 15 | `paint_flow` | Hood highlight transition | 1239 | 0.879 | 1.335 | 1.270 | 0.456 |
| 14 | `pillar_edge` | Front windscreen pillar | 1224 | 1.245 | 1.700 | 1.720 | 0.455 |
| 10 | `rear_seams` | Rear panel shut lines | 1214 | 1.361 | 1.795 | 1.785 | 0.434 |
| 8 | `intake_relief` | Front air opening | 1038 | 0.869 | 1.250 | 1.375 | 0.381 |
| 3 | `tail_contour` | Rear quarter contour | 1248 | 0.946 | 1.315 | 1.310 | 0.369 |
| 19 | `mark_shape` | Printed motifs or lettering on bodywork | 703 | 1.450 | 1.810 | 1.840 | 0.360 |
| 26 | `rubber_texture` | Tire sidewall texture | 1137 | 1.147 | 1.470 | 1.610 | 0.323 |
| 22 | `hub_detail` | Wheel center detail | 1243 | 1.407 | 1.730 | 1.675 | 0.323 |
| 17 | `trim_contrast` | Window surround material | 1209 | 0.917 | 1.235 | 1.600 | 0.318 |
| 4 | `shell_closure` | Body shell between axles | 1243 | 1.636 | 1.935 | 1.930 | 0.299 |
| 20 | `badge_detail` | Rear emblem or plate markings | 1155 | 0.660 | 0.940 | 1.400 | 0.280 |
| 23 | `lip_edge` | Outer rim lip | 1247 | 1.293 | 1.560 | 1.540 | 0.267 |
| 30 | `well_shadow` | Shadow inside the wheel opening | 1248 | 1.247 | 1.510 | 1.560 | 0.263 |
| 18 | `mark_edges` | Body graphics such as stripes or lettering | 694 | 1.099 | 1.350 | 1.585 | 0.251 |
| 16 | `paint_noise` | Paint on rear quarter | 1245 | 1.490 | 1.735 | 1.680 | 0.245 |
| 12 | `glass_border` | Side window perimeter | 1187 | 1.516 | 1.750 | 1.780 | 0.234 |
| 27 | `rubber_finish` | Tire rubber sheen | 1201 | 1.304 | 1.530 | 1.715 | 0.226 |
| 5 | `sill_edge` | Lower sill edge | 1245 | 1.649 | 1.855 | 1.880 | 0.206 |
| 7 | `tail_optics` | Visible tail lamp detail | 1228 | 1.004 | 1.180 | 1.370 | 0.176 |
| 21 | `rim_design` | Rim face pattern | 1243 | 1.661 | 1.810 | 1.760 | 0.149 |
| 29 | `arch_alignment` | Horizontal wheel centering within its fender | 1243 | 1.228 | 1.340 | 1.440 | 0.112 |

The largest matched deficits are close together. With the full photo set, headlamp detail moves to first place, followed by the upper contour and windscreen. Rear markings move from a 0.94 matched target to 1.40 in the larger set. A close badge photo shows information a reduced rear view often loses. A low mark warrants a detail capture before changing the asset.

## Real-car reference and calibration

I used nine distinct vehicles from the linked Bring a Trailer galleries. Each contributed 42–79 exterior photos. The 585 source files had distinct SHA-256 digests. Every original had a long edge of at least 1,620 pixels and a short edge of at least 1,039. The individual-photo pass preserved aspect ratio within 1,440 × 1,440. The collection includes overcast coastal light, direct sun, backlighting, tree shade, studio backgrounds, distant profiles, three-quarter views and close-ups of wheels, markings and lamps.

| Vehicle and source | Photos | Wide / tight / detail | Direct / mixed / diffuse | Raw 30 | Held out |
| --- | --- | --- | --- | --- | --- |
| [2004 Honda S2000](https://bringatrailer.com/listing/2004-honda-s2000-178/) | 56 | 41 / 7 / 8 | 0 / 12 / 44 | 76.69 | 96.67 |
| [2002 Porsche 911 Turbo, silver](https://bringatrailer.com/listing/2002-porsche-911-turbo-149/) | 72 | 22 / 23 / 27 | 48 / 20 / 4 | 78.77 | 97.68 |
| [2002 Porsche 911 Turbo, red](https://bringatrailer.com/listing/2002-porsche-911-turbo-135/) | 42 | 8 / 8 / 26 | 4 / 18 / 20 | 76.78 | 96.55 |
| [2005 BMW M3, low sun](https://bringatrailer.com/listing/2005-bmw-m3-75/) | 63 | 5 / 40 / 18 | 24 / 33 / 6 | 78.00 | 97.78 |
| [2005 BMW M3, tree shade](https://bringatrailer.com/listing/2005-bmw-m3-90/) | 54 | 32 / 7 / 15 | 0 / 53 / 1 | 79.22 | 98.30 |
| [2006 Ford GT](https://bringatrailer.com/listing/2006-ford-gt-75/) | 74 | 13 / 31 / 30 | 65 / 9 / 0 | 73.93 | 94.30 |
| [2006 Ford GT Heritage](https://bringatrailer.com/listing/2006-ford-gt-heritage-edition-6/) | 73 | 38 / 23 / 12 | 59 / 12 / 2 | 75.14 | 95.24 |
| [2007 Porsche 911 GT3 RS](https://bringatrailer.com/listing/2007-porsche-911-gt3-rs-20/) | 79 | 27 / 18 / 34 | 55 / 24 / 0 | 77.57 | 97.51 |
| [2008 Porsche 911 GT3 RS](https://bringatrailer.com/listing/2008-porsche-911-gt3-rs-19/) | 72 | 25 / 9 / 38 | 2 / 44 / 26 | 75.96 | 95.72 |

The framing and lighting columns count Jev classifications. They describe appearances, without measured camera distances or light levels. The collection has 211 wide views, 166 tight views and 208 details. Jev labeled 257 direct, 225 mixed and 103 diffuse. The gallery links identify the sources. Panel and view numbers in the CSVs start at zero in each saved gallery. No third-party photos are distributed in this repository.

**Calculation.** For each criterion, exclude visibility below 0.70. Take the median rating for each physical car, then the median across the cars with evidence. This gives one vote per car even when one gallery has more photos. Repeat independently for matched panels and individual photos. For each model, subtract its rating from the corresponding reference and keep positive shortfalls. Include zero for a feature meeting or exceeding the reference. Average over visible features and subtract 50 times that mean from 100. A strong feature cannot compensate for another feature’s deficit. The benchmark profile itself scores exactly 100. A model with incomplete coverage cannot establish perfection.

**Calibration missed the absolute target.** Real panels averaged 76.90 on Raw 30 and 81.62 on the legacy composite. For the held-out test I removed each car’s four matched panels from the benchmark before comparing them. The 36 results ranged from 91.66 to 98.66. No independent photo panel reached 100. The matched metric expresses a distance from the reference profile. It leaves the original ratings unchanged. Neither the calibration nor the car selection supports treating 80 points as 80% realistic. The photos favor sports cars and lack equivalent vintage carriage, motorcycle, truck and full race-livery coverage.

**Framing check.** Matched body panels use the historical 1,280 × 720 layout, including the stretched quadrant for the old questions. The 20 new body questions refer to the other three panels. Ten new wheel questions use separate 736 × 360 axle images. I checked the real wheel centers and adjusted the crop locations before scoring. Some side frames recur when a gallery has few true profiles. The 36 close wheel panels averaged 81.67 raw versus 80.46 from the corresponding side views. They reuse close photos in overlapping pairs. This is a framing check, not an independent sample.

## Repeatability and rim identity

- **Unchanged images.** On 40 additional matched repeats, eight per family, median absolute movement was 0.33 points and the maximum was 2.53. The largest flagged deficit changed on five. The test used seed 919 and the original score-ordered ID list.
- **Blind matchups.** The same 40 left/right assignments gave the same overall winner in all 40. One geometry winner and one materials winner changed. The native GT4 versus MC3 geometry split is now 4–6. The MCLA versus MC3 materials split is now 6–4. Other splits are in the historical table below.
- **Wheels.** Each of the 1,262 vehicles received ten new ratings, including the 14 outside the whole-car set. Those 14 used a single 1,260 × 426 crop of the full side capture. The wheel-only photo comparison averaged 82.50, with 12,421 usable ratings out of 12,620. The separate two-order comparison again asks which rendering looks better than its native reference.

| Both orders | Restored | Source | Tie twice | Mixed | Same classification as before |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rim clarity | 955 | 17 | 87 | 203 | 1,192 |
| Overall wheel | 927 | 6 | 146 | 183 | 1,189 |
| Tire fit | 192 | 288 | 7 | 775 | 1,099 |

Jev again favored the restored rim on all 339 GT1 entries. Their mean face relief was only 0.704 against a 1.710 photo target. A clearer printed pattern can still lack apparent depth. In both runs the native source won overall in both orders on `f150`, `focus_wrc`, `gt4_mits0036` and `gt4_toyt0003`. This rerun also favored `gt4_lxus0006` and `lightning_svt`, previously mixed. Check those six together. Keep source identity as a separate requirement.

## Reproduction and evidence

Run `python3 tools/carmodels/car_photo_audit.py` from the repository root. The [offline calculator](../tools/carmodels/car_photo_audit.py) reconstructs both photo comparisons from the three CSVs. Use `--questions body` or `--questions wheel` to print the new question sets. Each key has a raw score and a `visible_` probability. The calculator ignores low-visibility values even though the CSV preserves them. `met` counts the visible criteria at or above the matched target. `largest_gap` names the most pronounced shortfall.

The live run requested `typesafe/jev-1.14` through [OpenRouter Decisions](https://openrouter.ai/docs/guides/community/jev) and received `typesafe/jev-1.14-20261014`. I used [Score](https://docs.typesafe.ai/primitives/score.md), [Noul](https://docs.typesafe.ai/primitives/noul.md) and Choice responses with opaque [image references](https://docs.typesafe.ai/images.md). All 1,248 saved sheet hashes matched the old CSV, and the 1,262 installed model files matched the reviewed candidate copies. I verified both row orders, answer IDs and types, score ranges and response IDs. The earlier structural readback remains historical.

| Saved responses | Calls | Input tokens | Output tokens | Recorded USD |
| --- | ---: | ---: | ---: | ---: |
| Legacy rubric | 1,248 | 5,480,675 | 356,928 | 0.230188 |
| Added body and wheel checks | 2,510 | 9,788,507 | 1,289,022 | 0.411117 |
| Unchanged repeats | 80 | 312,364 | 41,160 | 0.013119 |
| Cross-family pairs | 40 | 127,600 | 6,680 | 0.005359 |
| Native versus restored | 2,524 | 5,236,454 | 272,592 | 0.219931 |
| Real controls and individual views | 729 | 4,456,030 | 726,178 | 0.187153 |
| Total | 7,131 | 25,401,630 | 2,692,560 | 1.066868 |

Totals cover the retained responses. Probes, interrupted attempts and review tools are outside this accounting. Screenshots, the source manifest, raw responses and interactive galleries remain local. The following sections preserve the preceding audit for comparison.

---

## Historical results for PR 17

**12 December 2026 · [PR #17](https://github.com/nicolas-found42/frankenrace/pull/17) · [merge 0236ed4](https://github.com/nicolas-found42/frankenrace/commit/0236ed4d358c72333ba224fcc3158cb053ed0727)**

**The merged build averages 40.59/100 across 1,248 vehicles.** The previous build with generic wheels averaged 43.89. On the fixed 235-car sample the mean moved from 41.59 to 41.83. The highest score is 64.92 for `gt4_peug0011`. **No vehicle reached S or 100.**

**Against the generic build, 279 scores rose, one was unchanged and 968 fell.** The wheel assembly term accounts for 1.80 points of the 3.31-point decline and material separation for another 0.91. The evaluator flagged severe blur on 1,212 vehicles.

The exporter restored each car’s original rim design across all 1,262 vehicles. GT1 shows the tradeoff most clearly. Jev preferred all 339 restored GT1 rim faces to their soft native references in both viewing orders. Against the earlier generic 3D wheels, the same cars lost 4.38 whole-car points on the wheel criterion alone. The rubric rewards visible 3D brakes and spoke depth. It does not score resemblance to a particular car’s original wheel.

## Which comparison answers which question?

| Question | Coverage | Evidence |
| --- | ---: | --- |
| How good does the complete car look? | 1,248 | Four-view sheets scored against the original rubric |
| How did the original sample change? | 235 | Same catalog IDs, original versus merged |
| Which car looks better in a matchup? | 40 | Original cross-family pairings and side assignments |
| Is the native wheel design clearer? | 1,262 | Native reference versus restored, shown in both orders |
| Did the original wheel survive export? | 5,020 assemblies | Geometry, atlas and pivot readback |

The merged tree matches the reviewed head `46aea3b`. MCLA means Midnight Club Los Angeles, MC3 means Midnight Club 3 Remix, GT4 and GT1 are Gran Turismo 4 and the original Gran Turismo, and FR2 is Ford Racing 2. Family follows the catalog ID even when the body comes from another game.

## 1. Whole-car results

The columns compare the same 1,248 IDs. **Early V2** is the intermediate `78cc996` export. **Generic rims** uses the rendering changes through `832a686`, before the rim correction. **Restored rims** is the merged build. Change and up, same and down counts use the generic build as the baseline. No column represents the pre-PR main branch. Eligibility follows the original node-count rule. It excludes 14 two-node vehicles and still includes the Kawasaki ZX14, which has four wheel nodes. The wheel review includes all 1,262 IDs. Changes are calculated before rounding the means.

| Family | Cars | Early V2 | Generic rims | Restored rims | Change | Up / same / down |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| MCLA | 61 | 48.30 | 49.91 | 50.13 | +0.22 | 33 / 0 / 28 |
| MC3 | 83 | 43.00 | 45.44 | 43.87 | -1.56 | 27 / 0 / 56 |
| GT4 | 730 | 43.34 | 47.82 | 45.78 | -2.04 | 215 / 1 / 514 |
| GT1 | 339 | 30.19 | 33.59 | 26.65 | -6.94 | 1 / 0 / 338 |
| FR2 | 35 | 43.52 | 47.73 | 42.89 | -4.84 | 3 / 0 / 32 |
| All | 1,248 | 39.99 | 43.89 | 40.59 | -3.31 | 279 / 1 / 968 |

| Family | Median | P10–P90 | Range | S / A / B / C / D |
| --- | ---: | ---: | ---: | ---: |
| MCLA | 50.57 | 41.52–58.77 | 36.85–61.45 | 0 / 15 / 39 / 7 / 0 |
| MC3 | 43.72 | 35.40–52.08 | 30.16–58.95 | 0 / 3 / 46 / 34 / 0 |
| GT4 | 46.67 | 34.78–55.33 | 19.08–64.92 | 0 / 82 / 421 / 214 / 13 |
| GT1 | 25.14 | 17.89–38.69 | 12.16–50.63 | 0 / 0 / 21 / 95 / 223 |
| FR2 | 43.13 | 32.96–53.60 | 31.67–58.12 | 0 / 2 / 16 / 17 / 0 |
| All | 42.50 | 23.04–54.46 | 12.16–64.92 | 0 / 102 / 543 / 367 / 236 |

The overall mean gives each catalog ID equal weight. The 1,248 fresh sheets have 1,226 distinct SHA-256 hashes. There are 21 groups of identical images covering 43 IDs. Averaging within each group and then weighting each distinct image equally gives **40.72**. This check does not identify the reason for each duplicate.

GT4 contributes 730 observations. The original sample gives four families 50 observations each and FR2 35, so the two means answer different questions. Percentiles use the harness’s nearest sorted index. Grades use the unrounded composite with thresholds of 68 for S, 55 for A, 42 for B and 28 for C. Lower scores receive D.

### Changes on the original 235 cars

| Family | Cars | Original | Merged | Change | Up / same / down |
| --- | ---: | ---: | ---: | ---: | ---: |
| MCLA | 50 | 48.04 | 50.03 | +1.98 | 43 / 0 / 7 |
| MC3 | 50 | 43.38 | 44.55 | +1.17 | 36 / 0 / 14 |
| GT4 | 50 | 43.23 | 45.77 | +2.54 | 30 / 0 / 20 |
| GT1 | 50 | 30.34 | 26.24 | -4.10 | 8 / 0 / 42 |
| FR2 | 35 | 43.54 | 42.89 | -0.65 | 14 / 0 / 21 |
| All | 235 | 41.59 | 41.83 | +0.24 | 131 / 0 / 104 |

The original sample used seed `20261211` and stratified each family by donor status. All 235 newly rendered sheets matched the saved rerun byte for byte. The original results recorded 234 right-facing and one left-facing judgment, correcting the earlier claim of 235 right-facing. On the full merged set, Jev classified 1,238 as right-facing and flagged 49 sheets with at least one bimodal score. These are evaluator outputs.

### Original versus borrowed bodywork

| Family | Own body (n) | Donor body (n) | Wheel rating before → after |
| --- | ---: | ---: | ---: |
| MCLA | 50.13 (61) | — | 1.744 → 1.732 |
| MC3 | 42.58 (66) | 48.89 (17) | 1.904 → 1.763 |
| GT4 | 45.69 (719) | 51.69 (11) | 1.999 → 1.828 |
| GT1 | 23.80 (278) | 39.63 (61) | 1.936 → 1.061 |
| FR2 | 42.70 (32) | 44.91 (3) | 1.942 → 1.493 |
| All | 40.40 (1156) | 42.95 (92) | 1.961 → 1.601 |

Ninety-two vehicles use another model’s body. Each keeps its own wheel source. Group means describe different vehicles, so this split cannot establish the effect of swapping a body on any given car. The wheel rating is out of three and compares the generic and restored builds across each complete family.

## 2. What moved the score?

The first six rows are mean Jev ratings from zero to three. The last two show the share at or above 0.50 on the corresponding yes/no question. Those two diagnostics carry no direct score weight.

| Criterion | MCLA | MC3 | GT4 | GT1 | FR2 | All |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Body silhouette | 1.620 | 1.352 | 1.377 | 1.021 | 1.296 | 1.288 |
| Front and rear detail | 1.567 | 1.374 | 1.444 | 1.225 | 1.361 | 1.383 |
| Wheel assembly | 1.732 | 1.763 | 1.828 | 1.061 | 1.493 | 1.601 |
| Paint and clearcoat | 1.656 | 1.551 | 1.503 | 1.130 | 1.386 | 1.409 |
| Texture and livery | 1.263 | 1.080 | 1.242 | 0.707 | 1.255 | 1.087 |
| Material separation | 1.879 | 1.705 | 1.687 | 1.414 | 1.562 | 1.620 |
| Visible wheel depth | 95% | 70% | 76% | 0% | 51% | 55% |
| Modern HD standard | 38% | 7% | 11% | 0% | 3% | 9% |

### Contribution to the change from generic wheels

| Contribution in points | GT1 | All cars |
| --- | ---: | ---: |
| Body | -0.20 | -0.08 |
| Lamp and trim detail | -0.18 | -0.08 |
| Wheel assembly | -4.38 | -1.80 |
| Paint | -0.35 | -0.24 |
| Texture | -0.16 | -0.07 |
| Material separation | -1.64 | -0.91 |
| Net effect of penalties | -0.03 | -0.14 |

A one-point change in the wheel rating shifts the composite by five points before clipping. For GT1 the wheel term changed by −4.38 points and the remaining terms together changed by −2.57. Across the fleet those figures were −1.80 and −1.51. These are arithmetic contributions. A wheel change can also affect how the evaluator rates surrounding material or bodywork.

## 3. Defect signals

Each cell counts scores at or above **0.50 / 0.70**. The second count is included in the first. A flag directs visual review. A parked screenshot cannot establish a mesh collision or temporal flicker.

| Flag | MCLA | MC3 | GT4 | GT1 | FR2 | All |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Arch or body clipping | 2 / 0 | 31 / 2 | 270 / 9 | 223 / 47 | 17 / 0 | 543 / 58 |
| Window material | 0 / 0 | 1 / 0 | 35 / 3 | 25 / 3 | 2 / 0 | 63 / 6 |
| Lighting or depth conflict | 28 / 7 | 15 / 2 | 80 / 10 | 100 / 14 | 8 / 0 | 231 / 33 |
| Severe texture blur | 57 / 11 | 78 / 39 | 705 / 292 | 339 / 316 | 33 / 9 | 1,212 / 667 |

### Cars to review first

Rows 1–5 show the largest decreases. Rows 6–10 show the largest increases. The wheel column isolates the weighted change from that one criterion. Small differences need caution. On a fresh repeat of 40 unchanged sheets, eight from each family, the median absolute change was 0.66 points and the largest was 2.29. Three cars crossed a grade boundary. The repeat shifted the mean by +0.14 points. In the full comparison 702 declines exceeded that observed maximum. This small control measures repeatability. It cannot establish a confidence interval for the fleet mean.

| ID | Generic | Merged | Change | Wheel points |
| --- | ---: | ---: | ---: | ---: |
| `gt_simulation_mecln` | 46.07 | 27.07 | -19.00 | -7.40 |
| `gt_simulation_afo7n` | 48.93 | 31.86 | -17.07 | -4.45 |
| `mach1_sixty` | 50.00 | 34.37 | -15.63 | -7.90 |
| `gt_simulation_sipzr` | 30.60 | 15.43 | -15.17 | -5.60 |
| `mach1_agent` | 56.57 | 41.61 | -14.96 | -7.40 |
| `gt4_re_0006` | 47.03 | 55.08 | +8.05 | +0.95 |
| `gt4_niss0050` | 48.22 | 55.90 | +7.68 | +1.55 |
| `gt4_asmt0004` | 47.14 | 54.55 | +7.41 | +0.70 |
| `gt4_hond0040` | 46.66 | 53.97 | +7.31 | +2.10 |
| `gt4_re_0009` | 48.82 | 55.86 | +7.04 | +0.40 |

### Lowest and highest five per family

Each list starts at the extreme. These rankings use all eligible IDs.

| Family | Low to high | High to low |
| --- | ---: | ---: |
| MCLA | `mcla_vp_kaw_ninja_zx14_06` 36.85<br>`mcla_vp_chv_camaro_06_dub` 37.47<br>`mcla_vpd_lr_sport_08` 37.85<br>`mcla_vpd_buk_riviera_63` 38.88<br>`mcla_vp_vw_scirocco_88` 39.50 | `mcla_vpd_mit_evox_08` 61.45<br>`mcla_vpd_aud_s5_08` 61.08<br>`mcla_vp_mbz_sl65_07` 59.98<br>`mcla_vp_vw_golf_07` 59.64<br>`mcla_vpd_am_db9_08` 59.46 |
| MC3 | `mc3_vp_esprit_04` 30.16<br>`mc3_vp_d_f355_98` 31.40<br>`mc3_vp_d_diablo_98` 31.83<br>`mc3_vp_cad16_04` 31.86<br>`mc3_vp_wcc_cfl_03` 32.67 | `mc3_vp_gs430_04` 58.95<br>`mc3_vp_skyline_02` 56.41<br>`mc3_vp_d_magnum_05` 55.27<br>`mc3_vp_sc430_04` 54.65<br>`mc3_vp_fleetline_49` 53.25 |
| GT4 | `gt4_mits0021` 19.08<br>`gt4_ream0001` 21.39<br>`gt4_dome0001` 23.30<br>`gt4_peug0001` 24.19<br>`gt4_lnca0001` 25.64 | `gt4_peug0011` 64.92<br>`gt4_vw_0015` 62.23<br>`gt4_nism0004` 61.92<br>`gt4_hond0064` 61.45<br>`gt4_re_0008` 61.35 |
| GT1 | `gt_simulation_tsprr` 12.16<br>`gt_simulation_hcvor` 12.44<br>`gt_simulation_tsplr` 13.33<br>`gt_simulation_ns15r` 13.35<br>`gt_simulation_s_v4n` 13.51 | `gt_simulation_hnsnn` 50.63<br>`gt_simulation_hnsxn` 48.90<br>`gt_simulation_nv12n` 47.85<br>`gt_simulation_tceen` 46.47<br>`gt_simulation_mgtmn` 46.05 |
| FR2 | `powerstroke` 31.67<br>`49_coupe_movie` 31.97<br>`49_coupe` 32.60<br>`f350` 32.96<br>`mach1_sixty` 34.37 | `lightning_svt` 58.12<br>`f100_1956` 58.00<br>`thunderbird_movie` 54.51<br>`ford_gt` 53.60<br>`f150` 51.08 |

## 4. Blind matchups on the original sample

Each cell gives **A wins / B wins / ties**. The forty pairs use seed `998877` and preserve the original two IDs and randomized left/right placement. Reassembling the pairs from the fresh front and wheel renders reproduced every current pair image byte for byte. These matchups compare different vehicles. The wheel tests below compare versions of one vehicle.

| A versus B | Geometry | Materials | Overall |
| --- | ---: | ---: | ---: |
| MCLA vs native GT4 | 6 / 4 / 0 | 6 / 4 / 0 | 6 / 4 / 0 |
| MCLA vs native MC3 | 6 / 4 / 0 | 7 / 3 / 0 | 6 / 4 / 0 |
| MCLA vs native GT1 | 5 / 0 / 0 | 5 / 0 / 0 | 4 / 1 / 0 |
| MCLA vs GT1 with donor | 4 / 1 / 0 | 3 / 2 / 0 | 3 / 2 / 0 |
| Native GT4 vs native MC3 | 3 / 7 / 0 | 8 / 2 / 0 | 4 / 6 / 0 |

The five donor-body GT1 matchups are too few to establish parity with MCLA. The merged GT1 entries won two of those five overall, compared with three in the original audit.

## 5. Restored rim identity and appearance

The reference uses catalog geometry, the corrected material lookup, no donor and no extra wheel profiling. The restored version uses the final body selection and refinement. The previous generic wheels are a separate whole-car baseline. The [rim study](../specs/original-rim-research.md) explains the source selection, filtering and fitting rules.

- All **3,664 modeled wheels** retained the original indexed triangle corners after accounting for radius and width. Material kind, color, texture presence and clearcoat matched. The largest per-wheel mean nearest-texel RGB difference at sampled corners was at most 1.62 on a 0–255 scale.
- All **1,356 GT1 painted faces** matched their own processed tiles byte for byte. The maximum deviation from the source fan’s fitted UV mapping was below 0.60 source pixels per axis. This checks image packing and alignment. It cannot establish whether filtering invented surface detail.
- All **3,070 caliper pivots** matched their wheels. The relative positions of all four hubs agreed with the selected body within 0.001 mm after centering and normalizing wheelbase. This leaves absolute placement and dynamic clearance to test separately.

### Wheel comparisons in both orders

| Both orders | Rim clarity | Wheel quality | Tires and fit |
| --- | ---: | ---: | ---: |
| Restored | 951 | 926 | 188 |
| Reference | 19 | 4 | 286 |
| Tie twice | 87 | 155 | 8 |
| Mixed | 205 | 177 | 780 |

| Family | Entries | Restored | Reference | Two ties | Mixed |
| --- | ---: | ---: | ---: | ---: | ---: |
| MCLA | 64 | 1 | 0 | 37 | 26 |
| MC3 | 94 | 40 | 3 | 17 | 34 |
| GT4 | 730 | 561 | 7 | 32 | 130 |
| GT1 | 339 | 339 | 0 | 0 | 0 |
| FR2 | 35 | 10 | 9 | 1 | 15 |
| Donor subset | 92 | 76 | 3 | 5 | 8 |

Each comparison used 1920 × 1080 side captures at yaw 1.50, pitch 0.07 and distance 4.5. Two visible axle crops shared a row. Two-wheel entries used one wider crop. A hash chose the first ordering. The second reversed the same pixels. Mixed includes a preference paired with a tie and opposite winners. Both orders use the same evaluator. The donor subset overlaps the family rows.

**Fit remains uncertain.** The source won more consistent fit judgments and 780 results changed with order. Jev preferred the source twice for overall wheel quality on `f150`, `focus_wrc`, `gt4_mits0036` and `gt4_toyt0003`. The Focus also changed body. On a targeted 86-car panel, removing brake inserts won 30 fit comparisons and lost eight, but won zero overall and lost 41. In a 151-car lighting test the previous renderer won 10 rim comparisons and lost 55. These panels deliberately included weaker cases.

## 6. What the renders show and what to test next

Parentheses give the merged score and its change from the generic-wheel build. The observations below come from direct inspection of the rendered sheets. The proposed tests have not been run across the fleet.

1. **GT1 wheel faces.** `gt_simulation_tsplr` (13.33, -9.27) has its white five-spoke face back. Bright speckling remains on the tire and the door graphic is soft. The dark spokes on `gt_simulation_tsprr` (12.16, -9.54) merge into the shadow behind the rim. Test separate rubber and rim masks on both cars. Preserve the cap, spoke count and outer lip. Require a second, oblique capture before accepting modeled depth inferred from a printed face.
2. **Bodywork and materials.** `mc3_vp_viper_03` (34.66, -0.35) now has a continuous hood and grille. The prior missing-nose diagnosis is historical. Its corners remain sharp. `gt4_hond0005` (43.02, -3.75) retains gold spokes and darker lamp covers. Inspect the same surfaces in motion to distinguish stable reflections from depth conflicts.
3. **Framing.** On the FR2 Powerstroke, the audit crop cuts off much of the front wheel. On the Kawasaki ZX14 the same crop contains a motorcycle wheel. Keep the original framing for historical comparisons and run the hub-centered view separately before diagnosing either vehicle.
4. **Fit and detail.** Start with `gt_simulation_tsprr` (12.16) and the family minima above. Compare full side views with steering and suspension travel, then check mesh clearance. Review texture blur separately from wheel depth so improvements to one cannot hide losses in the other.

## Method and reproducibility

- The local harness used `typesafe/jev-1.14`. The recorded revision was `typesafe/jev-1.14-20261014`. Image handles hid catalog names and family labels from the evaluator. Visible liveries can still identify a car.
- At Dijon-Prenois, each whole-car sheet has two 640 × 360 three-quarter views, a reduced side view and a 486 × 360 crop stretched to 640 × 360. The stretch affects apparent roundness. Use the original side capture for geometry. The camera uses yaw 0.55, 1.57 and 2.55, pitches 0.16, 0.07 and 0.18, distances 3.8, 4.0 and 3.8, daylight at 13.5 hours, eight parked steps and no HUD.
- Body silhouette and texture sharpness each carry 20%. Front and rear detail, wheel assembly, paint and material separation each carry 15%. Divide the weighted result by three and multiply by 100. For each defect, subtract twice the probability above 0.50 times its cap. Arch and lighting caps are eight points each. Window and blur caps are ten each. Clamp to 0–100.
- All 1,248 sheets were rendered again. The 235 matching sheets reused their verified scores. The remaining 1,013 received new judgments. Every composite, grade and bimodal flag was recomputed from the stored answers. The [comparison tool](../tools/carmodels/compare_car_audits.py) checks ID and evaluator agreement. The [earlier study](../specs/car-model-fidelity-research.md) documents the prior runs and resolution controls.
- The per-car files, frame captures and raw responses are local. The public [PR evidence](https://github.com/nicolas-found42/frankenrace/pull/17) includes 21 native frames. Its earlier whole-car table predates this merged-build rerun.

| Current evidence | Input tokens / output tokens / recorded USD |
| --- | ---: |
| 1,248 whole-car judgments | 5,480,675 / 356,928 / $0.230188 |
| 40 cross-family matchups | 127,600 / 6,680 / $0.005359 |
| 2,524 wheel comparisons | 5,236,454 / 272,592 / $0.219931 |
| 40 unchanged-sheet repeats | 175,671 / 11,440 / $0.007378 |

Usage covers the listed responses, including reused scores. It excludes earlier builds and alternative treatments.
