# 2004 Cadillac production profiles in Midnight Club 3 Remix

The two catalog IDs specify model and year. The XLR is the US Northstar 4.6 L retractable-hardtop with a five-speed automatic. The CTS-V is the US LS6 5.7 L sedan with the Tremec six-speed manual. The model-specific GM tables supply curb and production dimensions independently of the road-test outcomes. The similarly named MCLA 2008 XLR-V uses a different 4.4 L supercharged engine and six-speed automatic. These corrections are confined to the two 2004 MC3 IDs. [XLR production booklet](https://www.xlr-net.com/specs/2004/04_Cadillac_XLR.pdf#page=6) · [CTS-V order guide](https://www.cadillacvnet.com/tech-center/cts-v/2004/2004_cts-v_rpo.pdf#page=10) · [2008 XLR-V specifications](https://www.cadillacvnet.com/tech-center/xlr-v/2008/2008specs.html)

| Production input | 2004 Cadillac XLR | 2004 Cadillac CTS-V |
| --- | ---: | ---: |
| Curb mass | 1,654 kg (3,647 lb published) | 1,746 kg (3,850 lb published) |
| Length / width / wheelbase | 4.513 / 1.836 / 2.685 m | 4.864 / 1.793 / 2.880 m |
| Front / rear track | 1.580 / 1.580 m | 1.552 / 1.559 m |
| Front static weight | Approx. 50% in GM prose | 54% factory table |
| Power | 239 kW at 6,400 rpm | 298.3 kW at 6,000 rpm |
| Torque | 420 N·m at 4,400 rpm | 533.3 N·m at 4,800 rpm |
| Transmission | 3.45 / 2.21 / 1.60 / 1.00 / 0.76 | 2.97 / 2.07 / 1.43 / 1.00 / 0.84 / 0.56 |
| Reverse / rear axle | 3.02 / 2.93 | 3.28 / 3.73 |

Cadillac's dealer sheet corroborates the XLR base curb mass and production dimensions. The XLR product booklet's approximate balance supplies context. The measured 48/52 road-test split had the driver aboard, and an exact production curb split remains unestablished. CTS-V production dimensions use GM Media's table. MotorTrend lists a different 61.6 in front track versus the factory 61.1 in with no measurement conditions, and confirms the same 54/46 split. Cadillac's dated order guide corrected the LS6 peak torque speed to 4,800 rpm in January 2004. The adopted 533.3 N·m is the guide's printed metric value, whereas conversion of the parallel 395 lb-ft listing gives approximately 535.5 N·m. [GM XLR dimensions and curb mass](https://www.xlr-net.com/specs/2004/04_Cadillac_XLR.pdf#page=7) · [XLR dealer sheet](https://xr793.com/wp-content/uploads/2023/07/2004-Cadillac-XLR-Spec-Sheet.pdf#page=2) · [GM CTS-V media specifications](https://www.cadillacvnet.com/tech-center/cts-v/2004/2004_cadillac_cts-v_specifications.html) · [CTS-V order guide change log](https://www.cadillacvnet.com/tech-center/cts-v/2004/2004_cts-v_rpo.pdf#page=17) · [MotorTrend CTS-V test](https://www.motortrend.com/reviews/comparison-2004-cadillac-cts-v-vs-jaguar-s-type-r-archive)

## XLR road load and speed limit

EPA MY2004 test 1048579 documents an XLR at **315 hp** and **4,000 lb equivalent dynamometer inertia**. The test record supplies the dynamometer emissions test configuration and the road-load force fit. The production Cadillac booklet and dealer sheet explicitly rate the road car at **320 hp**. The model uses that road-car rating alongside the existing EPA target A/B/C from the matching 4.6 L, rear-drive, five-speed vehicle. The raw target coefficients are 38.230 lbf, 0.71860 lbf/(mph), and 0.011370 lbf/(mph)². At (v) in m/s the force in newtons is (170.055512351 + 7.15034908 v + 0.253077836 v²). The asset preserves the original 315 hp and 4,000 lb fields in the test receipt and separately uses Cadillac's 1,654 kg production curb mass. [EPA MY2004 test-car CSV, test 1048579](https://www.epa.gov/sites/default/files/2016-07/04tstcar.csv) · [GM XLR powertrain specification](https://www.xlr-net.com/specs/2004/04_Cadillac_XLR.pdf#page=6)

Road & Track explicitly identifies the XLR's **155 mph electronic governor**. Car and Driver's period first drive repeats the setting, and Autoweek attributes it to Cadillac's briefing. The modeled **69.2912 m/s** cap appears as an electronic governor setting in the benchmark. Agreement is a replay of the shared setting. [Road & Track data panel](https://www.xlr-net.com/specs/2004/RT_2004-Cadillac-XLR_data.pdf#page=1) · [Car and Driver first drive](https://www.caranddriver.com/reviews/a15136464/2004-cadillac-xlr-first-drive-review/) · [Autoweek preview](https://www.autoweek.com/news/a2113736/paper-view-previewed-2004-cadillac-xlr-promises-much/)

## Independent road-test residuals

Road & Track reports 3,660 lb curb and 3,840 lb test weight for its XLR, a difference of 180 lb. The publication does not specify its weighing procedure. The simulator's payload for total-mass comparison is 87.7947 kg above the production model to reach 1,741.7947 kg. The payload-only comparison increases body mass at the existing static axle split and scales the modeled yaw inertia with mass. The absolute test-load option independently applies the reported 48/52 static split using `--test-front-fraction 0.48`. Road-load coefficients, CG height, and tire, brake and suspension approximations remain those of the simulated profile. The CTS-V's MotorTrend panel quotes curb weight and supplies no occupied total. [XLR test data](https://www.xlr-net.com/specs/2004/RT_2004-Cadillac-XLR_data.pdf#page=1) · [CTS-V test data](https://www.motortrend.com/reviews/comparison-2004-cadillac-cts-v-vs-jaguar-s-type-r-archive)

| Variant and run | Mass kg | 0–60 mph s | 0–100 mph s | Quarter mile s | 60–0 mph ft | 200 ft skidpad g |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| XLR prior simulation | 2,000 | 6.16 | 14.09 | 14.57 | 117.78 | 0.965 |
| XLR production profile | 1,654 | 5.89 | 12.35 | 14.24 | 117.31 | 0.965 |
| XLR simulation at Road & Track total, default axle split | 1,741.79 | 6.08 | 12.86 | 14.45 | 117.44 | 0.965 |
| XLR simulation at Road & Track total and 48% front | 1,741.79 | 5.95 | 12.74 | 14.37 | 117.44 | 0.965 |
| XLR Road & Track | 1,741.79 | 5.6 | — | 14.0 | 122 | 0.88 |
| CTS-V prior simulation | 2,100 | 5.45 | 9.44 | 12.98 | 117.73 | 0.965 |
| CTS-V production profile | 1,746 | 5.44 | 11.21 | 13.67 | 117.56 | 0.966 |
| CTS-V MotorTrend | Occupied unspecified | 5.1 | 12.3 | 13.48 | 121 | — |

The corrections change both torque and gearing, so the before-and-after rows measure the whole profile update. The revised CTS-V's 0–100 mph error narrows from −2.86 s to −1.09 s. The XLR case at the measured Road & Track total and static split remains 0.35 s slower to 60 mph, stops 4.56 ft sooner and exceeds the 200 ft skidpad reading by about 0.085 g. Its governor replay settled at 154.998 mph at both masses.

```sh
cargo run --release -p frankenrace-sim --example vehicle_test -- --top-speed \
  --car midnight-club-3-remix/mc3_vp_d_xlr_04 \
  --car midnight-club-3-remix/mc3_vp_ctsv_04
cargo run --release -p frankenrace-sim --example vehicle_test -- --top-speed \
  --car midnight-club-3-remix/mc3_vp_d_xlr_04 \
  --test-mass-kg 1741.7947008 --test-front-fraction 0.48
```
