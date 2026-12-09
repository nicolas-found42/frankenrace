# Original Gran Turismo exterior height

The stock builder records 178 GT1 and 730 GT4 original-game exterior heights. It converts the source integers from millimetres to metres and retains distinct GT1 and GT4 source tags. Exterior height is vehicle geometry. The simulation's center-of-gravity height remains a separate input.

| Game and source | Exact native field | Stock coverage |
| --- | --- | ---: |
| GT1 US Rev 1 CARINF, section 13 SPEC | Unsigned little-endian 16-bit millimetres at record +0x0E | 178 of 339 |
| GT4 PAL SCES_517.19 GT4_EU2560 default CHASSIS | Signed little-endian 16-bit millimetres at row +0x02 | 730 of 730 |

GT1 first checks the exact native five-character code in SYSTEM and the 424-byte SPEC row. The menu uses this native base specification to display dimensions. The original RACING equipment join identifies 159 of the 161 roster bodies without their own SPEC. That equipment maps race body and chassis settings including width and tread. It gives no independent race-body exterior height. Copying a base road SPEC's height into those race records would assign a different vehicle's dimension. The remaining two have neither an exact native height nor that race equipment link. [Native GT1 metadata and menu consumers](https://github.com/nicolas-found42/carmodels/blob/main/research/gran-turismo-model-data.md) · [GT1 original race body extraction](../gt1-race-bodies.md)

GT4 resolves the exact model code through the British locale's VARIATION model ID and car label, then follows the original GENERIC_CAR→DEFAULT_PARTS→CHASSIS links. The separate **display height** field is a signed 16-bit integer at CHASSIS +0x0A. It agrees on 696 rows, is zero in 31, and differs numerically in three. For example, the CLK-GTR race record has 1102 mm in CHASSIS, 1119 mm on the display field and 1003.39 mm in the CAR4 collision Y-span. The two NSX-R Prototype LM records also differ between CHASSIS and display. The recorded field applies to the exact original default car. An open-top asset, subsequently changed tyres or suspension, and unrestricted paint/body variants do not supply updates. Standalone race cars with their own exact default CHASSIS remain game-native readings. [GT4 table roles and field descriptions](https://nenkai.github.io/gt-modding-hub/concepts/specdb/#chassis) · [Source layout check](https://github.com/Nenkai/PDTools/blob/ffe0bb26/PDTools.SpecDB/Core/Mapping/Tables/Chassis.cs) · [Original GT4 car archive](https://github.com/nicolas-found42/carmodels/blob/main/games/gran-turismo-4/README.md)

The 730 exact showroom preview digests corroborate the distinction between model and nominal height. The separate VARIATION model height and CAR4 collision Y-span agree to **0.08 mm** for all 730 bodies. Those model extents differ from the native CHASSIS height by a median **152 mm**, with 679 above a 50 mm absolute difference. The Dodge Viper GTS-R Team Oreca has a 2423.3 mm VARIATION extent against 1142 mm in CHASSIS. The path neither estimates a ground offset from the rendering nor treats any tallest mesh point as the roof. The native Viper's outlier does not identify what part extends its collision model. [Original preview decoder and limits](https://github.com/nicolas-found42/carmodels/blob/main/research/gran-turismo-4-previews.md)

### GT1 bodies without their own SPEC

Replaying the original body selector and active SPEC constructor across **961 configurations** yielded **188 selections covering 159** of the 161 bodies. The active height word at +0x0E remained identical to the base SPEC in every configuration. The original RACING commands update other chassis fields and leave the base height intact. A rule that takes the single common height across equipment selections would propagate the base reading to all 159 bodies. [Original instruction replay](../../tools/carmodels/check_gt1_race_bodies.py) · [RACING command table](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_db_lookup.c#L89)

A disc-verified join on both day and night model bytes found two matches to bodies with a SPEC. Including the matching texture bytes left one. The Viper GTS Racing Modification `dvpgr` shares its model with the standalone `d-pgr` GTS-R, but their configured masses are 984 and 1249 kg and their equipment differs. The racing modification inherits the GTS road SPEC's 1193 mm. The FIA's Viper GT2 forms list separate suspension and bodywork extensions. The one complete graphic match, `c-67n` to `cc67n`, has no original equipment selection for `c-67n`. Chevrolet's 1967 production dimension sheet separates roof configurations and lists the coupe at 49.6 in at design load and 51.2 in at curb. The graphic match establishes a shared asset, and the archive leaves its configured standing pose unresolved. The remaining standalone body, `a-odn`, has neither a fitted equipment record nor a paired model match. **No additional variant height qualified.** [GT1 body and chassis replay](../gt1-race-bodies.md) · [FIA Viper GTS documents](https://historicdb.fia.com/car/chrysler-dodge-viper-gts) · [Chevrolet 1967 dimensions, p. 14](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1967-Chevrolet-Corvette.pdf#page=14)

## Independent physical comparisons

An independent source panel covers 28 GT rows in 24 body groups. GT1/GT4 native heights match 20 points exactly, with **1.75 mm mean absolute error** and **21 mm maximum**. Across the 27 GT4 controls, collision Y-span mean absolute error is **145.52 mm**. The four GM design-load measurements remain in the comparison. They carry a method-specific load condition and are held from the independent physical override set. Among the accepted physical inputs only, the native mean error is 1.36 mm over 24 IDs. This is a measured control panel, with no fleet-wide accuracy claim. [Independent physical sources and conditions](../physical-height/receipt.json)

| Control | Original-game height | External nominal source |
| --- | ---: | ---: |
| GT4 1991 Acura NSX | 1170 mm | 1170 mm, Acura US press kit |
| GT1 Honda NSX '91 | 1170 mm | 1170 mm, period Honda Japanese specification for the first-generation launch car |
| GT4 Mazda 787B '91 | 1003 mm | 1003 mm, Mazda's 1991 chassis 787B-002 with its stated race tyres |
| GT4 Subaru 22B-STi | 1390 mm | 1390 mm, Subaru's 1998 launch grade |
| GT1 1996 Corvette road coupe | 1212 mm | 1177 mm, GM AAMA H101 exterior height at EPA loaded weight |
| GT4 1996 Corvette Grand Sport | 1176 mm | Production road-body reference of 46.3 in, subject to body, tyre and load definition |

[Acura 1991 US press kit](https://acuranews.com/en-US/releases/1991-acura-nsx-specifications) · [Honda Japan 1990 press information](https://www.honda.co.jp/factbook/auto/NSX/19900913/ns90-036.html) · [Mazda original 787B specifications](https://www.mazda.com/en/experience/mspr/motorsports/lemans/mazda787b/) · [Subaru 22B launch release](https://www.subaru.co.jp/news/archives/98_1_3/3_16_1.html) · [GM 1996 Corvette AAMA H101](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1996-Chevrolet-Corvette.pdf#page=144) · [Period Grand Sport road-test grade](https://www.roadandtrack.com/new-cars/reviews/a9823/1996-chevrolet-corvette-grand-sport/)

The Nissan Be-1 standard roof and canvas-top sources differ by 25 mm despite the same other dimensions. The Nissan 1989 road R32 and 1991 competition exhibit both print 1340 mm, so height agreement alone cannot distinguish the applicable grade. The published 2012 European approval measurement convention puts the vehicle on level ground at mass in running order, uses the maker's tyre pressures, and excludes the radio/navigation antenna. This describes an explicit external measurement convention. Game values carry no general roof-equipment, tyre-pressure or antenna protocol in their source records. [Nissan standard roof](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/Be_1_standardroof.html) · [Nissan canvas top](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/Be_1.html) · [Nissan road R32](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/skyline_gt-r_1989.html) · [Nissan competition R32](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/skyline_gt-r_1991.html) · [EU dimensional measurement and antenna exclusions](https://www.legislation.gov.uk/eur/2012/1230/annexes/adopted?timeline=false)

## Reproduction

The retained receipt names each exact ID and original integer. Its GT1 row locators are the zero-based SPEC row and height word's section byte offset. Its GT4 row locators are the two original DEFAULT_PARTS and CHASSIS IDs. Offline verification compares the retained receipt with the stock asset, including source tags and absent rows. The optional donor replay rebuilds that same receipt from the pinned local tables and independently reads the alternate display and render fields. [Exact row receipt](receipt.json)

```sh
python3 -B tools/carmodels/check_gt_height.py --receipt-only
python3 -B tools/carmodels/check_gt_height.py --with-render-bounds \
  --physical-controls evidence/vehicle-sources/physical-height/receipt.json \
  --output /tmp/gt-height-comparison.json
python3 -B tools/carmodels/extract_gt_stock.py --output /tmp/gt-stock.json
cmp /tmp/gt-stock.json assets/gt_stock.json
python3 -B -m unittest discover -s tools/carmodels -q
```
