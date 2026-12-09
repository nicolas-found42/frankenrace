# Japan MLIT historical passenger-car records

The four annual fuel-efficiency books tested supplied **2,754 parsed gasoline passenger-car observations**. The audit found two catalog cars with an exact make and chassis-code match in the adjacent publication window. Neither source group supplied one grade-specific mass. The tested tables cover mass, engine identifiers, transmission, fuel economy and driven axle. Their tested columns provide no rated power or exterior dimensions. This pilot qualified **zero new mass, power or dimension fields**.

## Government sources and scope

MLIT’s books contain approved vehicles on sale or scheduled for sale at the reported snapshot. The March 2004 book describes availability at the end of January 2004. The March 2005 through March 2007 books cover the preceding December. This is an availability snapshot, so the adjacent-window screen of a game year against the following March publication does not establish an exact model year or grade. MLIT’s March 2002 press release confirms an earlier full book existed and summarizes 735 gasoline passenger-car types. Its reference points to the archive index, whose oldest linked full book tested here is March 2004. Earlier years remain unresolved. [Annual archive](https://www.mlit.go.jp/jidosha/jidosha_mn10_000002.html) · [2001 fiscal-year release](https://www.mlit.go.jp/kisha/kisha02/09/090328_.html) · [March 2004 book](https://www.mlit.go.jp/jidosha/nenpi/nenpilist/nenpilist0403.pdf)

The fuel books label the row weight `車両重量 (kg)`. Rows contain single values, discrete values joined by a middle dot, or ranges. All three forms are preserved explicitly. Regulatory target-weight bands in the front-matter charts are outside the extraction. The government publishes the field schema for a richer full technical-specification CSV submitted for type approval. The public guidance describes a separate NALTEC lookup for eligible vehicles with manufacturer-submitted records and identifies vehicle-specific inputs such as the chassis and classification numbers. No publicly downloadable historical full-specification approval file was located in the sources examined. That conclusion covers this investigation and leaves archives outside it unresolved. [MLIT full-specification CSV submission fields](https://www.mlit.go.jp/notice/noticedata/pdf/20260224/20260224_buturyujidousha_7.pdf#page=204) · [NALTEC lookup guide](https://www.obd.naltec.go.jp/wp-content/uploads/%E6%95%B4%E5%82%99%E4%BA%8B%E6%A5%AD%E8%80%85%E5%90%91%E3%81%91%E7%A0%94%E4%BF%AE%E8%B3%87%E6%96%99%EF%BC%883.%E7%89%B9%E5%AE%9ADTC%E7%85%A7%E4%BC%9A%E3%82%A2%E3%83%97%E3%83%AA%E6%93%8D%E4%BD%9C%E6%96%B9%E6%B3%95%EF%BC%89.pdf#page=45)

## Measurement and matching checks

The audit covers 399 GT4 IDs with one of nine Japanese manufacturers named in the catalog. It uses the same IDs to load the original Japanese GT4 display labels. Explicit overseas and non-production markers reduce the screening cohort to 285. This screen removes known incompatible identities; it does not certify that all remaining rows refer to the Japanese market. The strict candidate screen compares manufacturer and the full chassis suffix of a published approval label such as `LA-DC5`. It uses codes explicitly in the game’s East Asian or English display names. The separate family-name screen compares the leading normalized Japanese model name for triage. No per-car identity map participates in either method. Gear count is an independent check against already decoded game data and is insufficient to resolve manufacturer-specific configurations with the same number of gears.

| Test | Count |
| --- | ---: |
| Explicit make/platform matches in any tested edition among the 285 screened IDs | 5 |
| Explicit make/platform matches in the adjacent publication window | 2 |
| Leading Japanese-name matches in that window, for triage | 9 |
| Source observations for the two window matches with the decoded factory gear count | 3 |
| Window overlaps with a single unanimous scalar mass across the candidate rows | 0 |

The manual controls below were inspected on the source PDF pages and are independent of the scoring rules.

- Honda Integra Type R ’03 (`gt4_hond0036`). Both LA-DC5 and ABA-DC5 six-speed manual rows give **1,170 or 1,180 kg**. The original GT4 donor reports **1,170 kg**. That independently corroborates an allowed member of the MLIT set. It does not establish which specification or equipment combination the game represents. The same chassis codes also appear as five-speed manual and automatic groups with other weights. [March 2004 p. 44](https://www.mlit.go.jp/jidosha/nenpi/nenpilist/nenpilist0403.pdf#page=44)
- Nissan 350Z Gran Turismo 4 Limited Edition ’05 (`gt4_niss0122`). The adjacent book gives ordinary CBA-Z33 six-speed cars **1,480–1,510 kg** without an explicit Limited Edition designation. The GT4 donor here is **1,440 kg**. The table uses a distinct HZ33 code for the roadster and also lists separate automatic figures. The shared Z33 suffix, engine label and gearbox count cannot carry the ordinary-car weight to this special edition. [March 2006 p. 24](https://www.mlit.go.jp/jidosha/nenpi/nenpilist/nenpilist0603.pdf#page=24)
- Subaru Legacy Spec B is a family-only screen control. The manual table distinguishes BL5 and BP5 and adds Spec B notes, while the same certification and gearbox families retain weight ranges. The catalog names expose B4 and Touring Wagon trim labels but no explicit BL5 or BP5 type identifier in this test. The name-only results stay triage. [March 2006 Legacy table](https://www.mlit.go.jp/jidosha/nenpi/nenpilist/nenpilist0603.pdf#page=32)

## Reproduce and interpret

Run `python3 tools/vehicle_specs/japan_mlit/audit.py --check` from the repository root. The offline check uses the compact projection of 561 relevant source observations and original-game identity controls. It reproduces the benchmark and candidate decisions with no network requests. The projection pins each official PDF’s SHA-256 and original page locators. To re-extract, supply a local directory containing the four PDFs to `--refresh-from-dir`; this optional route uses Poppler’s `pdftotext` and the sibling carmodels archive. It rechecks that reducing the full parsed rows to the compact projection preserves every roster decision.

Parsing requires readable alphanumeric type, engine and displacement cells, plus safely associated gear and mass tokens. It handles some wrapped gear cells. It skips 364 lines containing readable type/engine/displacement where the mass could not be associated, and can omit rows with split certification codes, multiline engines, page layouts, or unrecognized manufacturer headings. The counts describe this high-specificity extraction only. They are not a source-wide count of available records. Repeated certifications, options, and year snapshots can repeat one vehicle. The passive study has no runtime overlay.

- [Audit](../../../tools/vehicle_specs/japan_mlit/audit.py)
- [Pinned projection](projection.json)
- [Benchmark](benchmark.json)
- [Candidate source rows and roster controls](candidates.json)
