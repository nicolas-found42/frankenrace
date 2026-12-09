# Published vehicle benchmark references

The [benchmark](../crates/frankenrace-sim/examples/vehicle_test.rs) reports the road-test configuration, publisher and issue, protocol, model match, and simulated-minus-published deltas. Its [reference table](../crates/frankenrace-sim/examples/support/vehicle_test_references.rs) is independent of the physical profile inputs.

Use `--all` to run every catalog entry in catalog order. It is mutually exclusive with explicit `--car` selections. An unreached launch or distance target, a braking test whose starting speed could not be reached, and a skidpad with no qualifying lap are represented by null values.

Export a full-catalog sweep with the [CSV summary script](../scripts/summarize-vehicle-sweep.py):

```sh
cargo run --release -p frankenrace-sim --example vehicle_test -- --all --top-speed > /tmp/frankenrace-vehicle-sweep.json
python3 scripts/summarize-vehicle-sweep.py /tmp/frankenrace-vehicle-sweep.json /tmp/frankenrace-vehicle-performance.csv
```

The exporter verifies 1,262 distinct IDs in benchmark and catalog order before opening its destination. Each row contains the vehicle’s catalog name and game, applied physical profile source, integration step, acceleration and braking metrics, quarter-mile elapsed time and both speed fields, 200-ft skidpad lateral g, and the terminal speed and stop reason. A blank numeric cell carries the benchmark’s null result. For example, a timed-out top-speed test leaves the speed blank and preserves `time_limit` as its stop reason.

