# Fixed-gear 80–120 km/h recovery

The benchmark starts at **70 km/h with full throttle in the published starting gear**. It interpolates the 80 and 120 km/h crossings and reports the difference. It holds the selected gear until the engine-speed limit permits an upshift. The existing engine, gearset reductions, clutch torque interruption, tire forces and road load still determine acceleration. The trace starts at the throttle command before the 80 km/h gate and includes time, speed, gear, engine RPM and wheel-implied input RPM. The test uses the same flat, dry surface as the other benchmark. [km77 original protocol](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/mediciones-propias), [km77 primary source and scope](README.md).

The publisher's recovery procedure can require a shift if the starting gear reaches its engine limit. In the two BMW control cars, gears four through six reach 120 km/h without an upshift. Strict hold therefore gives the same times for these six observations. Starting in second gear exposes the difference: strict hold never reaches 120 km/h, while the limit-only path uses the original torque-cut interval and finishes after shifting into third. The automatic comparison below starts in the same requested gear at 70 km/h and keeps the normal kickdown and shift logic. It is a control for recovery and is distinct from the benchmark's fastest unrestricted rolling test.

| Car and starting gear | km77 recovery | Automatic at catalog mass | Limit-only at catalog mass | Limit-only at BMW EU reference mass |
| --- | ---: | ---: | ---: | ---: |
| 120d fourth | 6.90 s | 6.385 s | 6.385 s | 6.771 s |
| 120d fifth | 9.00 s | 6.385 s | 8.438 s | 8.958 s |
| 120d sixth | 13.20 s | 6.385 s | 11.967 s | 12.734 s |
| 120i fourth | 10.70 s | 5.692 s | 7.922 s | 8.439 s |
| 120i fifth | 14.00 s | 5.692 s | 11.902 s | 12.713 s |
| 120i sixth | 18.50 s | 5.692 s | 17.039 s | 18.266 s |

Catalog operating masses are **1,340 kg for the 120d** and **1,260 kg for the 120i**. The last column uses the corresponding BMW EU reference values of 1,415 and 1,335 kg. This is a documented 75 kg sensitivity case. The period km77 tables do not establish the actual test mass, so the default benchmark retains the catalog load. Conditional EU load still leaves the 120i fourth gear 2.261 s faster than km77. The result preserves that error instead of tuning the vehicle to the test. [BMW technical specifications for both grades](https://www.press.bmwgroup.com/japan/article/attachment/T0015362JA/31726), [120d original measurements](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120d/mediciones-propias/detalle), [120i original measurements](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120i/mediciones-propias/detalle).

In the fixed-gear experiment, varying warmup speed through 60, 70 and 75 km/h and evaluation cadence through 60, 120 and 240 Hz varied the six EU reference-mass recovery times by less than 0.002 ms. The internal chassis still substeps at up to 240 Hz. The normal shift policy matched 180 automatic runs exactly against the pre-change implementation over both loads, both cars, all five starting gears, and all warmup and cadence combinations.

## Reproduce the benchmark

```sh
cargo run --release -p frankenrace-sim --example vehicle_test -- \
  --car gran-turismo-4/gt4_bmw_0006 \
  --car gran-turismo-4/gt4_bmw_0002 \
  --trace-csv /tmp/km77-recovery.csv
cargo run --release -p frankenrace-sim --example vehicle_test -- \
  --car gran-turismo-4/gt4_bmw_0006 --test-mass-kg 1415
cargo run --release -p frankenrace-sim --example vehicle_test -- \
  --car gran-turismo-4/gt4_bmw_0002 --test-mass-kg 1335
```
