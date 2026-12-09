# Japanese-market grade catalog pilot

Toyota’s Japanese used-car site publishes structured grade histories for Honda, Mazda and Nissan. The bounded pilot resolved 50 of 266 franchise catalog entries to unique grade leads. Fifteen retained detail pages served 22 of those entries. One field gained independent manufacturer provenance and passed the import gate. The 2002 Honda NSX Type R rear track is **1.540 m**. This equals the native GT4 value, so its numerical behavior stays the same. [Honda Fact Book](https://www.honda.co.jp/factbook/auto/nsx-r/200205/11.html), [Toyota U-Car grade 2003621](https://toyota.jp/ucar/catalog/brand-HONDA/car-NSX/200205/2003621/)

## Scope and comparison

The population consists of GT1/GT4 catalog IDs with Honda, Mazda or Nissan maker codes. Explicit export-market, concept, race, and GT1 racing-body names account for 134 screen-outs. The 266 remaining entries are candidate Japanese road grades. The screening cannot confirm the market or road status of every ambiguous name. The three brand indexes listed 299 families. Within each make the seven indexed families representing the most candidate catalog IDs were retained, with ties resolved by URL. Their 3,808 structured grade rows are in the projection. Three pre-reviewed original OEM controls reserve detail slots after identity matching. Remaining detail slots go to grade leads shared by the most catalog IDs, then URL order. Three indexes, 21 family pages and 15 detail pages comprise the 39-page receipt. [Honda index](https://toyota.jp/ucar/catalog/brand-HONDA/), [Mazda index](https://toyota.jp/ucar/catalog/brand-MAZDA/), [Nissan index](https://toyota.jp/ucar/catalog/brand-NISSAN/)

| Population | Candidate catalog IDs | Normalized-name assignments | Outside assigned edition years | Unique strict grade leads |
| --- | ---: | ---: | ---: | ---: |
| Honda | 85 | 65 | 31 | 14 |
| Mazda | 66 | 44 | 18 | 10 |
| Nissan | 115 | 83 | 34 | 26 |
| Total | 266 | 192 | 83 | 50 |

Both approaches use the same normalized maker and family, including limited marketed-name aliases. The name baseline ranks grade suffix similarity inside the fetched family, with URL order as the tie-breaker. The strict pass requires an applicable model year, consistency with any explicit chassis token, a normalized exact grade, stock axle drive, and the native count of forward gears or an independently marked CVT. When explicitly labeled sedan or coupe, the candidate’s door count participates in the body-prefix handling. Multiple surviving editions always abstain. Sixty-three rows stopped at year/chassis, 47 at exact-grade text, 32 at ambiguity, 51 at unlisted or unrecognized families, and 23 at the family cap. Of the 50 unique strict leads, 20 choose a grade different from the name baseline. The 83 out-of-edition choices measure a demonstrable identity inconsistency. They leave other types of mismatch and actual model-wide accuracy unmeasured.

| Reviewed catalog ID | Bounded method result | Original manufacturer control |
| --- | --- | --- |
| `gt4_hond0031` | Name alone takes the identically labeled November 1992 E-NA1 5MT. Strict selection takes May 2002 LA-NA2 6MT grade 2003621. | Honda’s May 2002 Fact Book gives 1.510 m front and 1.540 m rear in the LA-NA2 column. U-Car gives 1510/1540 mm. [Honda](https://www.honda.co.jp/factbook/auto/nsx-r/200205/11.html), [1992 grade](https://toyota.jp/ucar/catalog/brand-HONDA/car-NSX/199211/2001771/), [2002 grade](https://toyota.jp/ucar/catalog/brand-HONDA/car-NSX/200205/2003621/) |
| `gt4_mazd0007` | Both select April 2002 GF-FD3S Spirit R Type A, grade 2502954, 2 seats and 5MT. Spirit R Type B also uses a 5MT and has 4 seats. Type C has 4 seats and a 4AT. | Mazda’s launch table gives 206 kW, already authored. The sampled manufacturer release does not give absolute curb mass or axle track. The catalog’s 1.460 m rear track, 4.300 final and 3.288 reverse remain single-source within this pilot. [Mazda launch release](https://newsroom.mazda.com/ja/publicity/release/2002/200203/0325.html), [U-Car grade](https://toyota.jp/ucar/catalog/brand-MAZDA/car-RX7/200204/2502954/) |
| `gt4_niss0087` | Both select the February 2002 UA-PV35 Skyline 350GT-8 sedan grade 1507031. The native eight-position count is grouped with the CVT identity. The eight manual positions represent selectable ratios on the Extroid CVT. | Nissan’s launch confirms the grade and transmission. It supplies no independent numerical control for the listed 1,550 kg, 1.505 m rear track or 3.692 final. [Nissan release](https://global.nissannews.com/ja-JP/releases/020131-01), [U-Car grade](https://toyota.jp/ucar/catalog/brand-NISSAN/car-SKYLINE/200202/1507031/) |

The grade catalogs describe many variants well enough to generate research leads. Historical coverage is uneven. RX-7 records span Savanna, Efini and Mazda families, named facelift editions can overlap the same year, and an English game name may identify a generation or a trim differently. A unique surviving row is conditional on the indexed family and available editions. For ordinary transmissions the native data supply a count of ratios; they do not independently distinguish same-count automatic and manual variants. The strict selection therefore remains a lead until original evidence corroborates the exact configuration and individual field.

## Field-level gate

The original receipt retains the OEM headings, reviewed market and grade identity, and the relevant original cells with units. Replay parses OEM cells and U-Car cells separately. Values agree only after exact unit conversion, with no tolerance-based equivalence or inferred gear ratios. U-Car details must also return the same chassis code as their indexed grade. The solver accepts rear track for this pilot. Its admission requires exact OEM type and field labels as well as no more-specific authored value.

| Disposition | Catalog ID × field observations |
| --- | ---: |
| Qualified rear track | 1 |
| Independently matched and already authored | 9 |
| Independently matched front track, outside compiler scope | 1 |
| Independent value present with no U-Car value | 2 |
| U-Car value present without independently verified exact field | 243 |

The Honda front track is corroborated at 1.510 m. Honda also reports a 3.186 reverse gear and a 4.235 final drive, while the exact paired U-Car detail presents placeholders for both. Mazda’s U-Car, GAZOO and Goo-net Spirit R A records share grade identifier 2502954 and matching numerical/specification structure. U-Car uses GAZOO image links. Nissan’s U-Car and GAZOO exact grades share identifier 1507031. Treat those records as one corroboration family because their independent collection has not been established. Cross-publisher agreement within those records does not qualify an import. [GAZOO Mazda 2502954](https://gazoo.com/catalog/maker/MAZDA/RX7/199710/2502954/), [Goo-net Mazda 2502954](https://www.goo-net.com/catalog/MAZDA/RX7/2502954/), [GAZOO Nissan 1507031](https://gazoo.com/catalog/maker/NISSAN/SKYLINE/200106/1507031/)

## Reproduction

From the repository root, Python 3.10 or later supports offline replay and focused controls.

```sh
python3 -B tools/vehicle_specs/japan_grades/probe.py
python3 -B -m unittest discover -s tools/vehicle_specs/japan_grades -v
```

[Projection](projection.json) retains the grade IDs, raw relevant detail cells, page SHA-256 hashes and allocation. [Original manufacturer receipts](original-oem-controls.json) retain deliberately narrow reviewed source excerpts. [Comparison](comparison.json) records all screening decisions, candidate counts and field abstentions. [Accepted](accepted.json) is the compiler adapter. Offline replay uses tracked inputs only. A second refresh from the cached 39 original pages produced a byte-identical projection, comparison and compiler adapter. The controls check the three manufacturer identities, a synthetic wrong date/drive/gear/chassis and ambiguity, and rejection when the recorded U-Car rear track disagrees with the independent Honda row.

Optional live refresh requires `curl`, `beautifulsoup4==4.14.3` and `lxml==6.0.2`. Run `python3 -B tools/vehicle_specs/japan_grades/probe.py --refresh`. The default allocation makes at most 39 requests on the Toyota U-Car domain, starts them at least one second apart, and caches responses under `.afk/research/japan-grades-cache`. Explicit larger pilot caps have a 56-request ceiling. Changed source responses can alter the projection, and the reports retain failed sections. Keep the pinned projection for historical replay.
