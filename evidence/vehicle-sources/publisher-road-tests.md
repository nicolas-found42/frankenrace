# Publisher sitemap trial for independent road tests

The publisher content sitemaps extend the earlier 67-page Car and Driver archive sample. This trial used them to find exact tests for the 2004 Pontiac GTO and 2003 Dodge SRT-4, and a second launch test of the 2008 U.S. Volkswagen R32. These add 19 observations across the three game IDs, in addition to the existing R32 article and its acceleration results. They were held out of physics calibration. [Earlier archive sample](../../tools/vehicle_specs/road_tests/car_and_driver.json) · [Pinned trial](../../tools/vehicle_specs/road_tests/publisher_trial.json)

## Discovery and qualification

| Publisher content shard | URLs |
| --- | ---: |
| Car and Driver | 27,518 |
| MotorTrend first shard | 2,750 |
| MotorTrend second shard | 2,007 |
| Unique total | 32,275 |

The shards contain 10,104 review URLs and 123 slug-recognized dated C/D print contents pages. There are eight from 2005, one from 2006, eleven from 2007 and eleven from 2008. Issue pages can point to period reviews whose URLs omit the year or grade. The sitemap's modification timestamp establishes neither vehicle model year nor original test date. The sitemap coverage is incomplete. Automobile's additional R32 test used direct supplemental discovery and is hosted by MotorTrend. [C/D sitemap index](https://www.caranddriver.com/sitemap_index.xml) · [MotorTrend sitemap index](https://www.motortrend.com/sitemap_index.xml) · [October 2005 contents example](https://www.caranddriver.com/features/a18203047/car-and-driver-magazine-october-2005-issue-table-of-contents/)

This pilot filtered normalized model-family aliases for 26 roster IDs. It yielded 251 asset–URL pairs across 207 URLs. Of these, 32 carried the target year adjacent to the matched model name, 38 carried adjacent years, 79 had no attached year and 102 had other years. A 30-page targeted C/D sample overlapped the earlier sample in two captures. Seventeen of those pages had at least one extractable structured measurement block, frequently for several cars. These counts measure retrieval on a bounded pilot. They do not estimate how many of all 1,262 cars have exact archive matches.

Qualification checks the original article's year, trim, market, body, engine, transmission, relevant options and metric protocol. Compare Car and Driver numbers only within the exact vehicle heading and test-results panel. For MotorTrend, require the exact vehicle table column and units. Automobile's accepted measurement is explicitly attached to the R32 in the primary narrative. Withhold an ambiguous configuration or protocol.

## Qualified measurements

| Original road test | Asset | Simulated / published 0–60 mph | Other published endpoints retained |
| --- | --- | ---: | --- |
| C/D 2004 Pontiac GTO 5.7 LS1 6MT | GT4 gt4_pont0005 | 6.415 / 5.3 s | 0–100 mph 13.4 s, quarter 14.0 s at 102 mph, 70–0 mph 185 ft, 300-ft skidpad 0.88 g |
| C/D 2003 Dodge SRT-4 2.4T 5MT | GT4 gt4_dodg0003 | 6.423 / 5.6 s | Quarter 14.1 s at 102 mph, 70–0 mph 167 ft, 300-ft skidpad 0.85 g |
| MotorTrend separate test of 2003 Dodge SRT-4 | GT4 gt4_dodg0003 | 6.423 / 5.4 s | 0–30 mph 2.1 s, 0–100 mph 13.5 s, quarter 13.9 s at 101.9 mph, 60–0 mph 112 ft, 200-ft skidpad 0.86 g |
| C/D 2008 U.S. Volkswagen R32 3.2 AWD DSG | MCLA mcla_vp_vw_golf_07 | 5.729 / 5.4 s | Existing C/D article retained for 0–100 mph, quarter time, 70–0 mph and 300-ft skidpad |
| Automobile separate 2008 U.S. Volkswagen R32 launch | MCLA mcla_vp_vw_golf_07 | 5.729 / 6.2 s | Standing-start result only |

The GTO donor gearbox and engine ratings identify the 2004 U.S. LS1 six-speed. C/D's 3821 lb car wore BFGoodrich g-Force T/A KDWS tires. The donor mass is 1690 kg, about 3726 lb. The SRT-4 matches the 2003 U.S. turbo 2.4 L, five-speed and 245 lb-ft grade. MC3's 2004 SRT-4 is a separate configuration with revised power and a limited-slip differential. These two GT4 profiles run with native physical inputs. Compare published quarter-mile speeds with the simulator's final 66-ft average, with the original period trap windows unverified. [GTO original test](https://www.caranddriver.com/reviews/a15134185/2004-pontiac-gto-road-test/) · [C/D SRT-4 original test](https://www.caranddriver.com/reviews/comparison-test/a15135665/2003-dodge-neon-srt-4-vs-ford-svt-focus-mazdaspeed-protege-nissan-sentra-se-r-spec-v-comparison-tests/) · [MotorTrend SRT-4 original test](https://www.motortrend.com/reviews/2003-dodge-srt-4-vs-ford-svt-focus-vs-mazdaspeed-protege-comparison-test)

The U.S. order guide establishes the 2008 R32's sole DSG despite the asset's internal 07 suffix. Automobile's R32 arrived on all-season tires. It borrowed the modified GTI's summer tires and wheels for separate braking and cornering tests, so those metrics are excluded. One simulation result supports separate references and signed deltas for both original publications. There are three shared SRT-4 metrics and one shared R32 metric. [Volkswagen order guide](https://volkswagenorderguides.com/wp-content/uploads/2023/10/2008_Volkswagen_R32_Order_Guide.pdf#page=1) · [C/D R32 original test](https://www.caranddriver.com/reviews/comparison-test/a15147885/subaru-sti-vs-mitsubishi-evo-vs-vw-r32-comparison-tests/) · [Automobile R32 original test](https://www.motortrend.com/reviews/2007-volkswagen-mkv-gti-2008-r32-comparison)

Across these three IDs, 120→240 Hz changes were at most 0.000001 s in timed endpoints, 0.000273 ft in braking, 0.000048 mph in trap speed and 0.000004 g on the skidpad. The exporter rejected corrupted additional deltas, duplicate observations and missing additional reference metadata.

## Withheld controls

| Candidate | Disposition |
| --- | --- |
| 2008 Audi R8 V8 instrumented comparison | Same year, U.S. body and engine. C/D tested a manual while the asset omits manual versus R tronic. The panel's claimed engine output also conflicts with the article's 420-hp figure. Its 4.3 s to 60 and 160-ft stop remain transmission-proxy leads. |
| 2008 Audi S5 | 354-hp six-speed manual in C/D. Asset transmission is ambiguous. Published 4.8 s and 13.4 s at 105 mph remain proxy leads. |
| 2006 Lamborghini Gallardo Spyder | C/D tested e-gear and P Zero Corsa. The asset does not distinguish e-gear from the manual. |
| 1987 Buick GNX | C/D identifies a tested prototype with a different differential housing and wheels. |
| 2005 Ford GT early comparison | C/D's 500-hp press sample differs from the 550-hp production car. The two GT4 Ford GT IDs share the existing 550-hp production observation. |
| 2006 Cadillac XLR-V, 2006 Chrysler 300C SRT-8 | The articles specify earlier models than the MCLA 2008 XLR-V and 2007 300C SRT-8. The exact-year 2007 300C Touring AWD article describes a different body and driveline. |
| 2008 R32 MotorTrend first-drive table | The acceleration results were measured on an earlier European four-door. The U.S. car only felt comparably quick. |
| 2008 Mercedes-Benz CL65 AMG | Exact nameplate appears in first drives. Contemporaneous CL63 and CLK63 table values belong to different vehicles. |

[Audi R8 comparison](https://www.caranddriver.com/reviews/comparison-test/a15144801/2007-aston-martin-v-8-vantage-vs-2008-audi-r8-2007-porsche-911-turbo-comparison-tests/) · [Audi S5 test](https://www.caranddriver.com/reviews/a17012210/2008-audi-s5-road-test/) · [Gallardo test](https://www.caranddriver.com/reviews/comparison-test/a15386649/2006-ferrari-f430-spider-f1-vs-lamborghini-gallardo-spyder-comparison-tests/) · [GNX test](https://www.caranddriver.com/reviews/a33502193/tested-1987-buick-gnx/) · [Early Ford GT](https://www.caranddriver.com/reviews/comparison-test/a15133465/2004-ferrari-challenge-stradale-vs-ford-gt-porsche-911-gt3-comparison-tests/) · [XLR-V test](https://www.caranddriver.com/reviews/a18202477/2006-cadillac-xlr-v-instrumented-test/) · [300C SRT-8 test](https://www.caranddriver.com/reviews/a18202458/chrysler-300c-srt8-road-test/) · [R32 first drive](https://www.motortrend.com/reviews/2008-volkswagen-r32-2) · [CL65 first drive](https://www.caranddriver.com/reviews/a18199638/2008-mercedes-benz-cl65-amg-first-drive-review/)

## Replay

The manifest records the sitemap source URLs, content hashes and extracted counts plus the five reviewed publisher pages, capture hashes, source selectors and endpoints. The article verification takes local captures named after the article's last URL path segment with an .html extension. Publishers can update their sites. A changed digest requires fresh source qualification before updating the manifest.

```sh
python3 tools/vehicle_specs/road_tests/publisher_index.py --pinned /path/to/captured-content-shards/*.xml.gz
python3 tools/vehicle_specs/road_tests/check_publisher_trial.py captures /path/to/article-captures
python3 tools/vehicle_specs/road_tests/check_publisher_trial.py receipt evidence/vehicle-performance-validation.json
```
