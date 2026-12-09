# 2005 Scion tC production and independent road-test comparison

The Midnight Club 3 catalog identifies the 2005 Scion tC. Its original handling record specifies five forward gears and the donor drivetrain identifies front drive. Toyota's US model-year 2005 naturally aspirated tC was available with an E350 five-speed manual or a four-speed automatic. This gearbox inference selects the 5MT profile, while Toyota's production records supply the retained physical inputs. The independent NHTSA contractor's five-speed 2005 car is a separate specimen used for the full-load neutral brake test. [Production input receipt](scion-2005-tc.json) · [Contractor brake replay](fmvss-135-cold-stops.md)

Car and Driver's August 1, 2004 road test identifies its car as a US **2005 Scion tC** with the 2.4 L naturally aspirated 2AZ-FE at 160 hp, five-speed manual, approximately 4.24 final drive and Bridgestone Potenza RE92 215/45R17 tires. The article does not publish a VIN. Its 3,016 lb number is test-car **curb weight**, compared with Toyota's 2,905 lb manual curb specification. The article identifies dealer audio and lighting accessories on the test car but gives no occupied mass or amount attributable to each accessory. These values remain benchmark data and do not set the production mass or tune its dynamics. [Original C/D road test](https://www.caranddriver.com/reviews/a15132327/scion-tc-road-test/) · [Toyota tC training manual](https://www.scribd.com/document/400357173/2005tC-tech-pdf)

| Measurement | Car and Driver | Simulator | Simulator minus test |
| --- | ---: | ---: | ---: |
| 0–60 mph | 7.4 s | 7.747 s | +0.347 s |
| 0–100 mph | 20.9 s | 20.203 s | −0.697 s |
| Quarter-mile elapsed | 15.7 s | 16.028 s | +0.328 s |
| Quarter-mile reported trap speed | 88 mph | 89.061 mph | +1.061 mph |
| 70–0 mph | 179 ft | 158.912 ft | −20.088 ft |
| 300-ft skidpad | 0.81 g | 0.9549 g | +0.1449 g |

The simulator starts at rest with zero rollout. The article gives standing-start results, but the test's launch sequence, timing trigger, rollout, trap speed window and conditions are unspecified. The trap comparison uses the simulator's final 66 ft and is conditional on the unknown source window. The separately reported 5–60 mph street start has no matching benchmark metric. The 300-ft skidpad and 70–0 mph approaches are preserved as published. [Original C/D test panel](https://www.caranddriver.com/reviews/a15132327/scion-tc-road-test/) · [Benchmark reference](../../crates/frankenrace-sim/examples/support/vehicle_test_references.rs)

Consumer Guide's 2005 four-speed automatic ran 0–60 mph in 8.4 s and represents a different gearbox. Toyota's 2006 model-year specifications and the separate modified TRD supercharger test provide year and engine-package exclusions. The enrolled test uses the 2005 naturally aspirated manual configuration. MotorWeek independently confirms the US MY2005 160 hp five-speed configuration, reporting 7.6 s to 60 mph and a 15.9 s quarter at 87 mph. The enrolled six measurements all come from the single Car and Driver test. [Consumer Guide 4AT test](https://consumerguide.com/used/2005-10-scion-tc/) · [Toyota MY2006 brochure](https://xr793.com/wp-content/uploads/2022/01/2006-Scion-tC.pdf#page=15) · [Turbo Magazine aftermarket comparison](https://www.motortrend.com/news/0605-turp-scion-tc-supercharge-or-turbo) · [MotorWeek program 2347](https://motorweek.org/road_tests/2005_scion_tc_program_2347/)

```sh
cargo run --release -p frankenrace-sim --example vehicle_test -- \
  --car midnight-club-3-remix/mc3_vp_d_scion_tc_05
```

## Reproduce the factory measurements

The Scion owner's manual lists 4,420 mm length, 1,755 mm body width, 2,700 mm wheelbase and 1,505 mm front and rear track. The product training table lists 2,905 lb curb for the manual, 2,970 lb for the automatic, and one 61% front / 39% rear weight distribution. The training material and sales brochure give 160 hp at 5,700 rpm and 163 lb-ft at 4,000 rpm. The E350 manual gearbox uses 3.538, 2.045, 1.333, 0.972 and 0.775 forward, 3.583 reverse and a 4.235 final drive. These source values determine the simulated stock profile. The 1,315 kg unloaded reading for the separate NHTSA test specimen provides an independent check on the 1,317.69 kg catalog curb mass. [Toyota owner manual, specifications](https://assets.sia.toyota.com/publications/en/om-s/OM21014U/pdf/OM21014U.pdf#page=242) · [Scion MY2005 sales brochure](https://xr793.com/wp-content/uploads/2022/01/2005-Scion-tC.pdf#page=10) · [University of Toyota product introduction, pp. 6, 13, 16–17](https://www.scribd.com/document/400357173/2005tC-tech-pdf) · [NHTSA scale sheet](https://archive.org/download/SafetyComplianceTestingForFmvss1352005ScionTc/4627.pdf#page=9)

The replay extracts the model-year fields and checks the separate automatic table. It compares the source hashes and 16 selected fields against the retained receipt and authored profile. The mass and gearing comparisons carry the dependence on the original game's five forward gears.

```sh
python3 tools/vehicle_specs/toyota/scion.py /tmp/frankenrace-scion-source --check
```
