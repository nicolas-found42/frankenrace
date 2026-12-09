# Independently published exterior height

The bulk profile adds **30 published exterior heights** for exact catalog vehicles. Each record carries the measured quantity, original URL, source-defined loading or configuration, and a separate runtime `height_source`. Suspension geometry, centre of gravity, roof mesh bounds, and clearance remain separate quantities.

| Authority | Accepted IDs | Height basis |
| --- | ---: | --- |
| Swiss FEDRO type approvals | 6 | One invariant height throughout the already-qualified approval revisions |
| Nissan Heritage exhibits | 8 | Published overall height of an identified production exhibit, with loading unstated |
| Toyota Japanese grade and launch specifications | 4 | Nominal overall height for verified Japanese stock grades |
| Chevrolet, Honda, Acura and Mazda | 6 | Period road-model or exact Mazda 787B dimensions, with the recorded setup where provided |
| Audi production specifications | 1 | US MY2008 V8 coupé unloaded height, corroborated by same-model Audi Canada and German documents |
| Ford, Chrysler, Dodge, Scion and Mercedes-Benz | 5 | US production curb or nominal height from exact-year manufacturer documents |

The Swiss VTS measurement convention uses unladen running order. Its Article 7 definition includes fluids, at least 90% fuel, qualifying equipment and a conventional 75 kg driver. The source records are height approval values in millimetres under that convention. A foldable or aftermarket accessory can change the actual envelope. For JP approval comparisons the cited 2008 MLIT text defines height above a flat surface to the highest applicable point, takes the unladen vehicle, excludes flexible antennae, and checks operating positions of folding equipment. That text documents the measurement convention. The older manufacturer specification tables rarely disclose setup or accessory inclusion, and the receipts preserve that uncertainty. [Swiss period VTS Articles 6–7](https://www.fedlex.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/1995/4425_4425_4425/20030401/de/pdf-a/fedlex-data-admin-ch-eli-cc-1995-4425_4425_4425-20030401-de-pdf-a.pdf#page=6) · [MLIT Article 162](https://www.mlit.go.jp/jidosha/kijyun/saimokukokuji/saikoku_162_00.pdf#page=1)

## Match and setup controls

- The 2005 E60 M5's game and publication values differ by 21 mm. Swiss approval and BMW independently give 1,469 mm for the EU-unladen sedan. BMW reports 1,512 mm for the later Touring. The runtime uses the sedan authority, with the original game value preserved in the stock layer. [Swiss exact approval](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1BB271.json) · [BMW E60 and E61 specifications](https://www.press.bmwgroup.com/deutschland/article/attachment/T0178809DE/265156#page=18)
- Swiss approvals span 1,390–1,410 mm for the CL600 and 1,366–1,384 mm for the CLK55. Applicable M3 approvals report 1,363 mm or 1,372–1,377 mm. No single source configuration can be selected from these receipts. The Nissan Be-1's solid and canvas roof exhibits differ by 25 mm despite the same year, length, width and wheelbase. [Approval and exhibit intervals](receipt.json)
- The Nissan 1989 street BNR32 and a 1991 racing exhibit both give 1,340 mm. A height-only test would pass the wrong exhibit. The Toyota ist 4WD shares the 2WD's grade name, year, length and wheelbase, yet stands 5 mm higher. The two accepted Japanese Mazda RX-8 grades have different engines and wheels but share a published 1,340 mm. [Road BNR32](https://www2.nissan-global.com/EN/HERITAGE_COLLECTION/skyline_gt-r_1989.html) · [Group A exhibit](https://www2.nissan-global.com/EN/HERITAGE_COLLECTION/skyline_gt-r_1991.html) · [Toyota ist grade table](https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/car/id60000221/index.html) · [Mazda Japanese grade table](https://newsroom.mazda.com/ja/publicity/release/2003/200304/0409.html)
- Four period Chevrolet AMA records publish design-height values. Those exact road-body results enter the native comparison. A load-equivalent running-gear import would require the conditions of those design rows, so they stay out of the published overlay. The 1990 ZR-1's distinct Chevrolet brochure column gives 46.8 in at an unspecified load. Chevrolet's 1963 AMA definitions illustrate why overall dimensions and load require separate qualification. [1963 AMA loading instructions](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1963-Chevrolet-Corvette.pdf#page=39) · [1969 Corvette design height](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1969-Chevrolet-Corvette.pdf#page=143) · [1990 ZR-1 brochure](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1990-Chevrolet-Corvette.pdf#page=155)
- The original Mazda 787B Le Mans chassis gives a race-specific nominal height of 1,003 mm. That exact match carries its own race setup category. The Group A road-name collision, the GT4 C2 race-body variant, and unspecified prototypes are withheld. [Mazda Le Mans chassis data](https://www.mazda.com/en/experience/mspr/motorsports/lemans/mazda787b/) · [Negative controls](receipt.json)

### Midnight Club Los Angeles 2008 Audi R8

The stock asset's archive code `vp_aud_r8_08` and display title identify the first-generation MY2008 Audi R8. Rockstar's period release identifies the unlockable R8. Audi's North American MY2008 filing identifies the Type 42 two-door body and 4.2 FSI V8. Audi USA dates the US V10 introduction to 2010. The precise game market and gearbox remain unresolved. The measured dimensions agree across the verified US, Canadian and German sources, including the two original transmissions. [Rockstar release](https://ir.take2games.com/static-files/9d696ccf-8bd0-4920-8f03-63f8d7a7f449#page=1) · [Audi North American MY2008 filing](https://static.nhtsa.gov/nhtsa/downloads/MfrMail/ORG10544.pdf) · [Audi USA model history](https://www.audiusa.com/en/models/r8/r8-heritage/2024/overview/)

The compiled chassis width is **1.904 m** excluding mirrors, visual width is **2.029 m** including mirrors, and overall unloaded height is **1.252 m**. Audi Canada's factory drawing reports all three in metric units. Audi of America's same-year brochure labels the matching dimensions in inches, its owner’s manual explicitly specifies unloaded height, and the German V8 technical sheet gives the same metric chassis width and unloaded height for both transmissions. The Audi of America service-training guide lists **1.249 m** without a load convention. The explicitly unloaded production figure supplies the compiled height. The same brochure's mirror-inclusive width and the later 1.930 m V10 body width are negative controls for the chassis width. [Audi Canada dimensions](https://www.centuryu.com/uploads/1/4/4/6/144698822/2008_r8.pdf#page=4) · [Audi of America MY2008 brochure](https://xr793.com/wp-content/uploads/2024/01/2008-Audi-R8.pdf#page=31) · [2008 owner’s manual dimensions](https://www.manualslib.com/manual/3383062/Audi-R8-2008.html?page=256) · [Audi V8 technical data](https://www.ausmotive.com/downloads/Audi/R8-tech-data.pdf#page=1) · [Audi 2008 service-training guide](https://studylib.net/doc/28588270/ssp-99b703-the-2008-audi-r8-vehicle-introduction)

### Five additional US production vehicles

The source scan covered 193 original assemblies from three games. The six matched factory controls and the cross-game Impala comparison quantify the limits of measuring height from geometry. [Original models and method comparison](other-games.md)

| Catalog vehicle | Published height | Basis |
| --- | ---: | --- |
| Ford Racing 2 MY2002 Crown Victoria | 1.44272 m | Ford's 56.8 in curb height for the regular-wheelbase retail sedan |
| Midnight Club 3 Remix MY2005 Chrysler 300C | 1.483 m | Chrysler's RWD 5.7 L production car at curb weight with standard tires |
| Midnight Club 3 Remix MY2005 Scion tC | 1.41478 m | Scion's 55.7 in nominal overall height. Owner’s manual rounds it to 1,415 mm |
| Midnight Club Los Angeles MY2006 Dodge Charger SRT8 | 1.479 m | Dodge's stock SRT8 curb height with standard tires |
| Midnight Club Los Angeles MY2007 Mercedes-Benz S600 | 1.4732 m | Mercedes-Benz's 58.0 in nominal US W221 long-wheelbase height. Suspension setting and load unspecified |

The S600 uses the native `_07` code, the stock W221 body and the long-wheelbase side elevation to resolve the catalog caption “2006 S600.” The separate DUB asset retains its own body and suspension identity. Likewise, the generic MC3 Charger has no SRT8 qualification, and GM’s 1,389 mm Impala SS H101 applies at EPA loaded vehicle weight. Both games’ Impala SS inputs remain outside the external-height overlay for that measurement. The compiler resolves each supplemental height from its original page, unit and scalar and confirms each exact catalog code and class. [Manufacturer supplement](manufacturer-supplement.json) · [Mercedes-Benz original geometry receipt](../midnight-overhang/oem-admission.json) · [Scion owner’s manual](https://www.carmanualsonline.info/toyota-tc-2005-owners-manual-in-english/25)

### 2000 Ford SVT Mustang Cobra R

The authored U.S. production Cobra R profiles for GT4 (`gran-turismo-4/gt4_ford0008`) and Ford Racing 2 (`ford-racing-2/cobra`) use **52.2 in overall height (1.32588 m)** and **59.7 in front and rear track (1.51638 m each)**. Ford's production release identifies the 5.4 L V8, six-speed and single street-legal body. Both April 2000 magazines publish the same height for this configuration. Road & Track's General Data panel supplies both tracks. These are nominal published dimensions at 0.1 in resolution. The sources may share a specifications sheet and give no dimension measurement method or load condition. Road & Track separately labels 3,610 lb curb, 3,790 lb test mass and with-driver weight distribution. [Ford production release](https://www.theautochannel.com/news/press/date/20000315/press010429.html) · [Car and Driver Dimensions](https://www.caranddriver.com/reviews/a15140269/ford-svt-mustang-cobra-r-road-test/) · [Road & Track General Data](https://bringatrailer.com/wp-content/uploads/2020/10/16019223032498ef18cadCobra-R-04012000-73-scaled.jpg)

The same-year Ford brochure's regular 4.6 L, five-speed Cobra table gives 53.2 in for the coupe, 53.5 in for the convertible and 59.9 in on both axles. The FR500 development car shares the Cobra R's published 52.2 in height but its 61.0/60.8 in tracks distinguish it. Both variations are excluded by identity. This cross-game case is outside the frozen bulk compiler and 28-ID native comparison. [Ford Heritage Vault regular Cobra table](https://fordheritagevaultmedia.com/api/links/c29a9048c4864d89915b29f4f39330e4/uuid/42c9b24fa97b422e860fb3733c76bee0/access#page=16) · [Car and Driver FR500 test specifications](https://www.terminator-cobra.com/FR500%20C%26D%20February00.pdf#page=7)

## Reach and native comparison

The pinned Nissan archive contains 227 measured heights across 382 exhibits, with eight exact-or-invariant game IDs. The existing Swiss screen covers nine qualified name/year/market families, six of which have a single agreed height. The Toyota lineage uses representative grade columns. This pass reused the separately proven grade joins and 2003 Prius G Touring launch release. The 540 retained Canadian candidate rows contain 534 overall-height values in the OH field, but none already passed the required exact target-market qualification. The Japanese MLIT fuel-economy list carries drivetrain and mass, with no height field. [Nissan study](../nissan/README.md) · [Swiss study](../registry/research.md) · [Toyota grade replay](../toyota/README.md) · [Canada qualification](../canada/README.md) · [MLIT candidate projection](../japan-mlit/projection.json)

| Source field | Exact IDs | Body groups | Mean absolute error |
| --- | ---: | ---: | ---: |
| Original GT1 SPEC or GT4 default CHASSIS height | 28 | 24 | 1.70 mm |
| GT4 separate display height | 27 | 24 | 1.70 mm |
| GT4 VARIATION model height | 27 | 24 | 145.25 mm |
| GT4 CAR4 collision span along Y | 27 | 24 | 145.27 mm |

Errors average within repeated configuration or body groups before averaging across bodies. The comparison retains its original GT sample of 28 IDs and 24 body groups. The original height's largest deviation is the 21 mm M5 case. GT4 VARIATION and CAR4 vertical spans are geometry in their own reference frame. Their approximately −116 mm signed bias reflects the missing ground-to-roof convention in this panel. A contact-ground-referenced visual measurement would require a verified wheel pose and contact plane. [Per-ID replay](native-comparison.json) · [Original GT source](../gt-height/README.md)

## Reproduce

```sh
python3 -B tools/vehicle_specs/height_sources.py --check
python3 -B tools/vehicle_specs/compile_profiles.py --check
python3 -B -m unittest discover -s tools/vehicle_specs -p test_height_sources.py
```

For the independent native comparison, extract the full original GT source with the render-bound option documented in the GT source checker. Pass its height JSON to `python3 -B tools/vehicle_specs/height_sources.py --native /path/to/native-heights.json`. The report includes the input digest. The regular bulk compiler reads the compact receipt and performs no network requests.
