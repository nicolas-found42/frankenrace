# Road & Track's April 2000 Mustang Cobra R test

The original Road Test panel identifies a stock U.S. 2000 SVT Mustang
Cobra R with the 385 hp 5.4 L V8, six-speed manual, 3.55 final drive,
and BFGoodrich g-Force T/A 265/40ZR18 tires. The following page separately
describes an endurance-prepared car with a roll cage, differential cooler,
and competition pads. It repeats the stock car's 123-ft stop from 60 mph.
The measured endpoints apply to `gran-turismo-4/gt4_ford0008` and
`ford-racing-2/cobra`. [Original Road Test panel](https://bringatrailer.com/wp-content/uploads/2020/10/16019223032498ef18cadCobra-R-04012000-73-scaled.jpg) ·
[Following article page](https://bringatrailer.com/wp-content/uploads/2020/10/1601922318368a2Cobra-R-04012000-74-scaled.jpg)

| Endpoint | Road & Track | GT4 catalog | GT4 test mass | FR2 catalog | FR2 test mass |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0–30 mph | 2.0 s | 2.725 s | 2.773 s | 2.479 s | 2.532 s |
| 0–60 mph | 4.8 s | 5.682 s | 5.726 s | 5.147 s | 5.219 s |
| 0–100 mph | 10.9 s | 11.234 s | 11.551 s | 10.787 s | 11.170 s |
| Quarter-mile elapsed | 13.2 s | 13.765 s | 13.884 s | 13.410 s | 13.561 s |
| 60–0 mph | 123 ft | 117.461 ft | 117.522 ft | 117.384 ft | 117.449 ft |
| 200-ft skidpad | 0.99 g | 0.9654 g | 0.9654 g | 0.9649 g | 0.9650 g |

The panel lists 3610 lb curb and 3790 lb test weight (1719.115 kg).
The table uses 120 Hz simulations. The catalog runs use 1623.861 kg for both
cars. The test-mass runs operate at 1719.115 kg, an increase of 95.254 kg
over both catalog runs. The printed distribution with driver is 57/44
front/rear and sums to 101%. The mass-only comparison retains each catalog
front fraction, 0.57 in GT4 and 0.52 in Ford Racing 2. The panel
records 73 °F, 9% relative humidity, 1010 ft elevation and calm wind.
The period rollout is unspecified. The simulator uses zero rollout for
these comparisons.

Two federal tests of the same six-speed 5.4 L Mustang specimen report
29 engine RPM per mph. Ford's 0.62 sixth gear and 3.55 final drive
convert that to a 0.3240 m effective rolling radius. The Road & Track
panel gives 1,800 RPM at 60 mph, or 0.3132 m if taken literally.
Its rounded first-through-fourth gear speeds imply 0.3185–0.3205 m.
Ford specifies a 265/40ZR18 tire with a nominal unloaded radius of
0.3346 m. These are distinct quantities. The EPA specimen's tire
fitment, wheel load and inflation are undocumented, so the two cars
retain their existing rolling-radius estimates. [EPA model-year 2000 test records, tests 1028983 and 1029214](https://www.epa.gov/sites/default/files/2016-07/00tstcar.csv) · [Ford SVT powertrain table](https://www.terminator-cobra.com/2000%20SVT%20Mustang%20Cobra%20R%20Powertrain.pdf#page=1) · [Ford SVT tire fitment](https://www.terminator-cobra.com/2000%20SVT%20Mustang%20Cobra%20R%20Overview.pdf#page=2)

The skidpad row explicitly specifies 200 ft, independently of Car and
Driver's 300-ft panel. Both reports are retained on their applicable
metrics. Road & Track's quarter-mile speed of 109.1 mph has no sampling
window or location definition in the panel. Its 170 mph top speed is
an estimate. Neither speed enters the comparison. The original scan
filenames end in 73 and 74. The unnumbered test panel sits between
printed pages 68 and 70, and the continuation is numbered 70.
Their capture SHA-256 digests are
`550c5b46f2d5b0830ec82250dd336d82d851b54a0e7aaaad37a8678b21a475ad`
and `042a93677dbcd9a69e6604068b44cb92711d733831ca0e56a68af858228ce56c`.
[Car and Driver's separate comparison](https://www.caranddriver.com/reviews/comparison-test/a60703249/2001-chevrolet-corvette-zo6-vs-dodge-viper-gts-acr-vs-ford-svt-mustang-cobra-r-archive-test/)

Run the same comparisons through the release benchmark at both timesteps.

```sh
cargo run --release -p frankenrace-sim --example vehicle_test -- \
  --car gran-turismo-4/gt4_ford0008 --car ford-racing-2/cobra --dt 0.008333333333333333
cargo run --release -p frankenrace-sim --example vehicle_test -- \
  --car gran-turismo-4/gt4_ford0008 --car ford-racing-2/cobra --dt 0.004166666666666667
```

The 120-to-240 Hz changes were below 0.000001 s in launch metrics,
0.000257 ft for braking, and 0.000000001 g on the skidpad.

The test-load checker reads both cases from
[the source manifest](../../tools/vehicle_specs/road_tests/test_loads.json)
and checks the original reference, units, total mass and retained axle
fractions at 120 and 240 Hz.

```sh
python3 tools/vehicle_specs/road_tests/check_test_loads.py /path/to/release/examples/vehicle_test
```
