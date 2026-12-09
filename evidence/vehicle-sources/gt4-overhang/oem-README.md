# GT4 production overhang dimensions

The authored profiles use the front share of a road car's bumper-to-axle distances. It is computed as front / (front + rear). The share is dimensionless. The running gear applies it to its effective length minus wheelbase. The body offset remains relative to the centre of gravity, whose axle-weight derivation is independent of these exterior dimensions.

The [OEM and type-approval receipt](oem-controls.json) contains 17 exact road identities. Sixteen qualify as authored inputs. Nine are from Swiss FEDRO type approval and seven are from period Chevrolet or manufacturer road-base homologation. For Mercedes CL 600 and CLK 55 AMG the approval explicitly gives both overhangs. For the other seven Swiss approvals the reported rear overhang, length and axle spacing define the front overhang by subtraction within each revision. The replay requires a passenger car with two axles, one value per dimension per revision, unanimous applicable approvals, and an exact match in our existing European model, year, grade and power qualification. It preserves each source locator and original response hash. Reported and derived front values carry distinct provenance. [Swiss type approval specification pp. 11–13](https://www.astra.admin.ch/dam/astra/de/dokumente/homologation_vonfahrzeugen/wegleitung_atg_ntg.pdf.download.pdf/wegleitung_atg_ntg.pdf#page=13) · [European identity and geometry screening](../registry/research.md)

The Chevrolet documents define horizontal bumper-to-axle dimensions using the factory nominal road body with standard bumper equipment. Passenger and cargo loading in the height and clearance rows defines vertical measurements. The original Nissan and Mitsubishi homologation forms give nominal road-body dimensions and tolerances. These sources establish the independent exterior geometry used in the comparison. [1963 Corvette AMA definitions](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1963-Chevrolet-Corvette.pdf#page=52) · [Nissan FIA A-5405](https://historicdb.fia.com/sites/default/files/car_attachment/1618236001/homologation_form_number_5405_group_a.pdf#page=2) · [Mitsubishi FIA A-5559](https://historicdb.fia.com/sites/default/files/car_attachment/1601046301/homologation_form_number_5559_group_a.pdf#page=2)

Fifteen active lengths and wheelbases already agree with source values to within 2 mm. Their existing settings are retained. The GT4 1963 Corvette 0837 coupe's game stock length was 4.448 m. Chevrolet's same-year nominal 175.3 in (4.45262 m) now supplies length. The resulting split uses 32.0 in front and 45.3 in rear. Chevrolet published this length in two independent table and drawing locations within the same information kit. Active wheelbase remains 2.489 m, consistent with the 98.0 in (2.4892 m) factory value. [AMA exterior length dimensions](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1963-Chevrolet-Corvette.pdf#page=40) · [Chevrolet body view](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1963-Chevrolet-Corvette.pdf#page=57)

The 1970 Chevelle SS 454 is a metric-only control. Its exact commercial LS6 Sport Coupe got a nominal 197.2 in (5.00888 m) length before optional equipment. The 5.029 m active length and game exterior mesh differ by about 20 mm from the factory standard body. The archive lists optional bumper guards, and the modeled car's guard fit remains unresolved. [Chevelle body identity](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1970-Chevrolet-Chevelle.pdf#page=126) · [Exterior dimensions](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1970-Chevrolet-Chevelle.pdf#page=128) · [Factory guard options](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1970-Chevrolet-Chevelle.pdf#page=93)

The bulk search found 382 Nissan archive exhibits and no overhang field in their structured measurements. Toyota's pinned lineage and Japanese retail grade records expose no longitudinal bumper split. The comparable UK Supra and MR2 primary releases differ from the roster's Japanese dimensions. GM's archive publishes exact model-year and body-dependent engineering dimensions, often as raster scans. Searching the existing image-rendered GM kits for the L101/L103/L104/L105 rows and reading the matched page images added the two 1969 Camaro grades, the 1969 Corvette, the 1963 Corvette and the Chevelle holdout. [Nissan archive projection](../nissan/archive-projection.json) · [Toyota grade and lineage receipt](../toyota/receipt.json)

## Donor comparison

The [native body receipt](body-geometry.json) contains signed LOD0 span and original GT4 CHASSIS wheelbase, with a separate VARIATION extent field. The comparison places the front at the negative model Z end and anchors the axles at half the native wheelbase on either side of the stock wheelbase midpoint. Normalization rescales both endpoints to the same independent external length minus wheelbase. Equal split and front/rear reversal share that external total.

| Method | Endpoint MAE | Largest endpoint error |
| --- | ---: | ---: |
| Scaled render extents and game axle midpoint | 15.39 mm | 46.56 mm |
| Scaled render share on published total | 11.46 mm | 35.15 mm |
| VARIATION extents and game axle midpoint | 14.71 mm | 46.61 mm |
| VARIATION share on published total | 10.78 mm | 38.21 mm |
| Equal share on published total | 76.31 mm | 168.91 mm |
| Reversed render share on published total | 154.78 mm | 315.34 mm |

MAE first averages the two endpoints and variant repeats within each of 15 independent bodies. The BMW 1 Series pair and the 1969 Camaro pair each count as one body. The 17 exact road IDs include the Chevelle standard body as a metric-only control. The checks measure longitudinal exterior overhang placement.

The original donor qualification admits 12 of these 17 cars. Its 10 mm three-source agreement check excludes the two BMW 1 Series models, the two 1969 Camaros and the 1989 BNR32. Those cars still have exact independent OEM or approval geometry. The accepted donor subset has 10.28 mm normalized MAE, against 86.24 mm for equal allocation and 177.04 mm for reversal.

The eight deliberate false aliases are reported separately. Seven have effective length and wheelbase within 7 mm of the unrelated source. The wrong Evo IV rally and Z33 roadster matches appear to agree within 3.2 mm and 7.2 mm in the normalized comparison. Both keep their own identities irrespective of this numerical similarity.

## Replay

From the repository root, generate the exact inputs selected by the simulation and replay the road-body and donor checks.

```sh
cargo run -q -p frankenrace-sim --example vehicle_inputs > /tmp/frankenrace-vehicle-inputs.json
python3 tools/vehicle_specs/check_gt4_oem_overhangs.py \
  --effective /tmp/frankenrace-vehicle-inputs.json --donor-panel
python3 -m unittest discover -s tools/vehicle_specs -p test_gt4_oem_overhangs.py
```

The default checker uses compact source projections and the pinned exact European approval identity set. Pass `--astra-dir` with the original `MV_*.json` responses to replay the exact source-byte hashes, revision row counts and per-field values directly. An optional `--native-scan` argument also verifies the tracked body values for this panel against the pinned full GT4 scan. Neither input is required for the simulation build.