| Asset benchmark | Original reference | Model match | Simulated / published 0–60 mph | Simulated / published braking |
|---|---|---|---:|---:|
| 2007 Chevrolet Corvette Z06 | [Car and Driver, March 2007](https://www.caranddriver.com/reviews/comparison-test/a15389157/2007-chevrolet-corvette-z06-vs-2007-lotus-exige-s-2007-porsche-911-gt3-comparison-tests/) | Same model year, LS7 Z06 trim and six-speed manual. The tested car weighed 3,180 lb. | 4.652 / 3.60 s (+1.052 s) | 70–0 mph, 158.89 / 153 ft (+5.89 ft) |
| 2003 Dodge Viper SRT-10 | [Car and Driver, November 2002](https://www.caranddriver.com/reviews/a15136532/dodge-viper-srt-10-road-test/) | Same model year, V10 roadster trim and six-speed manual. | 4.842 / 3.90 s (+0.942 s) | 70–0 mph, 159.26 / 153 ft (+6.26 ft) |
| 2006 Dodge Charger SRT8 | [MotorTrend, December 2005](https://www.motortrend.com/reviews/2006-dodge-charger-srt8-vs-2005-pontiac-gto-comparison-review) · [Original issue scan](https://over-drive-magazine.com/wp-content/uploads/2023/03/2005-12-MT-2005-GTO-vs-2006-Charger-Test-1-7.pdf#page=4) | Same model year, 6.1 L SRT8 trim and five-speed automatic. The tested car had Goodyear Eagle F1 Supercar tires. | 5.735 / 5.00 s (+0.735 s) | 60–0 mph, 117.56 / 124 ft (−6.44 ft) |
| Ford Racing 2 Ford GT | [Car and Driver, August 2005](https://www.caranddriver.com/reviews/comparison-test/a15385739/aston-martin-db9-vs-ferrari-f430-ford-gt-lamborghini-gallardo-m-b-sl65-amg-porsche-911-turbo-s-cabriolet-comparison-tests/) | The catalog says 2004. The physical profile represents the 550 hp 2005 production six-speed. The tested car weighed 3,520 lb. The same test also attaches to the two designated 2005 Ford GT donor-game profiles in GT4. | 4.439 / 3.60 s (+0.839 s) | 70–0 mph, 159.10 / 173 ft (−13.90 ft) |
| GT4 Ford GT ’05, both assets | [Car and Driver, August 2005](https://www.caranddriver.com/reviews/comparison-test/a15385739/aston-martin-db9-vs-ferrari-f430-ford-gt-lamborghini-gallardo-m-b-sl65-amg-porsche-911-turbo-s-cabriolet-comparison-tests/) | Same production road-car model and six-speed transmission, using GT4 donor profiles. | 4.297 / 3.60 s (+0.697 s) | 70–0 mph, 158.82 / 173 ft (−14.18 ft) |
| 2004 Aston Martin Vanquish | [Autoweek, July 22, 2002](https://www.autoweek.com/news/a2111261/2002-aston-martin-vanquish-vanquish-your-foes-new-aston-martin-kicks-bum/) | Earlier model-year proxy. The 2002 test used the 454 hp standard Vanquish with a six-speed paddle-actuated manual and documented engine-management intervention during the launch. | 5.853 / 5.06 s (+0.793 s) | 60–0 mph, 117.53 / 115 ft (+2.53 ft) |

## Quarter-mile timing and matching skidpads

| Asset benchmark | Instantaneous exit (mph) | Final 66-ft average (mph) | Published quarter-mile speed (mph) | Matching skidpad, simulated / published |
|---|---:|---:|---:|---|
| 2004 Nissan 350Z Track representative | 106.31 | 105.45 | 100.94 | 200 ft, 0.869 / 0.87 g |
| 2007 Aston Martin V8 Vantage Roadster | 110.74 | 109.81 | — | — |
| 2007 Chevrolet Corvette Z06 | 128.12 | 126.95 | 122 | 300 ft, 0.960 / 0.99 g |
| 2003 Dodge Viper SRT-10 | 124.80 | 123.77 | 121 | 300 ft, 0.960 / 1.00 g |
| 2006 Dodge Charger SRT8 | 112.57 | 111.57 | 106.30 | — |
| Ford Racing 2 Ford GT production representative | 132.49 | 131.45 | 123 | 300 ft, 0.954 / 0.94 g |
| GT4 Ford GT ’05, both assets | 131.21 | 130.07 | 123 | 300 ft, 0.951 / 0.94 g |
| 2004 Aston Martin Vanquish, 2002 proxy | 117.19 | 116.15 | 108.60 | 200 ft, 0.966 / 0.84 g |

**Quarter mile.** The benchmark interpolates the time and instantaneous vehicle speed at the 1,320-ft finish line. It separately calculates the average speed over the final 66 ft by dividing that distance by the elapsed time between interpolated crossings at 1,254 and 1,320 ft. NHRA uses these two timing points and the raceway describes the resulting value as average speed. Period articles in this table publish quarter-mile speed without identifying the speed window. The benchmark attaches their published speed and a conditional delta to the 66-ft output. The instantaneous result is for comparison between simulator protocols. [NHRA timing and scoring](https://media.nhra.com/wp-content/uploads/CWDRS21-MediaGuide.pdf#page=374) · [Sonoma Raceway timing explanation](https://www.sonomaraceway.com/documents/admj_track-materials-nhra-brochure-16.pdf#page=2)

**Lateral roadholding.** The 300-ft runs use a 45.72 m centerline radius in both directions, matching the diameter published by Car and Driver. The driver increases the target speed by 0.25 m/s per trial, restarts from the last qualifying lap, and uses steering, speed, and yaw-rate feedback on the 300-ft circle. A lap qualifies only if radius and speed remain within 2% throughout the full timed revolution after warmup. Each direction’s result uses the last qualifying trial’s interpolated full-lap time and the nominal circumference to derive lateral g. The reported result averages both directions, as Car and Driver does. The existing 200-ft fixture still uses mean simulated body lateral acceleration across one qualifying lap. Neither fixture can control historical temperature, road surface, tires, driver, or intervention settings. Charger lateral acceleration stays unscored because its report does not establish the test diameter. [Car and Driver skidpad method](https://www.caranddriver.com/features/a32018270/how-we-test-cars/) · [MotorTrend test methods](https://www.motortrend.com/news/motor-trend-testing)

**Launch and braking.** The runner uses a flat, dry surface, exact stop entry speeds, full service brake, a 0.1 m/s stop threshold, and zero rollout. Car and Driver describes an earlier 3 mph timing threshold in its transition to a one-foot rollout in 2019, and MotorTrend describes approximately one foot of rollout. The exact start protocol for each period run is unverified. The benchmark reports its own time to travel one foot separately. [Car and Driver rollout history](https://www.caranddriver.com/features/a30085446/acceleration-testing-procedure-change-rollout/) · [MotorTrend testing history](https://www.motortrend.com/features/75-years-of-vehicle-performance-testing-motortrend)

**CSV telemetry.** Seven `model_*` columns expose model-predicted front and rear normal load, wheel-frame longitudinal and lateral force for each axle, and requested drivetrain force in newtons. These channels come from the final chassis substep at each output tick, with an unstepped initial row at time zero. The road-test articles do not supply corresponding measured force trace channels.

The existing [350Z instrumented table](https://www.motortrend.com/reviews/2004-honda-s2000-vs-mazda-rx-8-vs-nissan-350z-compact-sport-coupe-comparison) now also supplies a 100 mph stopping-distance comparison. The 350Z column gives 318 in that row. Its unit is garbled in the online table, and feet are inferred from the companion braking row. The benchmark labels that uncertainty. The [2007 V8 Vantage Roadster brochure](https://xr793.com/wp-content/uploads/2022/01/2007-Aston-Martin-Vantage-Roadster.pdf#page=30) remains a manufacturer-claim comparison for acceleration.

## Flat-road terminal speed

Add `--top-speed` to the [benchmark](../crates/frankenrace-sim/examples/vehicle_test.rs), for example:

```sh
cargo run --release -p frankenrace-sim --example vehicle_test -- --top-speed \
  --car midnight-club-los-angeles/mcla_vp_am_vantage_07
```

The car accelerates at full throttle from rest on a flat, dry, unlimited straight in free air. The normal chassis model integrates each tick with its automatic shift behavior and any configured vehicle governor. The track imposes no speed cap. Two consecutive blocks of approximately 10 s qualify when their combined speed range is at most 1 mph and their mean speeds differ by at most 0.10 mph. The reported top speed averages all ticks in the two blocks. At most 180 s are simulated, rounded down to whole blocks of whole ticks. A timeout retains the last window’s speed and gear ranges, signed change in mean speed, and run peak. Its top-speed metric and comparison delta are null. The JSON reports the modeled governor separately from the measured window. `--trace-csv` includes the `top-speed` scenario at approximately 10 Hz plus block endpoints, with all ticks still contributing to the statistics.

| Asset benchmark, 120 Hz | Simulated mean (mph) | Final range (mph) | Time / gear | Published mph and basis | Delta (mph) |
|---|---:|---:|---:|---|---:|
| 2004 Nissan 350Z Track representative | 153.20 | 153.12–153.26 | 120 s / 6 | — | — |
| 2007 Aston Martin V8 Vantage Roadster | 182.50 | 182.38–182.58 | 150 s / 6 | 175, [Aston Martin 4.3 L roadster brochure claim](https://xr793.com/wp-content/uploads/2022/01/2007-Aston-Martin-Vantage-Roadster.pdf#page=30) | +7.50 |
| 2007 Chevrolet Corvette Z06 | 207.36 | 207.30–207.40 | 110 s / 5 | 198, [Chevrolet test-track result](https://www.corvsport.com/wp-content/uploads/2023/01/2007-Corvette-Sales-Brochures.pdf#page=15) | +9.36 |
| 2003 Dodge Viper SRT-10 | 200.92 | 200.86–200.94 | 100 s / 5 | 190, [Car and Driver estimate](https://www.caranddriver.com/reviews/a15136532/dodge-viper-srt-10-road-test/) | +10.92 |
| 2006 Dodge Charger SRT8 | 185.51 | 185.42–185.57 | 140 s / 5 | — | — |
| Ford Racing 2 Ford GT production representative | 201.84 | 201.78–201.88 | 110 s / 4 | 205, [Ford’s 2005-model Nardò test](https://www.theautochannel.com/news/2004/06/08/198949.html) | −3.16 |
| GT4 Ford GT ’05, both assets | 195.94 | 195.83–196.02 | 110 s / 5 | 205, [Ford’s 2005-model Nardò test](https://www.theautochannel.com/news/2004/06/08/198949.html) | −9.06 |
| 2004 Aston Martin Vanquish, standard 460 bhp | 192.08 | 191.98–192.14 | 120 s / 5 | 190, [Aston Martin standard Vanquish claim](https://media.astonmartin.com/celebrating-20-years-of-v12-vanquish-a-modern-classic/?lang=eng) | +2.08 |

The Ford result came from its engineering program on a 13 km circular proving ground. Chevrolet reports its test-track result to the nearest mph. Individual run traces and weather are unavailable for both. Aston Martin’s Vantage brochure lists the standard six-speed manual and optional Sportshift and gives one maximum for the 4.3 L Roadster. Roof position and transmission for that number are unspecified. The 350Z’s 155 mph UK governor appears in Nissan’s **2007 UK** materials, which describe a later engine and a different market from the 2004 US Track. Period Charger coverage estimates top speed from the 300C SRT8, so there is no comparison delta for the Charger. A governor setting is metadata about speed control and cannot certify the aerodynamic equilibrium of a vehicle. [Nissan’s 2007 UK range release](https://uk.nissannews.com/en-GB/releases/2007-nissan-350z-prices-announced) · [Period Dodge Charger SRT8 preview](https://www.motortrend.com/reviews/dodge-charger-srt8-3)

| Vehicle with a sourced governor, 120 Hz | Published setting | Simulated mean / range (mph) | Time / gear |
|---|---:|---:|---:|
| 2004 Mercedes-Benz SL 65 AMG | 250 km/h (155.343 mph), [Mercedes-Benz Public Archive](https://mercedes-benz-publicarchive.com/marsClassic/en/instance/ko/SL-65-AMG--R-230-E-60-LA-2004---2006.xhtml?oid=2461807) | 155.345 / 155.331–155.358 | 40 s / 4 |
| 2008 Mercedes-Benz CLK 63 AMG Black Series | 300 km/h (186.411 mph), [Mercedes-Benz variant history](https://media.mercedes-benz.com/en/article/49324cfc-b572-4f3e-8225-ea5366bedfb8) | 185.367 / 185.248–185.415 | 80 s / 6 |

The SL 65 AMG settles into a narrow speed cycle around its governor. The CLK 63 Black Series qualifies below its setpoint, and its maximum observed speed stays below the setpoint throughout the run. Both settings are inputs shared with the simulation. These runs exercise the governor and distinguish the resulting behavior from a measured speed comparison.

## Nissan continuously variable transmissions

The 2002 Japanese Nissan Cube EX (FF/CVT) uses an Xtronic CVT-M6 with a **0.427–2.561** forward variator range and **5.473** final drive. The 2002 Nissan Skyline Sedan 350GT-8 uses the toroidal Extroid CVT-M8 with a **0.660–2.857** range and **3.692** final drive. Ratios divide input shaft speed by output shaft speed. The Skyline's later catalog lists the same CVT range and a different final drive. Each profile keeps its period-correct fixed reverse ratio. [Nissan Cube launch](https://global.nissannews.com/en/releases/021008-01) · [JATCO Cube transmission specification, PDF page 12](https://www.jatco.co.jp/wp-jatco/wp-content/themes/JATCO/assets/document/review/4/JTR04.pdf#page=12) · [Nissan Skyline launch](https://global.nissannews.com/ja-JP/releases/020131-01) · [2002 Skyline specifications](https://gazoo.com/catalog/maker/NISSAN/SKYLINE/200106/1507031/) · [Later Nissan Skyline catalog](https://history.nissan.co.jp/SKYLINE/V35/0511/GRADE/main3.html)

Forward Drive is an estimated controller. Its target RPM runs linearly from 38% of rated-power RPM at zero accelerator input to rated-power RPM at full throttle. The requested ratio divides target RPM by the variator output speed and is clamped to the documented range. The active ratio approaches it with a 0.20 s first-order time constant. At standstill it requests the shortest ratio, and launch uses the shared slipping-clutch estimate. Drive applies the usual engine torque, engine-speed and road-speed limits without discrete shift torque cuts. The HUD shows D in forward Drive and R in reverse. The CSV column `cvt_input_output_ratio` is dimensionless and excludes the final drive. It is blank before the initial solver step, in reverse, and on fixed-ratio vehicles. The CVT uses internal gear slot 1 in the numeric trace. The controller models forward Drive without the optional simulated manual ratios, converter multiplication and lockup maps, or the factory throttle and variator schedule.

| Benchmark result | 120 / 240 Hz, 0–100 km/h | Independent comparison |
|---|---:|---|
| 2002 Nissan Cube EX Xtronic CVT | 9.02706 / 9.02706 s | JATCO tested a launch-period 1.4 L CVT Cube at **13.1 s**, a **−4.073 s** simulator delta. The source gives no precise trim, tires, test mass, launch timing, surface, or weather. |
| 2002 Nissan Skyline 350GT-8 Extroid CVT | 6.16892 / 6.16891 s | No measured endpoint identified for this configuration. |

Both 120 Hz launch traces kept the ratio within the specified range, used one Drive slot and maintained positive requested drive force through 100 km/h. At matched integration rates the Cube's settled speed was 114.415 mph and the Skyline's was 161.869 mph. These checks establish integration consistency for the modeled controller. The Cube acceleration gap remains an independent discrepancy. The JATCO report also gives 13.9 s for the alternate four-speed automatic. [JATCO Technical Review No. 4, Fig. 13](https://www.jatco.co.jp/wp-jatco/wp-content/themes/JATCO/assets/document/review/4/JTR04.pdf#page=19)

## Prius hybrid acceleration

The Japanese 2002 Prius G took 10.97 s to reach 60 mph using Toyota’s combined wheel-force curve. MotorTrend recorded 12.7 s for a US 2002 Prius. The 2003 Prius G Touring Selection took 9.13 s against 9.8 s for MotorTrend’s US 2004 car from the same generation. Other US tests of the second generation reported 11.3 s and 12.04 s. These comparisons were held out of the curve reconstruction. Charge state, payload and timing protocol affect the results. [Toyota system curves](https://www.jstage.jst.go.jp/article/htsj1999/43/183/43_183_26/_pdf/-char/ja#page=5) · [MotorTrend 2002 test](https://www.motortrend.com/reviews/high-mileage-hybrids) · [MotorTrend 2004 test](https://www.motortrend.com/reviews/04-coy-win) · [Car and Driver](https://www.caranddriver.com/reviews/a15133256/toyota-prius-road-test/) · [US DOE test](https://avt.inl.gov/sites/default/files/pdf/hev/prius2004hevamerica.pdf#page=1)
