# U.S. OEM engine and driveline specifications for two EPA controls

The adapter emits four engine scalars for the U.S. MY2003 Mercedes-Benz G500 and three for the U.S. MY2004 Chevrolet Silverado SS AWD, plus a nominal front torque fraction for the Silverado. It agrees with the EPA rated mechanical horsepower before it emits the engine speeds and peak torque. The EPA overlay supplies power in kW. Each emitted scalar has its original unit, value, label, location and URL, plus a digest identifying the supporting PDF or the reviewed factual receipt. [Compiler rows](accepted.json) · [Source manifest](source-manifest.json) · [EPA controls and method](../epa/README.md)

| Native catalog configuration | Peak power speed | Peak torque | Published maximum engine speed |
| --- | ---: | ---: | ---: |
| 2003 Mercedes-Benz G500, U.S. 463.249, 5.0 L | 5,500 rpm at 292 hp | 454 N·m at 2,800 rpm | 6,000 rpm |
| 2004 Chevrolet Silverado SS, U.S. 1500 extended cab AWD, high-output 6.0 L | 5,200 rpm at 345 hp | 515.21 N·m at 4,000 rpm, converted from 380 lb-ft | No value in the cited specification |

The Mercedes manual page contains both the G500 463.249 and the G55 AMG 463.246. The adapter requires the model year, U.S. market, printed page, model, vehicle type, engine and cubic-inch displacement for the G500 column. It also checks the manufacturer’s VIN table for the matching W463 G500 and its stock 292 hp rating. The manual labels 6,000 rpm as maximum engine speed. The overlay uses it as a runtime redline proxy. The source supplies no fuel-cut threshold or hysteresis. The same manual prints 454 N·m and 336 lb-ft, which converts to about 455.55 N·m. The overlay uses the direct SI figure. The public manual mirror is browser-readable, while direct scripted retrieval returned HTTP 403. The pinned factual receipt captures only the row identities, labels and values used here. Its checksum verifies the receipt. [Mercedes-Benz USA operator’s manual, printed p. 312](https://www.manualowl.com/am/Mercedes/2003-G-Class/Manual/1388?page=312) · [Mercedes-Benz USA VIN table, PDF p. 7](https://static.nhtsa.gov/nhtsa/downloads/MfrMail/01-022-N11B-9315.pdf#page=7)

The Chevrolet specification sheet names the high-output 6000 V8 as standard for Silverado SS and lists the Silverado SS AWD separately. The manufacturer’s scanned historical archive independently identifies the 1500 extended cab, high-output rating, automatic transmission and AWD stock application. The adapter reads the specification-sheet PDF’s embedded text. The adapter reads scanned application details with OCR. It extracts field values from the specification sheet because it explicitly pairs the values with engine speed. The unit conversion uses 0.3048 metres per foot and 4.4482216152605 newtons per pound-force. The decimals in the machine-readable result preserve the conversion and do not add precision to the OEM figure. [Chevrolet specification sheet, PDF p. 2](https://xr793.com/wp-content/uploads/2021/11/2004-Chevrolet-Silverado-Spec-Sheet.pdf#page=2) · [Chevrolet heritage archive, PDF p. 17](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/2004-Chevrolet-Silverado.pdf#page=17)

The kit identifies full-time viscous-coupled AWD on the exact Silverado SS application. Its RPO table identifies NP3 as the AWD transfer-case option, distinct from two-speed NP8. The NVG 149-NP3 service section gives 38% front and 62% rear as the normal planetary differential split. The compiler receives 0.38 as a nominal front torque fraction. The service description names slip-sensitive shear and extreme hump modes, without the response curves or transitions needed to model them. [AWD application, PDF p. 17](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/2004-Chevrolet-Silverado.pdf#page=17) · [RPO table, PDF p. 67](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/2004-Chevrolet-Silverado.pdf#page=67) · [NVG 149-NP3, PDF p. 93](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/2004-Chevrolet-Silverado.pdf#page=93)

## Runtime implications

The original game profiles supplied reported power of 671.130 kW and 745.700 kW. The mechanical-horsepower overlays reduce them to 217.744 kW and 257.266 kW. Treating 292 and 345 as metric PS would yield 214.766 and 253.747 kW. Before the OEM engine additions, the solver's default for a missing peak torque was 1.12 times the torque at rated power, at a speed of 72% of rated-power rpm. Applying only EPA power would reduce that estimate from 1,305.07 to 423.42 N·m at 3,960 rpm for the G500, and from 1,351.77 to 466.36 N·m at 4,248 rpm for the Silverado. The Silverado would also keep its donor rated-power speed of 5,900 rpm. The OEM fields anchor the estimated curve at the published power and torque points. Engine output between those points, shift control, gear-dependent losses and actual fuel-cut behavior remain unmeasured here. [EPA power conversion and source rows](../epa/README.md#engine-power-and-driven-axle) · [Running-gear parameters](../../../crates/frankenrace-sim/src/vehicle.rs) · [Torque model](../../../crates/frankenrace-sim/src/dynamics.rs)

The flat-road full-throttle benchmark at 120 Hz changed as follows across the following configurations. Each build uses the EPA road-load curve and zero rollout. The G500’s preliminary manufacturer claim is 10.2 s with unspecified timing and test conditions. The OEM engine fields move both simulated times by about a quarter second and leave the G500 1.84 s quicker than that claim. [Benchmark protocol](../../vehicle-benchmark-references.md) · [Mercedes-Benz USA training handout, USA Models table](https://www.scribd.com/document/18233692/217-HO-01-Intro-ICC-OP-TF-2-17-03)

| 0–60 mph | Original game power | EPA power with estimated engine fields | EPA power and OEM engine fields | With sourced nominal axle split |
| --- | ---: | ---: | ---: | ---: |
| G500 | 5.498 s | 8.618 s | 8.365 s | Unresolved |
| Silverado SS AWD | 5.355 s | 6.309 s | 6.035 s | 5.523 s |

## Reproduce

Run from the repository root with Python 3.11 or later, curl, Poppler and Tesseract. The pinned PDFs restore into the supplied scratch directory and remain outside the evidence folder.

```sh
oem_engine_scratch=$(mktemp -d)
python3 tools/vehicle_specs/oem_engine/adapter.py "$oem_engine_scratch" \
  --restore > "$oem_engine_scratch/accepted.json"
diff -u evidence/vehicle-sources/oem-engine/accepted.json "$oem_engine_scratch/accepted.json"
python3 -m unittest discover -s tools/vehicle_specs/oem_engine -p 'test_*.py'
```

The adapter reinspects the two approved EPA controls, the reviewed Mercedes receipt, the Mercedes VIN table, the Chevrolet specification page and three scanned Chevrolet archive pages. A mismatched source digest, application, drive mode or unit fails the run. The adapter selects only the two reviewed controls.
