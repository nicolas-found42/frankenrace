# Fixed-gear 80–120 km/h recovery

The benchmark starts at **70 km/h with full throttle and the clutch engaged in the published starting gear**. It interpolates the 80 and 120 km/h crossings and reports the difference. Engine speed follows the wheel-implied input speed between shifts. The selected gear is held until the engine-speed limit permits an upshift with the existing torque interruption. A standing start or a roll below modeled idle in the selected gear is outside this test's operating range. The test uses the same flat, dry surface as the other benchmark. [km77 original protocol](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/mediciones-propias) · [km77 primary source and scope](README.md) · [Engaged dry-clutch model](https://opus.lib.uts.edu.au/bitstream/10453/138391/1/08708169.pdf#page=3)

The table uses the current BMW drag area of **0.6479 m²** and a **120 Hz** evaluation cadence. Each automatic run starts at 70 km/h in the indicated gear with the usual kickdown. Before the 80 km/h gate, the automatic 120d settles in fourth and the automatic 120i in third, so their times repeat across the three starting gears. The limit-only runs hold the indicated gear for the entire timed interval. The production benchmark's unrestricted rolling metric takes its crossings from a full-throttle launch run. [BMW aerodynamic source and sensitivity](bmw-physics.md)

| Car and starting gear | km77 recovery | Automatic at catalog mass | Limit-only at catalog mass | Limit-only at BMW EU reference mass |
| --- | ---: | ---: | ---: | ---: |
| 120d fourth | 6.90 s | 6.289 s | 6.289 s | 6.669 s |
| 120d fifth | 9.00 s | 6.289 s | 8.275 s | 8.785 s |
| 120d sixth | 13.20 s | 6.289 s | 11.691 s | 12.439 s |
| 120i fourth | 10.70 s | 5.611 s | 7.770 s | 8.277 s |
| 120i fifth | 14.00 s | 5.611 s | 11.566 s | 12.352 s |
| 120i sixth | 18.50 s | 5.611 s | 16.352 s | 17.521 s |

Catalog operating masses are **1,340 kg for the 120d** and **1,260 kg for the 120i**. The final column tests the corresponding BMW EU reference values of 1,415 and 1,335 kg, a 75 kg increase. Km77's specimen loads are unknown. The 120i fourth-gear simulation remains **2.423 s faster** than the published road result at BMW's EU reference mass. [BMW 120d technical sheet](https://www.press.bmwgroup.com/japan/article/attachment/T0015362JA/31726#page=2) · [BMW 120i technical sheet](https://www.press.bmwgroup.com/japan/article/attachment/T0015362JA/31726#page=1) · [120d original measurements](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120d/mediciones-propias/detalle) · [120i original measurements](https://www.km77.com/coches/bmw/serie-1/2004/5-puertas/estandar/120i/mediciones-propias/detalle)

At catalog load, only the 120d in sixth changed within the measured interval. It took 11.650 s with the earlier launch-clutch approximation and takes 11.691 s with the clutch engaged. The reference-mass sensitivity changes from 12.396 to 12.439 s. The separate standing-start and normal automatic shift policies continue to use the existing launch-clutch model.

The earlier shift-policy experiment used the previous drag area. In that experiment, a strict second-gear hold ran into the engine limit below 120 km/h, while the limit-only policy shifted to third using the existing torque-cut interval and completed the timed run. The experiment also matched all 180 automatic control runs exactly to the pre-change implementation across the two cars, two loads, five starting gears, three throttle-application speeds and three cadences.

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
