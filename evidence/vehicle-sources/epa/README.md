# U.S. EPA Test Car List road load

The adapter scanned all 1,262 catalog IDs against 52,865 EPA test records from U.S. model years 1984–2009. It found 21,007 records with complete nonzero target A/B/C. The pinned snapshot includes all 26 annual releases, the additional 2009 late release and both EPA field dictionaries. The 1984–1997 records have no published A/B/C fields. The 1998 and 1999 files contain 28 and 18 complete target records respectively. The input manifest records original and resolved URLs, HTTP revisions where supplied, retrieval time, byte counts and SHA-256 digests. [EPA annual data and field dictionaries](https://www.epa.gov/compliance-and-fuel-economy-data/data-cars-used-testing-fuel-economy)

| Discovery or qualification step | Catalog IDs |
| --- | ---: |
| Display-name substring and explicit year | 198 |
| Same filter, with a target tuple in some source row | 85 |
| Model-family keys from catalog display labels, codes and ID suffixes | 359 |
| Model-family leads with any A/B/C | 166 |
| Model-family leads with A/B/C and an explicit catalog model year | 124 |
| Existing asset data sufficient for automatic qualification | 0 |
| Independently reviewed configurations | 22 |
| At least one exact EPA test-configuration join | 21 |
| Newly accepted road-load profiles after independent review | 10 |
| Independently corroborated manufacturer power additions | 3 |

The full-roster pass uses catalog strings and codes. It strips generic labels and ignores opaque donor codes as model names. Exact-year leads come from documented catalog model years. Code suffixes can suggest a year for search. For models with no year, the audit can show cross-year leads. Search alone establishes neither grade nor U.S. identity.

The deterministic existing-asset check attempts to read quoted U.S. market, model year, displacement, rated hp, gearbox and driven axle from the curated vehicle specs. The diagnostic gate ignores estimates such as tire radius, curb mass or aero when they play no role in that join. It still blocks estimates of identity fields and unknown estimate keys. Of 124 exact-year target leads, 62 lack a curated OEM profile, 46 lack a cited explicit U.S. market label, one has estimates of identity fields, six lack the quoted exact model year, and nine lack at least one necessary quoted technical attribute. Seventeen leads overlap the 21 reviewed controls. All ten additions needed independent reviewed anchors.

The family check retains all observed same-year, explicit-make carline records, including all engines, gearboxes, driven axles and blank targets. Of the 124 exact-year leads, 62 lack a cited OEM profile, seven have estimates in identity fields, 40 lack explicit U.S. identity, and three lack a compatible explicit-make family lead. Eleven have conflicting targets, up from eight under the blanket estimate gate, and one includes incomplete rows. Zero show observed invariance and zero emit an overlay automatically. The newly exposed conflicts are the two Focus SVT catalog IDs and the MC3 350Z, whose existing coefficients represent a separately tested Track grade. Separately tested reviewed anchors show apparent agreement on all discovered R8, R32, G500 and V8 Vantage rows. The Vantage’s EPA labels leave convertible coverage unproven. The Test Car List supplies a bound over listed test configurations and does not establish complete production-family coverage.

An independent anchor establishes the U.S. year, body or grade, displacement, rated hp, driven axle, and permissible gearbox codes, with exact normalized EPA manufacturer and carline labels. The adapter then retains all eligible EPA records. Where eligible published source rows span multiple configurations, all must have traceable vehicle and test IDs and the same complete original target tuple. It checks gearbox coverage for each eligible variant. The previous nine profiles are frozen as exclusions. The existing MC3 350Z Track representative remains outside the strict acceptance gate because the native catalog does not identify its retail grade.

| Check | Observed outcome |
| --- | --- |
| 2004 Acura RSX Type-S | Only the 200 hp six-speed manual stock configuration qualifies. The regular RSX's 160 hp rows are excluded. |
| 2004 Acura NSX | Native 3.2-liter and six-speed gearbox lead to the U.S. manual. The 3.0-liter automatic is distinct. |
| 2008 Audi R8 | Both exact 4.2-liter quattro Coupe gearboxes have identical target A/B/C. |
| 2008 Audi S5 | Exact manual and automatic records have different A/B/C. |
| 2008 Audi RS4 | Exact sedan and Cabriolet records disagree despite common engine and gearbox. |
| 2006 Nissan 350Z Roadster | Factory 300 hp manual and 287 hp automatic are separate. Both have complete road-load tuples, and their A terms differ. Native gearbox remains unknown. |
| 2004 Chevrolet Silverado SS | Original U.S. stock 345 hp SS is AWD. EPA's equal-power 2WD test vehicle has different A/B/C and is excluded. |
| 2004 Ford Focus SVT | The 170 hp six-speed FWD EPA tests 1051852/1051853 have the same tuple as the 2002 three-door, but the 2004 EPA carline leaves 2004 three-door vs five-door test-body coverage unresolved. |
| 2009 Mitsubishi Eclipse GT Spyder | Mitsubishi's 265 hp manual is qualified for curb mass and gearing. EPA's MY2009 Spyder has manual `EB08-B832` at 260 hp with A/B/C 29.1910, 0.410550, 0.018237. Its 260 hp automatic `EB08-B831` has 40.2690, 0.250030, 0.018907. Both repeat the underlying MY2008 test numbers. The rating change and absent body-specific coastdown carryover proof block the transfer. [Published and native configuration](../mcla-mass/README.md#2009-mitsubishi-eclipse-gt-spyder) |
| 2004 Chrysler Crossfire | Chrysler publishes 215 hp. The EPA table's 168 hp rows fail the exact rating check. |
| 2001 Acura Integra Type R and 2003 Acura CL Type-S | Exact connection to the test records; target A/B/C missing. |
| 2007 Aston Martin V8 Vantage Roadster | EPA gearbox-specific records do not identify the convertible body. |
| 2008 Range Rover Sport Supercharged | Rockstar and the native power field identify the 390 hp trim. Its two US EPA six-speed AWD test rows share one target tuple. [Identity and sensitivity study](../mcla-range-rover.md) |

Target road load uses (F(v)=A+Bv+Cv^2). EPA publishes target coefficients in lbf, lbf/mph, and lbf/mph². The adapter multiplies A by 4.4482216152605 N/lbf, divides B by 0.44704 m/s per mph after that force conversion, and divides C by the square of that speed conversion. B can legitimately be negative in a fitted polynomial. These are target road-load coefficients. Dynamometer set coefficients and early dynamometer horsepower settings have separate fields and supply no substitutions. Equivalent test weight in QA is the assigned dynamometer test inertia in pounds and is unsuitable as curb mass. Late-2009 source rows carry liters and separate gearbox type/count fields, so the full audit retains both source values and normalized lookup keys. [2000–2009 field definitions](https://www.epa.gov/system/files/documents/2026-08/fuel-economy-test-car-list-field-definitions-for-model-years-2000-2009_1.pdf) · [1999 and earlier field definitions](https://www.epa.gov/system/files/documents/2026-08/fuel-economy-test-car-list-field-definitions-model-years-1999-and-earlier.pdf) · [EPA road-load procedure](https://www.ecfr.gov/current/title-40/chapter-I/subchapter-U/part-1066/subpart-D/section-1066.305)

## Engine power and driven axle

The EPA test vehicle rated horsepower field corroborates the U.S. manufacturer's engine rating. It is `VC_RTD_HP_MSR` in the regular 2000–2009 tables and `rhp` in the 1998–1999 archive. One mechanical hp equals 0.74569987158227022 kW. The dynamometer horsepower field represents a separate test setup value. Rated-field eligibility requires traceable records and a reviewed configuration match across eligible gearboxes. It runs independently of road-load agreement and retains authored direct and estimated power. A donor rating is corroborated if it is within both 1% and 1 kW of the manufacturer figure. The adapter flags retained torque curves whose compatibility is unverified. A conflicting donor power rating with an unverified curve requires further review before applying new power. [EPA 2000–2009 field definitions](https://www.epa.gov/system/files/documents/2026-08/fuel-economy-test-car-list-field-definitions-for-model-years-2000-2009_1.pdf#page=3) · [EPA 1999 and earlier field definitions](https://www.epa.gov/system/files/documents/2026-08/fuel-economy-test-car-list-field-definitions-model-years-1999-and-earlier.pdf)

| Tested configuration | Original rating | Published overlay | EPA test numbers |
| --- | ---: | ---: | --- |
| 2003 Mercedes-Benz G500 5.0 AWD | 292 hp | 217.744 kW | 1044916, 1044882 |
| 2004 Chevrolet Silverado SS 6.0 AWD | 345 hp | 257.266 kW | 1050462, 1050461 |
| 1999 Mitsubishi Eclipse GSX AWD five-speed manual | 210 hp | 156.597 kW | 940745, 940746 |

The pre-import runtime selected 671.130 kW for the G500, 745.700 kW for the Silverado SS, and 462.334 kW for the Eclipse GSX. The G500 and Silverado profiles qualify for road load. The Eclipse contributes only its rated power through the EPA adapter, since both strict rows have blank target coefficients. The archived tests put the four-speed AWD automatic at 205 hp and also list a five-speed FWD car at 210 hp. Both configurations are held in the rejected source rows. [Mercedes-Benz model-year certification letter](https://static.nhtsa.gov/nhtsa/downloads/MfrMail/01-022-N11B-9315.pdf#page=7) · [Chevrolet model-year specification](https://xr793.com/wp-content/uploads/2021/11/2004-Chevrolet-Silverado-Spec-Sheet.pdf#page=2) · [Retained EPA decisions](qa.json)

The game’s exact 1999 GSX tune selects AWD mode 3 and five forward gears. Mitsubishi’s US brochure gives 210 hp at 6,000 rpm and 214 lb-ft at 3,000 rpm for the manual GSX, along with 3,270 lb curb weight and 50.5 in nominal height. The model-year 1999 service specification names its W5M33-2-MUZT. Its five forward ratios are 3.083, 1.684, 1.115, 0.833 and 0.666, with 3.166 reverse. The solver’s single final reduction uses the front path of 1.275 primary times 3.800 differential, giving 4.845. The 1.074 transfer reduction belongs to the rear branch. The brochure and service table provide no fuel cutoff or tachometer redline, and the fixed front axle share remains an estimate. At this source precision the stock GSX data support two engine peaks, with the running torque curve still modeled between them. [Mitsubishi US brochure](https://importarchive.com/brochures/mitsubishi/mitsubishieclipse1999_01/mitsubishieclipse1999_01_016.jpg) · [Mitsubishi MY1999 service table](https://charm.li/images/IMP21Q313/asian590/1164646759/) · [Original game gearbox receipt](../mcla-drivetrain/receipt.json)

No driven-axle fractions qualified. The EPA four-wheel-drive code supplies no torque split. A new front- or rear-drive fraction requires independent configuration corroboration, no authored or donor axle value, and a materially different estimated fraction in the tracked original donor input. The importer reads only pre-overlay tracked assets for the comparison, so a compiled runtime result cannot change eligibility or QA.

## Reproduce from repository root

```sh
python3 tools/vehicle_specs/epa/fetch.py restore
python3 tools/vehicle_specs/epa/ingest.py --evidence-dir evidence/vehicle-sources/epa \
  --audit-dir .afk/research/bulk-epa
python3 -m unittest discover -s tools/vehicle_specs/epa -p 'test_*.py'
```

Python uses the system `unzip` command for the oldest Implode archives. `restore` hash-verifies the data and dictionaries against the pinned manifest. `--verify-index` also checks the versioned snapshot of the mutable EPA listing page. `--audit-dir` emits the complete discovery ledger plus raw row-level decisions. An optional `--native-profiles` argument can add a separately supplied donor-label snapshot to discovery. The checked acceptance and QA use only the tracked inputs and the pinned EPA snapshot. For a focused raw diagnostic, run `python3 tools/vehicle_specs/epa/ingest.py --inspect 2008 '^RS4'`.
