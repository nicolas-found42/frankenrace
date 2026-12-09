# Vehicle identity benchmark

**Strict vehicle-identity checks recovered 8 of 10 exact pairs with zero false exact matches.** The pinned Jev run recovered 6 of 10 with zero false exact matches at the preselected thresholds. Passing the strict abstentions to Jev recovered no additional exact matches. The result supports using deterministic identity checks first and reserving semantic scores for research triage on this panel.

## Panel

The panel contains 46 candidate pairs across 15 actual game catalog entries and 37 distinct public rows. The 10 exact, 26 contradicted, and 10 insufficient labels were hand-adjudicated from the catalog identity, vehicle documentation, and complete context, then frozen before live predictions. The hard cases include adjacent model years, incompatible engines and transmissions, coupe versus roadster or convertible, market and grade differences, and production rows that resemble race cars or concepts. Missing trim or gearbox is a separate `insufficient` label when it leaves plausible configurations open.

The comparison uses structured excerpts. EPA rows preserve their source fields and row locators. Curated rows transcribe short identity attributes from manufacturer documents. Catalog profiles use live catalog names and separately annotated identity attributes. For the default Nissan 350Z and GT4 Mustang GT, the target is the chosen real-world representative, respectively the US 2004 Track coupe and US 2005 4.6L manual fastback. Those annotations describe the query identity in this benchmark. They do not establish that the game metadata alone identifies all stock attributes. Acura NSX and RX-8 Shinka intentionally leave the gearbox unspecified because evidence supplied here establishes more than one factory alternative. [EPA downloadable data](https://www.fueleconomy.gov/feg/download.shtml) · [Nissan US press kit](https://usa.nissannews.com/en-US/releases/2004-nissan-350z-coupe) · [Ford 2005 Mustang GT technical sheet](https://www.crbscca.com/uploadedFiles/mvmaVTS/05%20Mustang%20GT.pdf#page=1) · [Acura 2004 NSX press kit](https://hondanews.com/en-US/releases/release-5ab0b6e2fc73d22d481d6b004c34c4fb-2004-acura-nsx-introduction) · [Mazda 2006 Shinka brochure](https://www.auto-brochures.com/makes/Mazda/RX-8/Mazda_US%20RX-8_2006.pdf#page=10)

Artifact paths and source IDs are stored for review. Model requests include only shuffled opaque pair identifiers, public vehicle names and selected identity fields. Gold labels, rationales, URL strings, EPA identifiers, original catalog identifiers, annotations' provenance and the reference library are absent from the requests. The same blind fields feed the control-based comparison. The panel measures pair adjudication after candidate generation and is a curated stress test with correlated rows. It provides neither a full-catalog retrieval estimate nor an independent estimate of field prevalence. Reference labeling and catalog profile enrichment came from the same research pass. The study does not establish model probability calibration.

## Results

| Method | Exact found | False exact | Exact precision | Exact recall | All labels correct | Insufficient predictions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Normalized name | 5 | 12 | 29.4% | 50% | 10/46 | 29 |
| Strict controls | 8 | 0 | 100% | 80% | 44/46 | 12 |
| Jev, confidence and margin gates | 6 | 0 | 100% | 60% | 30/46 | 26 |
| Strict controls with Jev for abstentions | 8 | 0 | 100% | 80% | 44/46 | 12 |

The name baseline strips make and year formatting, normalizes names to alphanumerics, and accepts a character sequence similarity of at least 0.72. It promoted 7 explicit contradictions and 5 insufficient pairs. The strict method requires make, year, model, market, production status and transmission and abstains for unresolved one-sided known fields. It rejects any directly conflicting field. Jev received the same structured fields with one three-way Choice per pair, required a top class probability of at least 0.85 and a winner margin of at least 0.35, and abstained below either threshold. These are trial thresholds. [OpenRouter Decisions](https://openrouter.ai/docs/guides/features/decisions) · [TypeSafe Choice](https://docs.typesafe.ai/primitives/choice.md)

- The 2007 LS7 Corvette EPA row and the 2000 5.4L Mustang EPA row omit grade. The full OEM context identifies the exact variants as Z06 and Cobra R respectively. Strict controls and gated Jev both abstained on those blind excerpts. A usable evidence-driven resolution is to join EPA engine/gearbox combinations to independently documented trim hypotheses and keep the source authority and field scope visible. [EPA Corvette row](https://www.fueleconomy.gov/feg/Find.do?action=sbs&id=23062) · [GM 2007 Corvette media specifications](https://www.corvetteactioncenter.com/specs/c6/2007/2007specs.html) · [EPA Mustang row](https://www.fueleconomy.gov/feg/Find.do?action=sbs&id=15671) · [Ford Mustang history](https://media.ford.com/content/dam/fordmedia/North%20America/US/2013/12/05/Mustang_Milestones.pdf#page=6)
- Jev’s raw Choice selected the unresolved Shinka manual row at 0.72 exact and 0.27 insufficient. The rule abstained. The model also abstained on the genuine Ford GT production row after a 0.59 exact result and on the Mustang GT fastback row after a 0.79 exact result.
- One saved four-request run using `typesafe/jev-1.14` resolved through OpenRouter as `typesafe/jev-1.14-20261014`. Reported usage for that saved run was 18,917 input tokens, 2,147 output tokens, and approximately $0.000795. An initial request batch also reached the provider before the response contract was adjusted to permit the observed pinned revision and was discarded. [OpenRouter Jev guide](https://openrouter.ai/docs/guides/community/jev)

## Reproduce

From the repository root, the first two commands run offline using the Python standard library. Replaying validates the exact reconstructed payload and pinned revision, checks returned typed distributions, and recomputes the metrics. Replacing the fixture directory with a similarly structured file set makes the harness reusable for other shortlisted public rows and catalog profiles.

```sh
python3 scripts/benchmark-vehicle-identity.py
python3 scripts/benchmark-vehicle-identity.py --replay evidence/vehicle-identity/jev-replay.json
python3 scripts/benchmark-vehicle-identity.py --export-requests /tmp/vehicle-identity-blind.json
```

The optional `--live PATH` flag sends the filtered public rows to the pinned OpenRouter Decisions endpoint and saves the typed replay. It expects `OPENROUTER_API_KEY` in the process environment. No network calls occur in offline or replay mode. Provider errors and invalid responses fail the live evaluation. All methods only report identity hypotheses and metrics. The harness does not modify the vehicle data or runtime.

[Fixture input](pairs.json) · [Gold labels](labels.json) · [Typed requests and replies](jev-replay.json) · [Per-pair metrics](metrics.json)
