# Wheelbase-based yaw inertia study

Using independently documented overall body dimensions for both models, the wheelbase estimate reduced the median absolute yaw inertia error from **15.59% to 4.86%** on 36 historical production passenger-car configurations in a model-family-blocked comparison. The method is promising for historically similar sedans. The current roster has no qualified production enrollment under the joint year, body, drivetrain, load and platform evidence reviewed here.

## Sources and units

The NHTSA light-vehicle inertia report supplies whole-vehicle yaw inertia in kg·m², loaded test weight in newtons, and wheelbase, track and roof height in metres. The study divides weight by standard gravity, 9.80665 m/s², to obtain the corresponding test mass. It preserves each configuration rather than combining curb mass with driver-only or ballast-loaded inertia. The paper also presents normalized yaw inertia as a multiple of `m × (wheelbase/2)²`. The coefficient used here is instead relative to `m × wheelbase²`. For example `k = 0.2591` here is about `1.0364` under NHTSA's normalization. NHTSA reports instrument uncertainties of about 3% for yaw inertia on its IPMD Version 5 and 1% on the VIMF. [NHTSA measurements and instrument uncertainties](https://static.nhtsa.gov/nhtsa/downloads/NRD/Research/pre-2026/sae1999-01-1336.pdf)

The 2026.1 Transport Canada Canadian Vehicle Specifications archive provides independent body geometry. The historical annual `SPyyyy.TXT` records store overall length and width in centimetres. Width excludes exterior mirrors. Some full-size pickup length measurements exclude the rear bumper, so the passenger-car comparison is the primary result. The source dataset was downloaded from CARSP. Only the resulting aggregate comparisons and minimal test references are reproduced here. The Open Government Portal's open-licence listing covers its downloadable series beginning in 2011. This study makes no licence claim for redistributing the historical software archive. [CARSP download and attribution](https://carsp.ca/en/news-and-resources/safety-sources/canadian-vehicle-specifications/) · [Transport Canada data and measurement guide](https://open.canada.ca/data/en/dataset/913f8940-036a-45f2-a5f2-19bde76c1252?res_page=1)

## Eligibility and calculation

The original measurement tables join on nine repeated identity and setup columns. Of 495 listed configurations, 421 have positive yaw inertia, weight, wheelbase, track and roof fields. The main fitting cohort consists of 85 full-fuel passenger-car configurations in 56 make/nameplate families. It allows zero or one occupant, zero ballast and no configuration comment. Trucks, vans, multipurpose vehicles and specially loaded cases are outside that primary cohort. A secondary standard-load cohort contains 228 light-vehicle configurations. Every participating test’s loaded mass is paired with its measured yaw inertia.

The rectangle uses `I_z = m × (overall_length² + overall_width²) / 12`. The alternative uses `I_z = k × m × wheelbase²`. Its fit is the median of each training family's median observed coefficient. Five deterministic folds hold whole normalized make/nameplate families together, including multiple years, trims and load states of that family. A separate analysis leaves out each whole make. The forward-time result tests model years 1991–98 after removing every later-test family from the pre-1991 training set. A duplicate cross-brand platform can still span make/nameplate groups. The predictive test does not claim platform-level independence for every source vehicle.

The paired rectangle test requires a CVS model-year and normalized make match, an identical normalized full NHTSA model string or complete model-token prefix, and agreement within 25 mm in wheelbase. Every available CVS track must be within 40 mm. Roof height must be within 40 mm when a track is available or 25 mm when both tracks are absent. Every surviving candidate must agree on measured overall length and width. The study uses neither game meshes nor assumed body dimensions as baseline inputs. Of 85 primary configurations, 36 passed, 20 had no compatible name, 14 failed geometry and 15 retained conflicting dimensions. The load and inertia still belong to the original NHTSA configuration. A compatible Canadian dimensions record provides an independent geometry comparison and cannot prove the exact US trim or loaded build. No per-asset inertia is imported.

## Held-out results

All percentage values are absolute errors against measured yaw inertia. Source-study percentiles use linear interpolation. Later paired holdout has eight families. The largest rectangle relative error in the 36 paired configurations was **31.45%** on 1998 Chevrolet Lumina test 466. The largest wheelbase relative error was **15.82%** on 1998 Dodge Neon test 496. Largest absolute errors are given separately because the worst absolute and relative errors need not be the same vehicle.

| Held-out test | Model | Rows | P05 | P50 | P90 | P95 | Worst | P50 / P95 / worst absolute (kg·m²) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Same paired rows, five family folds | Rectangle | 36 | 3.50% | 15.59% | 20.23% | 23.36% | 31.45% | 362 / 876 / 1,161 |
| Same paired rows, five family folds | Wheelbase | 36 | 0.35% | 4.86% | 13.09% | 14.73% | 15.82% | 100 / 334 / 392 |
| Same paired rows, whole make held out | Rectangle | 36 | 3.50% | 15.59% | 20.23% | 23.36% | 31.45% | 362 / 876 / 1,161 |
| Same paired rows, whole make held out | Wheelbase | 36 | 0.30% | 3.92% | 11.82% | 13.38% | 15.82% | 99 / 315 / 359 |
| 1991–98, earlier sample purged of test families | Rectangle | 8 | 7.72% | 18.08% | 24.30% | 27.87% | 31.45% | 393 / 800 / 928 |
| 1991–98, earlier sample purged of test families | Wheelbase | 8 | 1.28% | 9.60% | 15.71% | 17.16% | 18.61% | 201 / 318 / 362 |

