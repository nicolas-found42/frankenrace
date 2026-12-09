# Swiss Federal Roads Office type approvals

The December 2026 FEDRO passenger-car workbook contains 128,608 German-language approval rows dated 1995–2026. The pinned study evaluated all 1,262 catalog IDs. Its commercial-name index associated 528 IDs with at least one candidate and retained 22,949 distinct approval revisions. Nine catalog IDs passed the European identity and published-specification filters. Six already had the dimensions this adapter could corroborate. [Pinned study projection](projection.json) · [FEDRO workbook](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4300-Datensaetze/TAS_Personenwagen.xlsb) · [FEDRO vehicle data and coverage](https://www.astra.admin.ch/en/vehicle-data)

| Catalog vehicle | Swiss approval and version | Additional geometry |
| --- | --- | --- |
| GT4 Ford Focus RS ’02 | [1FH263:0](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1FH263.json) | 1.762 m body width |
| GT4 Ford Focus ST170 ’03, European hatchback | [1FH231:0](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1FH231.json) and [1FH232:0](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1FH232.json) | 4.174 m length, 1.702 m body width, 2.615 m wheelbase |
| GT4 Nissan 350Z (Z33) ’03, European launch coupe | [1NA259:0](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1NA259.json) | 4.310 m length, 1.815 m body width, 2.650 m wheelbase |

## Selection and measurement

- The Swiss approval must have started by the end of the catalog year and remain valid for at least part of it, within the four-year lookback used for this scan. Dates are validated as calendar dates. First-admission year, approval year and model year are distinct dates. The exact Swiss identifier and version identify the approval document. The workbook and direct JSON must agree on that identity, the approval and revision dates, the body code and engine power.
- A qualifying row needs a known make, a production passenger model, a European market assignment at the start of the existing identity description, a compatible retail trim, and published engine output within 1 kW. Explicit competing market assignments block qualification. A shared type or engine code can account for that code in the model name. Claimed body and gearbox variants must agree with approval metadata. Candidate selection for an offered field excludes that field from the geometry checks. Other previously sourced geometry must agree within 5 mm. All independently qualifying records must report the same complete scalar before the adapter fills a field missing from both authored and estimated inputs.
- FEDRO length, width and first axle spacing are millimetres. Swiss regulated width excludes mirror assemblies. The first and second axle centres define wheelbase. A numeric lower and upper endpoint means the approval covers a range. A single published value can contribute when the other identity and evidence checks pass. [Swiss VTS Articles 6 and 38, historical edition](https://www.fedlex.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/1995/4425_4425_4425/20030401/de/pdf-a/fedlex-data-admin-ch-eli-cc-1995-4425_4425_4425-20030401-de-pdf-a.pdf#page=24) · [Official TAS schema](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4250-json-Schema/govServices_TypeApproval_Schema.json)
- Swiss M1 running-order mass can include equipment, fluids, at least 90% fuel and a conventional 75 kg driver. The exported evidence preserves the approval's actual mass field and range. For example, 1AB524 specifies 1,785 kg for the 2007 Aston Martin V8 Vantage Roadster, exactly 75 kg above the manufacturer's 1,710 kg brochure figure. The M3 CSL approval and manufacturer's published weights still differ after aligning the driver allowance. The geometry overlay makes no mass conversion. [Swiss VTS Article 7](https://www.fedlex.admin.ch/filestore/fedlex.data.admin.ch/eli/cc/1995/4425_4425_4425/20030401/de/pdf-a/fedlex-data-admin-ch-eli-cc-1995-4425_4425_4425-20030401-de-pdf-a.pdf#page=6) · [Aston Martin approval](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1AB524.json) · [BMW M3 CSL approval](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1BB228.json)
- The adapter abstains on ambiguous market or trim and rows outside this passenger-approval scope. Net power, torque, speed, and transmission fields remain approval evidence. A permitted or declared top speed is distinct from a measured terminal speed. The supplied rows add dimensional inputs only.

The held-out manufacturer comparison identified market hazards. The Swiss AP1 Honda S2000 is 177 kW versus the 183.875 kW Japanese control. The 170 kW Swiss Mazda RX-8 HP has the same wheelbase as the Japanese Type S control, whose reported output is 184 kW. The Clio V6 Swiss Phase 1 approval agrees with the German brochure's length, width and rounded power, with a 6 N·m difference in peak torque. [Swiss S2000 approval](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1HA216.json) · [Honda Japan factbook](https://www.honda.co.jp/factbook/auto/s2000/199904/050.html) · [Swiss RX-8 HP approval](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1MA649.json) · [Mazda Japan launch release](https://newsroom.mazda.com/ja/publicity/release/2003/200304/0409.html) · [Swiss Clio approval](https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/4100-json-Files/MV_1RA404.json) · [Renault Germany launch dossier](https://presse.renault.de/90/?lang=deu)

## Regeneration

Run from the repository root with [uv](https://docs.astral.sh/uv/) and Python 3.12. The adapter downloads the current workbook on a cold cache. It checks each proposed dimension against the exact version in the individual FEDRO JSON, then records the response hashes in the [projection](projection.json).

```sh
uv run --no-project --python 3.12 --with python-calamine==0.10.0 python -B \
  tools/vehicle_specs/registry/roster.py
```

Use `--check` with the cached workbook and the catalog and profile revisions identified by the projection hashes to verify the study. `--catalog` and `--profiles` select those input files. Use `--refresh` to retrieve the latest workbook and individual approvals. Use `--full-candidates .afk/research/bulk-registry/roster-candidates.json` to retain per-ID decisions, candidate revision IDs, field values and invariance. The checked-in projection keeps the study counts, nine qualifying approval families, and official receipts for the seven added dimensions. The release runs `check_receipts.py` to verify those accepted dimensions directly from their checked-in approval receipts.


Run the focused matching checks with the same parser dependency.

```sh
uv run --no-project --python 3.12 --with python-calamine==0.10.0 python -B   -m unittest discover -s tools/vehicle_specs/registry
```
