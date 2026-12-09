# U.S. dynamic maneuver telemetry for model years 2000–2009

The December 9, 2026 screen found **zero publicly retrievable, synchronized steering and vehicle response traces for an exact roster configuration**. Published NHTSA plots exist, and the public API documents curve downloads. The identified plots lacked a qualified roster match, and the inventory searches yielded no eligible raw runs. The conclusion is bounded by the tested public sources. The search did not establish the holdings of an unindexed or unpublished archive. No vehicle input changed and no maneuver pilot ran.

## Fleet screen

The official ratings CSV contains 3,265 rows in the era, with 725 **No Tip**, 24 **Tip**, and 2,516 blank dynamic outcomes. The roster had 478 entries in the era, including 25 with a year explicit in the name and missing from the structured year field. The screen excluded 103 based on the class or names of concept, competition, police and motorcycle entries. It then used the same model year, the longest normalized family prefix, and compatible makes where the name supplies one. Tied distinct families were omitted. Of 375 screened entries, 96 yielded family leads and five had at least one nonblank dynamic outcome. This is a discovery heuristic with possible omissions and false matches, so every lead needs a separate configuration check. [NHTSA ratings catalogue](https://www.nhtsa.gov/nhtsa-datasets-and-apis#ratings), [ratings CSV field definitions](https://static.nhtsa.gov/nhtsa/downloads/Safercar/Safercar_data_READ_ME_file.txt), [screen receipt](receipt.json).

| Roster ID | NCAP family outcomes | What prevents a configuration match |
| --- | --- | --- |
| `gran-turismo-4/gt4_subr0029` | 2004 Impreza 4 DR, No Tip | No STI spec C identification. The live family API returned a wagon. |
| `gran-turismo-4/gt4_toyt0062` | 2004 Tacoma 4 DR, Regular Cab and Extended Cab, Tip in all three rows | X-Runner package and driven axles unresolved. |
| `midnight-club-3-remix/mc3_vp_silverado_ss_04` | 2004 Silverado 4 DR, Regular Cab and Extended Cab, No Tip in all three rows | SS package, drivetrain and test load unresolved. |
| `midnight-club-3-remix/mc3_vp_d_yukon_05` | 2005 Yukon 4-DR, Tip. 4-DR W/ESC, No Tip. | ESC, drive and suspension configuration unresolved. |
| `ford-racing-2/f150_2004` | 2004 F-150 SuperCab and Regular Cab, No Tip in both rows | FX4 package, cab, bed and powertrain unresolved. |

The official CSV uses distinct fields for the dynamic `TIP` outcome, static stability factor and rollover probability. Numeric frontal, side and pole crash test identifiers refer to those programs. The twelve live vehicle-ID details returned from the five make/model/year searches supplied no dynamic rollover test identifier or sensor samples. The Yukon illustrates how its family result depends on identifying ESC. [Yukon 4-DR ratings](https://api.nhtsa.gov/SafetyRatings/VehicleId/1588), [Yukon 4-DR W/ESC ratings](https://api.nhtsa.gov/SafetyRatings/VehicleId/1666).

## Public inventories and independent study archives

- **Modern Crash Avoidance Database (CADB).** Its data guide explicitly defines Dynamic Rollover separately from Static Stability Factor and the OpenAPI documents test-level and channel-level curve downloads. The unauthenticated list returned HTTP 200 with an empty array. Unfiltered, era, Fishhook-title and DRO-configuration searches also returned HTTP 200 with zero matches. NHTSA’s modernization paper says older crash-avoidance records had been stored in the Vehicle Crash Database and pre-CADB crash-avoidance data had yet to be populated in CADB. [Crash Avoidance reference guide](https://www.nhtsa.gov/sites/nhtsa.gov/files/2025-05/crash-avoidance-test-reference-guide-volume-4-2024.pdf#page=12), [CADB OpenAPI](https://nrd.api.nhtsa.dot.gov/nhtsa/cadb/v3/api-docs), [modernization paper, p. 19](https://static.nhtsa.gov/esv/pdf/ESV/Proceedings/28/ESV26-239_CTD-WEBSAT.pdf#page=19).
- **Legacy Vehicle Crash Database (VehDB).** Three HTTP 200 pages emitted 2,488 rows with 2,436 distinct test numbers. Two responses reported 2,436 as their total and the third reported 2,488. The script therefore reports both the observed row count and the deduplicated count. The title, test type and configuration search yielded 16 rollover entries. They were a motorcoach study (6797), an Expedition occupant-restraint series (6954–6963), and five Dynamic Rollover Test System crash tests (7442, 7443, 7499, 7500 and 7501). Test 7443 has actual instrumentation metadata, including accelerometer axis and units. Its test detail describes the UVA crash rollover fixture. This control verifies the public instrumentation lookup while excluding an apparently relevant Cobalt result on procedure. The search cannot find maneuvers whose catalogue metadata lacks relevant terms. [VehDB OpenAPI](https://nrd.api.nhtsa.dot.gov/nhtsa/vehicle/v3/api-docs), [7443 test detail](https://nrd.api.nhtsa.dot.gov/nhtsa/vehicle/api/v1/vehicle-database-test-results/get-test-detail/7443), [7443 instrumentation](https://nrd.api.nhtsa.dot.gov/nhtsa/vehicle/api/v1/vehicle-database-test-results/get-instrumentation-info/7443).
- **Official reports and proceedings.** NHTSA introduced the ratings Fishhook for MY2004. Its development policy names test vehicles including a Focus wagon and extended-cab Tacoma and Silverado examples, with no exact match to the respective roster grades established. An independent 2007 ESC study plots measured lateral position (ft) over time (s) for a 2005 BMW M3 and a 2006 Mercedes ML350, with ESC enabled. The roster has the 2004 M3 and 2003 M3 CSL, and has no ML350. The same paper names MY2005 Chrysler 300C and Nissan 350Z in the partial-off ESC cohort without a raw series or the exact stock configuration. The 2005 NHTSA maneuver study documents nominal load, OE tires at placard pressure, and both enabled and disabled ESC. It plots steering and measured vehicle responses for a 2004 Savana 3500 that is absent from the roster. Its 2002 Corvette does not establish a match to the roster's different model years. Anonymous Regulations.gov docket queries returned HTTP 429, leaving attachment coverage unresolved. [2003 Final Policy, Table 5](https://www.govinfo.gov/content/pkg/FR-2003-10-14/html/03-25360.htm), [2007 ESC study, Figure 6](https://static.nhtsa.gov/esv/pdf/ESV/Proceedings/20/07-0456-O.pdf#page=8), [2005 handling study, Figure 9](https://static.nhtsa.gov/esv/pdf/ESV/Proceedings/19/05-0221-O.pdf#page=9).

## Replay with local source data

From the repository root, supply an original or later user-supplied Safercar CSV. The script is offline and supports Python 3.9 or newer. `--all-family-leads` exposes the unsuccessful candidates for inspection. Use `--catalog` for a separate catalogue snapshot. The receipt includes both input SHA-256 digests, so a later dataset or catalogue revision is identifiable.

```sh
nhtsa_archive=.afk/research/nhtsa-maneuvers
mkdir -p "$nhtsa_archive"
curl -fLsS https://static.nhtsa.gov/nhtsa/downloads/Safercar/Safercar_data.csv \
  -o "$nhtsa_archive/ratings.csv"
python3 evidence/vehicle-sources/nhtsa-maneuvers/screen.py "$nhtsa_archive/ratings.csv"
```

The optional inventory replay reads saved JSON from the same scratch directory. To acquire a new snapshot, use the query paths below. Preserve the raw responses and record the date. A current response may differ from the historical receipt.

```sh
cadb=https://nrd.api.nhtsa.dot.gov/nhtsa/cadb/api/v1/ca-database-test-results
vehdb=https://nrd.api.nhtsa.dot.gov/nhtsa/vehicle/api/v1/vehicle-database-test-results
curl -fLsS "$cadb" -o "$nhtsa_archive/cadb-list.json"
curl -fLsS "$cadb/by-search?modelYearFrom=2000&modelYearTo=2009&count=1000&pageNumber=0" -o "$nhtsa_archive/cadb-2000-09.json"
curl -fLsS "$cadb/by-search?title=fishhook&count=1000&pageNumber=0" -o "$nhtsa_archive/cadb-fishhook.json"
curl -fLsS "$cadb/by-search?testConfiguration=DRO&count=1000&pageNumber=0" -o "$nhtsa_archive/cadb-direct-dro.json"
curl -fLsS "$cadb/by-search?count=2&pageNumber=0" -o "$nhtsa_archive/cadb-sample.json"
curl -fLsS "$cadb/by-search?count=20&pageNumber=1" -o "$nhtsa_archive/cadb-page-one.json"
for spec in first:0 second:1 third:2; do
  curl -fLsS "$vehdb/by-search?modelYearFrom=2000&modelYearTo=2009&count=1000&pageNumber=${spec#*:}" \
    -o "$nhtsa_archive/veh-era-${spec%:*}.json"
done
python3 evidence/vehicle-sources/nhtsa-maneuvers/screen.py "$nhtsa_archive/ratings.csv" \
  --archive "$nhtsa_archive" > "$nhtsa_archive/replayed.json"
diff -u evidence/vehicle-sources/nhtsa-maneuvers/receipt.json "$nhtsa_archive/replayed.json"
```

## Screening a future raw run

Start with the test ID, source file hashes and procedure version. Match model year, market, trim, body, drivetrain and steering configuration. Record weighed test load and its distribution, outriggers, tires and pressures, surface, entry speed, and ESC state and disable procedure. Require synchronized samples of measured steering angle, speed, yaw rate and lateral acceleration, with sample intervals, units, reference axes, signs and sensor positions. Handwheel angle needs its own mapping to road-wheel angle. Commanded steer and measured steer need separate channels when both are available. A matched sublimit steer could validate planar yaw and lateral response. Wheel lift or rollover requires additional measurements and a model that resolves the roll and vertical dynamics.
