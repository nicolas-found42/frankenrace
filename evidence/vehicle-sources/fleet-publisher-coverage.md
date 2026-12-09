# Publisher road-test search across the full catalog

The conservative search found **11 of 13 known exact asset–article pairs** among its first five candidates, compared with **4 of 13** for raw label similarity at the same depth. It checked all **1,262** catalog IDs. These results support prioritizing source review. A plausible title can still omit a different gearbox, alternate tire package, prototype or measurement protocol.

The frozen inputs are three public publisher sitemaps with **32,275** unique URLs. The ranking pass considered **15,268** review or feature routes after excluding known index routes and list-only URLs. It found 783 distinct candidate URLs at the conservative five-result budget. A shared URL needs one article inspection even if multiple assets match. Titles are discovery data. The tool does not download the candidate corpus or emit performance measurements. [Pinned publisher shard URLs](../../tools/vehicle_specs/road_tests/publisher_trial.json) · [Earlier 26-asset pilot](publisher-road-tests.md)

## Method and coverage

The baseline ranks original display labels against publisher URL words using inverse-document-frequency-weighted Sørensen–Dice overlap. The conservative method extracts manufacturer spellings, model terms, explicit year and text qualifiers from the original catalog and existing authored identity fields. A manufacturer vocabulary handles aliases shared across the fleet. It does not maintain per-ID search aliases. Manufacturer evidence comes from an explicit label, repeated manufacturer-code alignment, or a model prefix aligned unambiguously with one manufacturer in the roster. It attaches the article year to the matching model clause rather than borrowing a year from another comparator. Conflicting known year, body or region and visible nonstandard roles are withheld. Higher priority additionally requires the title to expose the matching year, make, grade tokens and a test indicator. A year token absent from the title keeps a family lead eligible for inspection. Original power, mass, gear count and drive split are exposed as shortlist context. Derived simulations, benchmark residuals and prior road-test URLs are not ranking inputs.

| Game | IDs evaluated | Manufacturer recognized | Year known | Any conservative lead | Higher-priority title lead |
| --- | ---: | ---: | ---: | ---: | ---: |
| Gran Turismo | 339 | 106 | 56 | 106 | 3 |
| Gran Turismo 4 | 730 | 688 | 730 | 372 | 16 |
| Midnight Club 3 Remix | 94 | 49 | 94 | 55 | 6 |
| Midnight Club Los Angeles | 64 | 56 | 61 | 44 | 4 |
| Ford Racing 2 | 35 | 35 | 35 | 21 | 1 |
| Total | 1,262 | 934 | 976 | 598 | 30 |

The conservative role filter abstained for 315 placeholder, race, police, concept or visibly modified IDs. A further lack of compatible retrieval must be interpreted as an unknown source match. Some older display names provide no confident make, year or street configuration. C/D's 2004 XLR result is a concrete miss because the archived URL groups makes, omits XLR and spells Cadillac differently. The period Mercedes-Benz CLK63 Black Series test is another known miss because manufacturer and trim tokens are incomplete relative to the asset. This is an index-only recall limit, not absence of a real test.

## Frozen controls and family holdouts

The labels come from previously qualified source panels and explicit negative controls. Covered positives require an exact instrumented road model. A proxy or protocol mismatch is negative for that decision. There were **33 labeled in-sitemap asset/article pairs** (13 exact and 20 ineligible), plus 11 known control pairs outside this sitemap search universe. The locked four family folds retain models across games in the same fold. Scores never fit the labels. The published evaluation additionally collapses repeated asset IDs attached to the same family and article eligibility outcome, producing 11 exact and 19 ineligible controls. Metrics cover this selected set only. An unlabeled pair is unknown and contributes neither a false positive nor a true negative.

| Method | Candidate pairs | Distinct URLs | Exact scored hits | Ineligible scored hits | Exact missed | Labeled precision | Labeled recall |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Raw similarity, top 5 | 4,861 | 1,621 | 4 | 6 | 7 | 40% | 36% |
| Raw similarity, top 8 | 7,312 | 2,201 | 5 | 8 | 6 | 38% | 45% |
| Conservative, top 5 | 2,216 | 783 | 9 | 11 | 2 | 45% | 82% |
| Conservative, top 12 | 3,667 | 1,139 | 9 | 13 | 2 | 41% | 82% |
| Higher-priority title tier | 39 | 36 | 2 | 2 | 9 | 50% | 18% |

The balanced family folds give conservative top-five hits of **2/2, 2/3, 1/1 and 4/5**. Corresponding raw-similarity hits are **1/2, 2/3, 1/1 and 0/5**. These are small, heterogeneous folds. Most of the top-five lead pool was unlabeled. The conservative list is substantially smaller, and precision on labeled hard controls remains too low for automatic benchmark enrollment. The R32 search surfaces a nominally exact road-test title that does not state skidpad diameter. The S5 result omits resolution of the actual game's transmission. A title filter alone cannot rule out either mismatch. [Frozen labeled controls](../../tools/vehicle_specs/road_tests/fleet_publisher_controls.json) · [Per-fold scores and coverage](fleet-publisher-screen.json)

A bounded Jev classification used 12 public source facts after limited article inspection. Its highest-ranked class agreed with the reviewed decisions, but only 3 of 12 were automatic at 0.85 confidence and a 0.50 margin. All five eligible cases stayed in review. Jev may help prioritize or exclude ambiguous source candidates. It does not publish observations. [TypeSafe shortlist receipt](fleet-publisher-jev-check.json)

## Leads checked from the fleet search

