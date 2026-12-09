# MotorWeek road-test archive

The public MotorWeek archive makes whole-roster discovery reproducible. Its WordPress REST index supplies titles and links. The test measurements and tested-car wording come from the official article pages. The pilot returned **two independent publisher tests, two vehicles and six endpoint comparisons**. The model assignments also use existing manufacturer specifications. [MotorWeek road tests](https://motorweek.org/reviews/?_reviews=road_tests) · [Official API category](https://motorweek.org/wp-json/wp/v2/categories?slug=road_tests)

| Discovery gate | Pairs | Roster IDs | MotorWeek posts |
| --- | ---: | ---: | ---: |
| Full inputs | | 1,262 | 1,951 |
| Title make and model family | 2,586 | 435 | 460 |
| Exact model-year, literal model and grade, production title with one make | 22 | 21 | 20 |
| Existing US market and gearbox identity, corroborated in the tested article | 2 | 2 | 2 |

The title model year is independent of the WordPress article date and program number. The exact-title gate withholds incomplete models, manufacturers, grades and dates. The existing catalog and published scope supply the vehicle side of the match. An explicitly dated US manufacturer-variant description can supply a missing make. The article needs a tested transmission witness, matching rated power, US EPA-mileage context, numeric cells and accompanying narration for the endpoint types. The sampling and nine controls exercise this narrow gate. They do not estimate recall or precision on unsampled articles.

The REST content probe grouped all 26 sampled post IDs in one request. All 26 returned empty rendered content and excerpts. The HTML page sample includes 20 exact-title posts and six additional comparison pages. Fifteen pages yielded all three required unit-labeled cells, four yielded two, five yielded one, and two yielded zero. For example, the S2000 specification cell prints a number without units. The prose establishes feet, but the pilot parser requires units in the numeric cell. Only two sampled articles had enough independently supported roster identity to advance. [S2000 program 1904](https://motorweek.org/road_tests/2000_honda_s2000program_1904/)

| Tested US configuration | 0–60 mph (s) | Standing quarter elapsed (s) | Average 60–0 mph (ft) |
| --- | ---: | ---: | ---: |
| MY2005 Scion tC, 2.4 L 160 hp, FWD 5MT | 7.6 | 15.9 | 130 |
| MY2004 Cadillac XLR, 4.6 L 320 hp, RWD 5AT | 6.5 | 14.8 | 121 |

The Scion entry's manual configuration is donor-informed. Toyota offered five-speed manual and four-speed automatic gearboxes, and the game models five forward ratios. MotorWeek explicitly tested the manual. Its prospective supercharger kit mention describes an accessory, while the tested stock engine matches the 160 hp rating. Cadillac's base XLR has a five-speed automatic with a driver-selectable manual shift mode. GM's independent factory data corroborate the transmission and 320 hp Northstar rating. [MotorWeek Scion program 2347](https://motorweek.org/road_tests/2005_scion_tc_program_2347/) · [Toyota 2005 North American report](https://www.toyota.com/content/dam/tusa/environmentreport/downloads/2005_Toyota_NAER.pdf#page=22) · [MotorWeek XLR program 2302](https://motorweek.org/road_tests/2004_cadillac_xlr_program_2302/) · [GM 2004 XLR specifications](https://www.xlr-net.com/specs/2004/04_Cadillac_XLR.pdf#page=6)

The sources attach the Scion's 87 mph and XLR's 97 mph to the quarter-mile runs. They give no trap timing window or independent straight-line terminal-speed figure. These two readings remain in `withheld.json`. The admitted ET and launch figures have unspecified launch clock and rollout. Actual occupant load, fitted tires and run conditions are unspecified. The XLR's separate Road & Track occupied weight and axle distribution do not apply to this test. [Scion specifications and road-test narration](https://motorweek.org/road_tests/2005_scion_tc_program_2347/) · [XLR specifications and road-test narration](https://motorweek.org/road_tests/2004_cadillac_xlr_program_2302/)

Name and family matched all nine controls. The strict screen admitted the two held-out real positives and rejected four actual negatives and three counterfactual configuration assignments. Actual negatives are two newer Scion model years, the US S2000 assigned to a JDM Type V, and a Kenny Brown P2 Panther assigned to a stock Crown Victoria. The counterfactuals assign the 2005 Scion timings to the offered 4AT or supercharger, or treat the XLR's manual shift mode as a manual gearbox. [MotorWeek 2011 tC](https://motorweek.org/road_tests/2011_scion_tc/) · [MotorWeek 2014 tC](https://motorweek.org/road_tests/2014_scion_tc/) · [Honda Japan Type V specifications](https://www.honda.co.jp/auto-archive/s2000/2001/shogen.html) · [MotorWeek P2 Panther program 2111](https://motorweek.org/road_tests/2002_kenny_brown_p2_panther_program_2111/)

## Offline replay

From the workspace root, run:

```sh
python3 tools/vehicle_specs/road_tests/motorweek.py --check
python3 -m unittest discover -s tools/vehicle_specs/road_tests -p test_motorweek.py
```

The checks use the tracked normalized article metadata, full candidate identifiers, sampled structured cells, source digests and controls. The expected projection is `accepted.json`, the supplemental reader's single MotorWeek input. The commands need only the standard library and local catalog and factory profiles. A catalog update that changes matches requires reviewing the difference and updating the corresponding receipts. No original HTML or transcript is redistributed.

For a fresh survey, supply a new scratch directory. The separate acquisition command reads the public API's pagination, preserves request locators and digests, visits the current exact-title candidates and the prior control sample with serial requests, and writes only derived material. Check the publisher's current access rules before acquisition. The published archive can change between snapshots. [MotorWeek robots policy](https://motorweek.org/robots.txt)

```sh
python3 tools/vehicle_specs/road_tests/acquire_motorweek.py .afk/research/motorweek-refresh
python3 tools/vehicle_specs/road_tests/motorweek.py --data .afk/research/motorweek-refresh
```
