# Nissan Heritage bulk matching

The offline adapter found seven unique Nissan exhibit matches across 186 eligible catalog rows in the pinned study snapshot. Original game dimensions corroborate all seven. Two more catalog rows have several qualifying exhibits of the same chassis type that agree on length, width, and wheelbase, while individual exhibit identity remains unresolved. The resulting nine geometry records already have published values in `assets/vehicle_specs.json`, so `accepted.json` contains zero missing-field rows. [Study input hashes](benchmark.json)

## Manufacturer source

The Nissan Heritage Collection’s model and decade indexes identify individual exhibits by collection number, name, year, and type code. The two views supply 382 distinct exhibit IDs. The capture includes 304 HTML pages, including index pages and alternate official detail URLs, and 255 exhibits have at least one parsed measurement. The checked-in projection retains identity, measurements, axle tire size labels, comparison signals, official URLs and SHA-256 hashes. Captured source pages and images stay outside the evidence directory. [Model index](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/) · [Decade index](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/2000.html) · [Typical exhibit](https://www2.nissan-global.com/EN/HERITAGE_COLLECTION/skyline_gt-r_1989.html)

The original detail host returned 141 HTTP 403 responses. The adapter’s exact-title prefilter identified 24 unavailable links among candidates. Nissan’s alternate public corporate host supplied 22 of those links. The remaining unavailable or inconsistent sources produce abstentions. For example, the English M-spec Nür index lists 2002, the English exhibit heading gives 2000, and the Japanese exhibit gives the 2002 model year and BNR34 type. This pilot leaves that discrepancy visible in the source projection. [English index](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/2000.html) · [English M-spec Nür detail](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/306_skyline_gt-r_m-spec_nur.html) · [Japan M-spec Nür detail](https://www.nissan.co.jp/HERITAGE/DETAIL/306.html)

Toyota’s 75-year lineage archive is a first-party route to model and engine identifiers and structured grade columns. Toyota states that it presents representative grades and omits some minor changes and special editions. Honda’s Fact Books expose release-specific type codes and detailed grade tables, including equipment-specific masses. Mazda’s museum archive offers an exhibit lead. This pilot established no tested fleet-wide Mazda feed. [Toyota lineage scope](https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/remark/index.html) · [Toyota specification columns](https://www.toyota-global.com/company/history_of_toyota/75years/vehicle_lineage/car/id60013058A/index.html) · [Honda original NSX-R grade table](https://www.honda.co.jp/factbook/auto/nsx-r/200205/11.html) · [Mazda Museum](https://www.mazda.com/en/about/museum/)

## Matching and control results

The adapter uses exact normalized titles and explicit game years, with documented chassis or type-code constraints where present. It preserves trim, body, equipment, market, and livery text. It checks competition status from the indexes, exhibit titles, and original table signals such as bounded race engine outputs and sequential racing gearboxes. The matcher uses no per-car crosswalk. Scope comes from Nissan family name and namespace filters covering 107 GT4, 74 GT1, two Midnight Club 3 Remix, and three Midnight Club Los Angeles catalog rows. Of these, 125 have a game year.

Original game length, width and wheelbase are independent numeric controls for the archival source. Their per-field tolerances are 25 mm, 20 mm and 10 mm. Track widths are tested separately at 10 mm per axle. The specimen control set comes from a pre-existing, separately researched exhibit crosswalk. It is held out of the matcher and sometimes references the same first-party exhibit pages. The two weaker modes choose the lowest collection number for each matching name or name/year. Coverage and observed agreement are reported for the eligible roster only.

| Method | Specimen choices / 186 | Geometry passes / cases with complete geometry | Exact specimen picks / scored picks on 23 held-out controls | False picks on six hard negatives |
| --- | ---: | ---: | ---: | ---: |
| Normalized name only | 47 | 28/45 | 5/11 | 3 |
| Normalized name and year | 16 | 15/15 | 8/8 | 2 |
| Strict specimen matching | 7 | 7/7 | 6/6 | 0 |

The seventh strict match, PAO, has no held-out specimen label for the selected exhibit. The tests characterize this selected set of controls. The strict method abstains on 61 missing game years, two ambiguous specimen groups, and 116 other unresolved rows. The results preserve whether each unresolved row has competing candidates, a source conflict, or no exact candidate.

The 1991 showroom Skyline GT-R and Group A exhibit 126 explain why body dimensions alone cannot establish a mechanical match. Their three measured exterior geometry fields agree. Nissan publishes 1,240 kg and output over 297 kW for the racing exhibit, while the original road car has a mass of 1,480 kg. The 1999 showroom R34 also encounters an exact year/name/type match to a competition exhibit with an X-TRAC sequential transmission and bounded torque. The strict path holds both. [1991 Group A exhibit](https://www2.nissan-global.com/EN/HERITAGE_COLLECTION/skyline_gt-r_1991.html) · [1999 racing R34](https://www2.nissan-global.com/EN/HERITAGE_COLLECTION/skyline_gt-r_1999.html)

## Transferable quantities

- All nine corroborated cars agree exactly on length and wheelbase with decoded native values. Eight widths agree exactly. The 2000 Skyline GT-R V-spec II exhibit is 5 mm narrower than the game value. Preserve the existing native and independently sourced figures.
- The Nissan tables give both axle treads for all nine cars. In the pinned study, eight GT4 cars match both exactly, and the 1989 GT1 R32 matches exhibit 210’s 1,480 mm rear tread. That snapshot predates the GT1 front-tread extraction, so its corroboration file has eight front tracks and nine rear tracks. A replay with the release inputs also matches the R32’s 1,480 mm front tread. Every corroborated track field already has a published value. [Pinned corroboration](corroborated-geometry.json) · [Nissan exhibit 210](https://www2.nissan-global.com/EN/HERITAGE_COLLECTION/skyline_gt-r_1989.html)
- Factory tire size labels are repeatable and retained by exhibit. They support original tire fitment evidence. Effective loaded rolling radius requires a separate measurement. A curb mass label likewise describes the exhibit as configured. PAO and 1988 Silvia Q’s curb weights differ from the game by 30 kg and 20 kg respectively despite full geometry agreement. The transfer output covers length, width, wheelbase, and axle tracks.

## Reproduce offline

Run these Python 3 commands from the repository root. The offline adapter and benchmark use the standard library and issue no network requests.

    python3 tools/vehicle_specs/nissan/adapter.py
    python3 tools/vehicle_specs/nissan/benchmark.py

The commands regenerate the evidence against the checkout's current inputs. To reproduce the study's exact fixture, use the catalog, native and authored profile revisions recorded in the benchmark hashes.

The optional refresh tools under `tools/vehicle_specs/nissan/` retrieve the manufacturer pages into a caller-supplied temporary snapshot path. Install the parser listed in `requirements-refresh.txt` before a live refresh. Run `capture.py --output TEMP_SNAPSHOT`, `project_archive.py --snapshot TEMP_SNAPSHOT`, and the adapter. If a candidate’s linked detail is missing, `capture_mirror.py --snapshot TEMP_SNAPSHOT --projection evidence/vehicle-sources/nissan/archive-projection.json --decisions evidence/vehicle-sources/nissan/decisions.json` retrieves its alternate official URL. Run projection, adapter and benchmark again after recovery. The live archive can vary with later Nissan edits and link availability.

- [Source projection and hashes](archive-projection.json)
- [All catalog decisions](decisions.json)
- [Corroborated geometry](corroborated-geometry.json)
- [Strict missing-field output](accepted.json)
- [Native and specimen benchmark results](benchmark.json)