- **1990 Chevrolet Corvette ZR‑1, GT4 gt4_chev0013.** C/D's April 1990 test explicitly identifies a 375-hp production-line LT5 car with a six-speed manual, matching the GT4 grade. It reports 4.6 s to 60 mph, 10.6 s to 100 mph, 12.9 s at 111 mph, 162 ft from 70 mph, 0.87 g on a 300-ft pad and 176 mph measured at TRC. Its June 1989 story tests a pre-production predecessor despite nearly identical titles. [April 1990 production test](https://www.caranddriver.com/reviews/a64928177/1990-chevrolet-corvette-zr-1-archive-test/) · [Earlier road test](https://www.caranddriver.com/reviews/a15141952/1990-chevrolet-corvette-zr-1-archived-test-review/)
- **2007 Chevrolet Corvette Z06, MCLA mcla_vp_chv_corvettez06_07.** C/D's separate October 2007 event tests the Goodyear Eagle F1 Supercar EMT, LS7 and six-speed. It records 3.7 s to 60 mph, 11.7 s at 125 mph, 149 ft from 70 mph and 0.99 g on a 300-ft pad. The 17.7 s to 100 mph conflicts with 17.5 s to 150 mph in the same panel. Both rendered and embedded sources carry the inconsistency. The 198 mph row is a manufacturer claim. The 149-ft stop is a separate held-out repeat of the original 153-ft calibration test. [October 2007 repeat](https://www.caranddriver.com/reviews/comparison-test/a15389566/2008-dodge-viper-srt10-vs-2007-chevrolet-corvette-z06-comparison-test/)
- **1996 Corvette Grand Sport, GT1 and GT4.** Both game IDs identify the 330-hp LT4 and six-speed. C/D tested one specimen across these two candidate assets. Its optional Z51 suspension is explicitly associated with changes in braking and lateral grip. Without confirmed Z51 and matching tires on both assets, use braking and skidpad only as conditional comparisons. [Grand Sport original test](https://www.caranddriver.com/reviews/a45192191/1996-chevrolet-corvette-grand-sport-archive-test/)
- **2002 Ford Thunderbird, Ford Racing 2.** A matching 3.9 L V8 and five-speed automatic has a 7.0 s hardtop-on and 6.9 s canvas-roof result in one C/D event. The test used a 91-lb removable hardtop and Premium equipment, and the catalog trim is not established. Keep these as named configuration sensitivities. [Thunderbird original test](https://www.caranddriver.com/reviews/a15138222/2002-ford-thunderbird-road-test/)
- **2003 Honda Element, GT4.** The exact-looking C/D spread covers an EX with front-wheel drive and five-speed manual. The game has all-wheel drive and four automatic ratios. The same issue applies to the separate 2WD long-term test. [Honda Element archived test](https://www.caranddriver.com/reviews/a73358221/2003-honda-element-ex-archive-test/) · [Honda Element long-term review](https://www.caranddriver.com/reviews/a15133452/2003-honda-element-2wd-ex-long-term-road-test/)

## Benchmark checks

The targeted 120 Hz run reaches 60 mph in 6.772 s in the ZR‑1 against 4.6 s published. It stops from 70 mph in 159.401 ft against 162 ft and reaches a stable 183.432 mph against the measured 176 mph. The MCLA Z06 produces a 153.007-ft stop. The original 153-ft reference remains a calibration target. The independent 149-ft repeat gives a +4.007 ft residual from the same run. The matched metrics agree within 0.00027 ft for braking and 0.00005 mph for quarter-mile speed at 120 and 240 Hz. The benchmark averages speed between 1254 and 1320 ft. An instantaneous 1300-ft speed uses a different metric, and neither original article documents the published trap's sampling position or window.

For the 1990 ZR-1, three torque-curve models were replayed with the same 1,600 kg operating mass and full-throttle launch. Substituting a curve estimated from published peaks cut simulated 0–60 mph from 6.77 to 5.65 s. It also raised the quarter-mile trap from 112.65 to 114.01 mph against 111 mph measured. Even an optimistic constant-torque, constant-power envelope gave 5.31 s and 115.86 mph. All three ran 60–100 mph in 4.92–5.08 s against 6.00 s in the road test. These results leave the donor curve in use. Searching 18 model-year GM kits recovered the period LT5's rated peaks, with conflicting peak-torque speeds across tables, and earlier **gross** dyno charts for a different engine generation. A matched full-load production LT5 curve and the test driver's launch inputs remain unknown. [Chevrolet's 1990 technical sheet](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1990-Chevrolet-Corvette.pdf#page=62) · [1990 ZR-1 brochure](https://www.corvsport.com/wp-content/uploads/2018/02/1990-Chevrolet-Corvette-ZR1-brochure.pdf#page=15) · [Instrumented road test](https://www.caranddriver.com/reviews/a64928177/1990-chevrolet-corvette-zr-1-archive-test/)

## Replay

```sh
python3 tools/vehicle_specs/road_tests/publisher_index.py --pinned --fleet /path/to/shards/*.xml.gz > /tmp/fleet-publisher-candidates.json
python3 tools/vehicle_specs/road_tests/score_fleet_candidates.py /tmp/fleet-publisher-candidates.json
python3 tools/vehicle_specs/road_tests/check_publisher_trial.py captures /path/to/article-captures --manifest tools/vehicle_specs/road_tests/fleet_publisher_new_tests.json
```

For the optional capture replay, use each article's final path component plus .html as the local filename. The exact additional measurements are retained in the [source manifest](../../tools/vehicle_specs/road_tests/fleet_publisher_new_tests.json), with SHA-256 hashes, selected panels and explicit exclusions. The broad search output is a local shortlist only. Publisher HTML is not checked in.
