# Road tests with a documented total load

Two original Road & Track reports supply a non-estimated publisher test-weight figure for eight enrolled endpoints. A third report gives an explicitly estimated Corvette total. These are per-test benchmark inputs. The publisher does not document the loaded weigh-in method or a fuel and equipment breakdown for either reported total.

| Road & Track test | Enrolled comparison | Separate article curb | Article test total | Catalog operating mass | Total minus catalog |
| --- | --- | ---: | ---: | ---: | ---: |
| 2003 Dodge Viper SRT-10, 8.3 L, six-speed manual | 100–0 mph | 3,410 lb | 3,600 lb / 1,632.933 kg | 1,545.843 kg | +87.090 kg |
| 2004 Cadillac XLR, 4.6 L, five-speed automatic | Seven measured endpoints | 3,660 lb | 3,840 lb / 1,741.795 kg | 1,654.000 kg | +87.795 kg |
| 1996 Chevrolet Corvette Grand Sport, LT4 six-speed, Z51 | Seven endpoints, estimated sensitivity | Est. 3,350 lb | Est. 3,530 lb / 1,601.181 kg | 1,460.000 kg | +141.181 kg |

- The Viper measurement is the deceleration segment of the 0–100–0 mph exercise. The above-100-mph transition has its own timing. The same article's eight curb-to-test increases are either 180 or 190 lb. The stated total belongs to that test panel. No axle split accompanies it. [Original R&T comparison, PDF p. 4](https://www.derekspratt.com/PDFs/Automotive/Other/Road%20%26%20Track%20-%200-100-0%20Comparo%20-%20August%202003.pdf#page=4)
- The XLR page gives 48% front in its with-driver axle distribution. It reports heavy wind, 69°F, 47% humidity, 150 ft elevation and Michelin Pilot HX MXM4 ZP run-flats. The test notes report the quickest launches at 2,500 rpm with brake torque. The launch trigger, rollout and quarter-mile trap window are unspecified. Cadillac's 1,654 kg factory curb spec is a separate quantity. The EPA record's 4,000 lb dynamometer inertia setting describes another test. The XLR sensitivity therefore tests both the published total alone and the total with the published front fraction. [Original R&T data, printed p. 73](https://www.xlr-net.com/specs/2004/RT_2004-Cadillac-XLR_data.pdf#page=1) · [Cadillac factory data, PDF p. 7](https://www.xlr-net.com/specs/2004/04_Cadillac_XLR.pdf#page=7)
- The C4 table labels its curb, test weight, and 50/50 driver-included axle split as estimates. This Grand Sport had the Z51 suspension and Goodyear tires. The test panel records 75°F, calm wind and 990 ft elevation. Its launch trigger and speed-trap window are unspecified. The optional program varies only total mass for this case. [Original R&T road test, General Data and Test Conditions](https://www.roadandtrack.com/new-cars/reviews/a9823/1996-chevrolet-corvette-grand-sport/)

The original enrollment audit found 171 published observations and 188 asset comparisons across 45 source/configuration groups. Three observations in that snapshot had the reported totals above, seven used the C4 estimate, and 161 had no verified as-run weight. The full XLR panel adds five measured observations to the same source/configuration group. This includes test-car curb readings, OEM claims, and market-specific weight conventions. Source review retrieved 44 original links directly. The indexed text of the original XLR print-page facsimile supplied the accessible provenance for its numbers. The indexed 7.7-second intermediate row repeats the 1,320 ft label used for the explicitly identified quarter mile. Its original distance remains unresolved. The 155 mph electronic setting and estimated gear-speed entries are outside the independent load comparisons. The intermediate speed and distance splits, 80–0 mph stop and slalom have no matching benchmark metric. Some archives give the performance panel in an image or omit setup metadata. The count records the available qualified evidence. Car and Driver's current full-fuel curb-scale preparation does not establish period loaded weights. [Car and Driver test method](https://www.caranddriver.com/features/a32018270/how-we-test-cars/) · [Fleet enrollment](../vehicle-performance-validation.json)

## Results

The solver applies each absolute total and optionally changes the front axle fraction. It keeps the model's CG height, tire inputs, driveline state logic and fixed coastdown coefficients. Braking starts from the solver's acceleration-state crossing at the named speed and ends at an interpolated 0.1 m/s. The Viper exercise's transition, test temperatures, wind and equipment are unmodeled. The 200-ft skidpad reports average lateral acceleration on a qualifying controller-driven orbit within 2% of the target speed and radius. The publisher's exact pad path, approach and surface are unspecified. Neither test reconstructs occupant placement or corner weights.

| Road & Track endpoint | Published | Catalog | Article mass only | Article mass and reported front fraction |
| --- | ---: | ---: | ---: | ---: |
| Viper 100–0 mph (ft) | 290 | 308.271 | 308.693 | — |
| XLR 0–30 mph (s) | 2.1 | 2.905 | 3.022 | 2.991 |
| XLR 0–60 mph (s) | 5.6 | 5.894 | 6.078 | 5.953 |
| XLR 0–100 mph (s) | 13.3 | 12.351 | 12.863 | 12.739 |
| XLR quarter-mile elapsed (s) | 14.0 | 14.236 | 14.449 | 14.366 |
| XLR published quarter-mile trap (mph) | 102.6 | 105.335 | 104.253 | 104.375 |
| XLR 60–0 mph (ft) | 122 | 117.305 | 117.444 | 117.444 |
| XLR 200-ft skidpad (g) | 0.88 | 0.96515 | 0.96543 | 0.96480 |
| C4 0–30 mph (s), estimated | 2.2 | 2.712 | 2.906 | — |
| C4 0–60 mph (s), estimated | 5.2 | 5.419 | 5.697 | — |
| C4 0–100 mph (s), estimated | 12.4 | 10.809 | 11.603 | — |
| C4 quarter-mile elapsed (s), estimated | 13.7 | 13.625 | 13.988 | — |
| C4 quarter-mile trap (mph), estimated | 105.1 | 111.284 | 108.431 | — |
| C4 60–0 mph (ft), estimated | 121 | 117.361 | 117.467 | — |
| C4 200-ft skidpad (g), estimated | 0.88 | 0.96275 | 0.96323 | — |

These results use the 120 Hz run. The largest differences from 240 Hz are 0.000002 s, 0.0001 mph, 0.0003 ft and less than 0.000001 g across the displayed source cases and variants. The simulation's quarter-mile speed uses the final 66 feet. The XLR and C4 trap averaging distances are unresolved. For the XLR, Car and Driver's separate 0–60 mph, 0–100 mph and quarter-mile elapsed results retain their primary display position. The load runner selects the Road & Track values by exact source. Each endpoint retains its signed difference in the runner output. It scores no alternate scenario in the canonical report.

## Reproduce

```sh
cargo build --release -p frankenrace-sim --example vehicle_test
python3 tools/vehicle_specs/road_tests/check_test_loads.py target/release/examples/vehicle_test
python3 tools/vehicle_specs/road_tests/check_test_loads.py target/release/examples/vehicle_test --include-estimated
```

The script checks the exact article, configuration, value, and unit against the native benchmark's enrolled references before computing residuals at both timesteps. It also checks that the native benchmark used the requested absolute mass and axle fraction. An XLR trace generated with `--test-mass-kg 1741.7947008 --test-front-fraction 0.48` recorded those load inputs across launch, brake and skidpad samples. [Test load manifest](../../tools/vehicle_specs/road_tests/test_loads.json) · [Native runner](../../tools/vehicle_specs/road_tests/check_test_loads.py)

The macOS workflow runs the release benchmark and uploads the scenario results as the `road-test-loads` artifact. Its offline tests cover rejecting an incorrect source, configuration, endpoint, total mass or axle split. New observations from other sources can be enrolled without changing the load manifest. [Desktop CI](../../.github/workflows/desktop.yml) · [Offline tests](../../tools/vehicle_specs/road_tests/test_check_test_loads.py)