The five fold coefficients range from 0.25634 to 0.26252. The earlier-era training gives 0.26568. Pooling all 85 standard passenger configurations gives `k = 0.2591069`, with observed P05–P95 `0.2274–0.2938`. On all 85 configurations, the grouped wheelbase model alone has P50 4.85%, P95 15.60% and maximum 17.22%. There is no rectangle comparison for configurations without compatible independently documented geometry. Allen et al. fitted a log-regression using NHTSA data, wheelbase, track, roof height and weight. Its reported fit reused the same historical measurements and supplies no independent held-out baseline. [Published dimensional regression, Table 4](https://www.jurispro.com/files/articles/RWadeAllen.pdf#page=7)

## Candidate assessment

No literal year, make and model candidate linked a roster asset to a measured configuration. The credible near-domain candidate was the **1996 Chevrolet Impala SS WX3** road sedan, represented by the civilian MC3 and MCLA IDs. GM documents 1,896 kg curb mass, 2.945 m wheelbase, 5.439 m overall length, 1.968 m body width and the M30/4L60E four-speed automatic. The police, custom and fictional variants remain outside the comparison. [GM’s vehicle information kit](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1996-Chevrolet-Impala.pdf#page=39) · [Existing exact published profiles](../../../assets/vehicle_specs.json)

- `midnight-club-3-remix/mc3_vp_impalass_96`
- `midnight-club-los-angeles/mcla_vp_chv_impala_96`

The rear-drive four-door sedan subset contains 13 configurations across nine families. It covers 1976–91, approximately 1,297–2,300 kg loaded and 2.644–3.216 m wheelbase. Across the 11 paired controls in eight families the wheelbase model's leave-family-out P05/P50/P90/worst was 0.47/5.67/13.04/14.41% versus 13.86/15.42/21.10/29.70% for the rectangle. The two later rear-drive sedan controls are both 1991 Volvos at about 1,469–1,501 kg loaded. Their chronological median/worst is 5.44/8.22% for wheelbase and 17.70/21.10% for the rectangle. Impala curb mass already exceeds the heavier Volvo's loaded test mass by 26.4%. The loading states are materially different even before any driver or cargo is added to the Impala.

The original table has the older 1983 Caprice sedan V105 and 1984 Caprice Classic wagon V387, with no 1991–96 revised-generation B-body Caprice or Impala, Roadmaster or comparable same-generation sedan. Caprice V105 was tested with no occupants and full fuel, at approximately 1,549 kg. Its family-blocked wheelbase relative error is −9.12%, compared with +15.08% for the matched rectangle. The 1984 wagon weighs approximately 1,979 kg as tested with one occupant. Its family-blocked wheelbase error is −13.71%, with no eligible rectangle geometry join. Only the wagon covers an Impala-like mass. The body, year and load conditions fail to overlap jointly, so both 1996 Impala IDs are withheld. Applying the global coefficient to published Impala curb mass would yield approximately 4,261 kg·m² versus 5,286 kg·m² with the rectangle. The study does not establish the Impala's measured inertia. The paired rear-drive two-door support has only two families, which also precludes enrolling the otherwise well-documented historical road coupes.

## Stanford forward replay

The 1963 Corvette Grand Sport race chassis predates the main historical cohort and is outside the production road-car model's applicability. The roster enrolment rule leaves the Stanford fixture on its existing 1,910 kg·m² rectangle estimate. An isolated forced sensitivity runs the same recorded inputs and frozen tire settings, changing only chassis yaw inertia to about 1,629 kg·m². No contact, tire or road parameters were fit during this comparison. Both windows have 200 scored samples and end unchanged in third gear. [Existing Stanford replay fixtures and methodology](../../stanford-replay.md)

| Window and tires | Rectangle yaw RMSE (°/s) | Wheelbase yaw RMSE (°/s) | Rectangle heading RMSE (°) | Wheelbase heading RMSE (°) | Rectangle / wheelbase endpoint error (m) |
| --- | ---: | ---: | ---: | ---: | ---: |
| First pass, default tires | 2.944 | 2.851 | 0.874 | 0.893 | 4.035 / 4.062 |
| Held-out pass, default tires | 5.694 | 5.801 | 1.180 | 1.313 | 4.463 / 4.488 |
| First pass, existing empirical tires | 2.915 | 3.040 | 0.647 | 0.494 | 2.076 / 2.148 |
| Held-out pass, existing empirical tires | 5.029 | 4.873 | 3.181 | 3.126 | 2.407 / 2.400 |

The mixed response cannot validate a production-road-car inertia formula. The [fleet benchmark](benchmark.json) and [separate Stanford sensitivity scores](stanford-sensitivity.json) preserve the calculated results. A future vehicle-specific check could use a documented revised-generation B-body measurement with comparable body and operating mass. The wheelbase coefficient would still be an estimate unless the target car itself were measured.

## Reproduce offline

Download the pinned NHTSA PDF and CARSP 2026.1 archive from the linked sources. The [benchmark script](../../../tools/vehicle_specs/yaw_inertia/benchmark.py) checks both digests, converts the PDF with Poppler `pdftotext`, reads the historical CVS entries without running the bundled software and emits aggregate JSON. The raw source files are excluded from the published artifacts.

```sh
python3 tools/vehicle_specs/yaw_inertia/benchmark.py \
  --nhtsa-pdf /path/to/sae1999-01-1336.pdf \
  --cvs-zip /path/to/cvs20261.zip \
  --output /tmp/frankenrace-yaw-benchmark.json
cmp /tmp/frankenrace-yaw-benchmark.json evidence/vehicle-sources/yaw-inertia/benchmark.json
```

To replay the forced Stanford sensitivity, use a disposable workspace copy and set the chassis yaw inertia expression in `dynamics.rs` to `0.2591068990280462 * mass * spec.wheelbase_m.powi(2)`. Run both commands shown in the [Stanford replay instructions](../../stanford-replay.md) for each tire mode before and after the edit. Keep the production solver on its current rectangle method for the Grand Sport.
