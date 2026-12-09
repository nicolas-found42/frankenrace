# Overall height in Ford Racing 2 and Midnight Club

Five manufacturer dimensions qualified in a bounded scan of the sources already cited for 193 vehicles. One independently sourced Audi R8 height already qualified in the main physical-height panel and serves as an additional control here. Transport Canada's structured vehicle specifications produced zero further qualified values for these games. The original models provide useful vertical geometry at scale, but their neutral pose and complete appearance do not establish a factory measurement condition. [Five source records and exclusions](manufacturer-supplement.json) · [Main physical-height panel](README.md)

| Game | Original model assemblies | Exact factory controls | Roof-to-tire MAE | Bare-body MAE |
|---|---:|---:|---:|---:|
| Ford Racing 2 | 35 | 1 | 59.0 mm | 150.4 mm |
| Midnight Club 3 Remix | 94 | 2 | 28.8 mm | 142.8 mm |
| Midnight Club LA | 64 | 3 | 7.8 mm | 149.1 mm |
| Total | 193 | 6 | 23.4 mm | 147.2 mm |

The six controls are distinct production bodies. Five come from the supplement and the R8 overlaps the main panel only. Each original-model method was evaluated against the same six heights, with source identity and measurement conditions selected independently of the geometry residuals. All six have named tire geometry. The bare-body box removes the wheels, the ground-referenced method measures from the median of the tire bottoms, and the complete assembly spans its lowest and highest visible geometry. On these controls the full assembly, the lowest tire and the median tire methods made identical predictions. Across the six, four estimates were within 25 mm and five within 50 mm. Reading roof Y directly from the preview root happened to reduce MAE to 16.0 mm, driven by the two MC3 controls. The preview root has no established physical ground convention across all three games.

| Factory configuration | Exterior height | Original roof to median tire |
|---|---:|---:|
| Ford Racing 2 MY2002 Crown Victoria retail sedan | 1.44272 m curb | 1.501709 m |
| MC3 MY2005 Chrysler 300C RWD | 1.483 m curb | 1.523820 m |
| MC3 MY2005 Scion tC | 1.41478 m nominal | 1.431644 m |
| MCLA MY2008 Audi R8 4.2 FSI quattro | 1.252 m unladen | 1.256836 m |
| MCLA MY2006 Dodge Charger SRT8 | 1.479 m curb | 1.462891 m |
| MCLA US MY2007 Mercedes-Benz S600 W221 | 1.4732 m nominal | 1.470703 m |

The geometry comparison uses indexed triangles in the selected scene and composes original node transforms. All 35 FR2 model previews bind to hashed source POLY records, of which 33 expose separately named static tire surfaces. The PCK VIF positions and native neutral bone transforms reproduce the MC3 body roof path on all 94 cars. The XRSC vertices reproduce the MCLA top point in the preview part transform for all 64, with wheel centers verified against the original bones. MCLA's preview scales tire radius from each axle anchor's height, producing a constructed level ground plane. MC3 has nine assemblies whose highest and lowest tire contact points differ by more than 10 mm. FR2's separate collision-sphere method gives 2.10 m on the Crown Victoria, 657 mm above the published curb height.

**Variant and condition failures.** The same stock 1996 Impala SS WX3 yields 1.443 m in MC3 and 1.615 m in MCLA, a difference of 172 mm. The MCLA maximum reproduces from the native fender resource. GM lists H101 as 1.389 m at EPA loaded vehicle weight, so that control stays outside the curb/nominal panel. The separate police body rises higher in MC3. Likewise, the S600 DUB preview lies within 9 mm of the stock nominal height despite incompatible equipment, which shows why a close numerical match cannot establish production identity. The Magnum's published inches and millimetres disagree beyond rounding. The Viper and Thunderbird controls leave roof configuration unresolved. [GM Impala engineering kit](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1996-Chevrolet-Impala.pdf#page=39) · [S600 period brochure](https://www.auto-brochures.com/makes/Mercedes_Benz/S-Class/Mercedes%20Benz_US%20S-Class_2007_2.pdf#page=40) · [Magnum dimensions](https://s3.amazonaws.com/chryslermedia.iconicweb.com/mediasite/specs/2005MagnumSpecs.pdf#page=4)

**Structured records.** The pinned Canadian vehicle specifications projection yielded height candidates for 2 FR2, 11 MC3 and 19 MCLA IDs. The prior identity/geometry gate classified 16 of these as Canadian geometry corroboration only. There was no independently qualified matching market and load condition for a new height. The Canadian field has centimetre granularity and excludes radio antennas and optional roof racks. NHTSA's Canadian vehicle spec endpoint uses the same data. [Canadian CVS guide](https://open.canada.ca/data/dataset/913f8940-036a-45f2-a5f2-19bde76c1252/resource/15dd7a58-f8c1-4ff0-84bf-200198ea17fb/download/guide_to_the_canadian_vehicle_specifications_databaseen.pdf) · [NHTSA vPIC](https://vpic.nhtsa.dot.gov/api/)

The supplement stores source URLs, PDF digests, original values and source-defined conditions. The tracked offline check compiles that evidence. The native geometry comparison was a local experiment using original assets and is summarized above. It adds no game-derived production heights.

```sh
python3 -B tools/vehicle_specs/height_sources.py --check
python3 -B -m unittest discover -s tools/vehicle_specs -p test_height_sources.py
```
