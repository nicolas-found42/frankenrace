# Toyota Japanese stock-grade source adapter

The offline replay examines all **60 Toyota GT4 catalog IDs**. The official 75 Years chart exposes 627 generation nodes. The adapter found 37 catalog family leads, including 13 matches to the year the candidate generation launched. Three rows passed the independent grade and original specification checks. The Prius G Touring Selection also qualified for the steering-only path using exact retail and period launch evidence. Nineteen rows are outside the market or stock-production scope, and four more have no deterministic family key. The retained receipts contain source URLs, hashes, grade and measurement facts. They omit complete source pages and use no per-vehicle crosswalk. [Official chart data](https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/family_tree/js/family_tree.js) · [Toyota archive scope and exclusions](https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/remark/index.html)

## What qualified

| GT4 car | Japanese grade and type | Published curb mass | Published reverse | Runtime reverse before import |
| --- | --- | ---: | ---: | ---: |
| 2002 Toyota ist 1.5S | FF 4AT, UA-NCP61 | 1,020 kg | 2.343 | 2.847 |
| 2002 Toyota Voltz S | FF 4AT, UA-ZZE136 | 1,250 kg | 3.272 | 4.005 |
| 2002 Toyota Caldina GT-FOUR | Full-time 4WD 4AT base grade, LA-ST246W | 1,480 kg | 3.141 | 3.938 |

The three published reverse ratios replaced the initial first-gear estimates. All three subsequently decoded GT4 reverse words agree. The runtime retains the grade-specific published values and their references. Each newly corroborated mass and dimension already agreed with the GT4 donor. The ist dimensions are 3.855 m long, 1.695 m wide and 2.370 m wheelbase. The Voltz dimensions are 4.365 m long, 1.775 m wide and 2.600 m wheelbase. The existing Caldina geometry is already authored. [ist original lineage](https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/car/id60000221/index.html) · [Voltz original lineage](https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/car/id60000430/index.html) · [Caldina original lineage](https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/car/id60003079/index.html)

Track and final drive from the exact grade detail pages agree with the donor. The ist has 1.455/1.435 m front/rear track and 4.237 final drive. The Voltz has 1.515/1.495 m track and 2.962 final drive. The Caldina has 1.505/1.505 m track and 2.814 final drive. These values are recorded in QA as corroborations. The net ratings agree with the donor within 0.23 kW and at the published peak RPM. The ist and Voltz retain both 17-sample active torque curves. Caldina already uses its authored power profile, which had superseded the available donor curve. [ist exact grade](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-IST/200205/1011143/) · [Voltz exact grade](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-VOLTZ/200208/1011482/) · [Caldina exact grade](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-CALDINA/200209/1011575/)

## How identity and measurements are checked

1. The official chart's family names identify generation leads. The detail page must separately confirm Toyota, Japan and the same launch month. Later revisions, aliases absent from the index and unnamed trims remain leads.
2. Toyota.jp's Japanese grade register is the independent coverage check. The adapter enumerates every exact named grade in the catalog year, including competing drives and transmissions. A later same-name release blocks qualification. Only unestimated donor axle layout can narrow that set. It reads no candidate dimensions, mass, power or gearing to select identity. The independent period launch releases confirm the front-drive ist and Voltz powertrains. [Toyota ist original launch release](https://global.toyota/en/detail/1782923) · [Toyota Voltz original launch release](https://global.toyota/en/detail/210803)
3. Every remaining retail type must appear under a matching original lineage grade. Dimensions or rated outputs require agreement across the selected columns. Curb mass additionally requires the same base weight on all exact grade details. This covers standard catalog stock for the tested grade and the documented representations of that grade. Optional equipment weights outside those pages remain unknown.
4. Grade-specific track and ratios come from the Toyota.jp hosted catalog, with underlying authorship unspecified. Each page must agree on exact year-month, grade, chassis/type, body door count, drive and gearbox. Ratios require a single eligible gearbox and agreement across the eligible pages. Millimeters convert to meters, curb weight remains kg, net rated power stays in kW, and peak speed stays rpm. Final drive and reverse are dimensionless reduction ratios. Reverse uses the positive magnitude with direction assigned by the gearbox.
5. Original archival supply is representative. A Japanese exact grade register plus a matching set of archival chassis columns determines the tested scope. The report preserves unsupported aliases, unmatched production revisions, incomplete legacy grade enumeration and different livery/vehicle controls as abstentions. The 1998 Celica GT-FOUR cannot use its generation's 1994 launch table, and the 2003 Prius G Touring Selection cannot use the generic G column. The AWD ist and Voltz columns cannot stand in for the decoded FF donor cars. Among otherwise eligible AWD/FF ist variants, the published curb masses disagree while their reverse ratio agrees.

## Reproduce

This adapter uses Python's standard library. Offline replay reads the checked compact source receipt, tracked catalog, original GT4 stock and curated authored profile. It never reads the compiled bulk overlay.

```sh
PYTHONDONTWRITEBYTECODE=1 python3 tools/vehicle_specs/toyota/lineage.py replay
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tools/vehicle_specs/toyota -p 'test_*.py'
python3 tools/vehicle_specs/toyota/lineage.py acquire --receipt .afk/research/japan-bulk/fresh/receipt.json
python3 tools/vehicle_specs/toyota/lineage.py replay --receipt .afk/research/japan-bulk/fresh/receipt.json --output .afk/research/japan-bulk/fresh
cmp evidence/vehicle-sources/toyota/accepted.json .afk/research/japan-bulk/fresh/accepted.json
```
