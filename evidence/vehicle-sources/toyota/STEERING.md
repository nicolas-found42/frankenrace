# Low-speed turning geometry from Japanese grade records

Three exact Japanese grades supplied a turning-radius input. The runtime checks use the actual compiled `RunningGear` and follow the outer front tire center over a steady 360° circle at 1.0 m/s on a flat, dry surface, after 12 seconds of settling. The run crosses left and right at 120 and 240 Hz. Baseline cases substitute the default 0.46 rad steering limit while keeping the rest of each active vehicle profile. The CSV preserves both runs and the corresponding ideal kinematic radii.

| Exact grade | Factory outer tire-center radius | Wheelbase | Front track | Equivalent lock | Runtime radius | Default-lock runtime radius |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2002 ist 1.5S FF 4AT, UA-NCP61 | 5.30 m | 2.370 m | 1.455 m | 30.565° / 0.533456 rad | 5.284 m | 5.978 m |
| 2002 Voltz S FF 4AT, UA-ZZE136 | 5.40 m | 2.600 m | 1.515 m | 33.186° / 0.579202 rad | 5.384 m | 6.520 m |
| 2003 Prius G Touring Selection FF e-CVT, ZA-NHW20 | 5.10 m | 2.700 m | 1.505 m | 37.068° / 0.646962 rad | 5.086 m | 6.739 m |

The realized radius was 0.014–0.016 m tighter than the ideal radius at the tested creep speed. The softened tire-force model gives a small slip angle even at this speed. Tire compliance, kinematic steering details and road conditions can add differences in a physical car. The published radius is a low-speed path measurement, while the equivalent lock is the solver's centralized steering input. [ist exact grade](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-IST/200205/1011143/) · [Voltz exact grade](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-VOLTZ/200208/1011482/) · [Prius exact grade](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-PRIUS/200309/10012144/) · [Toyota Japan Prius launch](https://global.toyota/jp/newsroom/toyota/21784409.html)

## Measurement and conversion

Japanese NALTEC TRIAS 06-001-01 defines the measurement as the diameter traced by the center of the outermost tire contact patch at maximum steering lock, creeping in the lowest forward gear, on level pavement, in both directions. The vehicle is unladen with one driver. The reporting procedure halves the measured diameter and rounds upward to the next tenth of a meter. If the historical catalog used that reporting procedure, conversion of its printed radius gives the conservative end of the implied steering-angle interval. JAMA's catalog explanation likewise identifies the outside tire center, usually the front, and distinguishes body clearance. No tire-width allowance is applied. [NALTEC TRIAS 06-001-01 §§2–4](https://www.naltec.go.jp/publication/regulation/gtg5d20000000fht-att/gtg5d20000000g4o.pdf#page=1) · [Japan Automobile Manufacturers Association catalog guide](https://blog.jama.or.jp/?p=9542)

Let `R` be the outer front tire-center radius, `L` wheelbase and `t` front track. For ideal front steering, the rear axle-center path radius is `sqrt(R² - L²) - t/2`. The equivalent front axle-center steer is `atan2(L, rear axle-center radius)`. The adapter checks that the projected outside rear tire center is within the stated outside front circle. The original lineage and exact retail pages must agree on wheelbase. The steering-only alternative requires exact retail grade, a corroborating Japanese period radius, and the same independently authored wheelbase. Known rear-steer cues, undefined or conflicting radii, and incompatible grade or geometry abstain. The compiler recomputes the approved values and typed locators from the underlying offline projection, including period controls. It rejects changed units, basis, source, radius, lock or eligible IDs.

## Independent comparisons and abstentions

The manufacturer workshop wheel angles provide a check on the geometry through their cotangents. For ideal Ackermann steering, `L/tan(inner) + t/2` and `L/tan(outer) - t/2` each estimate the rear axle-center path radius. Their mean is a useful comparison across nominal service angles with alignment tolerances and non-ideal Ackermann geometry. None of these service controls is an exact same-market measurement of the three JDM retail grades.

| Control | Service inner / outer | Inferred tire-center radius | Comparison |
| --- | ---: | ---: | --- |
| U.S. Toyota Scion xA NCP61 versus JDM ist | 33°37′ / 29°55′ | 5.147 m | JDM ist 5.300 m. The 0.153 m cross-market difference precludes transferring the xA wheel angles. |
| U.S. 2004 Toyota Prius versus JDM G Touring | 40°35′ / 34°15′ | 5.087 m | JDM 5.100 m. Near agreement is a cross-market check and does not establish the JDM mechanical stops. |
| U.S. 2004 Z33 Nissan versus Nissan JDM Z33 geometry | 38°55′ / 30°40′ | 5.346 m | The 5.400 m JDM circle is plausibly consistent but the different market and setup leave this outside exact validation. |
| U.S. 1990 Mazda MX-5 wheel-angle and curb-diameter control | 37°23′ / 32°32′ | 4.566 m | The same-market brochure curb radius is 4.663 m. Adding the nominal half-section width of the 185-mm tire to the wheel-center estimate gives 4.658 m, consistent with the curb-versus-center distinction. Nominal section width is an approximation here. |

[Scion xA NCP61 factory service manual, SP-3](https://jdmfsm.info/Auto/Japan/Toyota/Scion%20xA/XP60%20xA%20Ist%20%282003-2006%29/2003-2006%20xA%20NCP61%20Service%20Manual%20USDM/2003-2006%20xA%20NCP61%20Service%20Manual%20USDM.pdf#page=1321) · [Toyota Prius factory service manual, wheel-angle table](https://device.report/m/8850fed4289f14687dda538234817737374222f5f0d751f4d84c4ce9b1c912f7.pdf#page=31) · [Nissan Z33 factory quick-reference chart](https://www.nicoclub.com/service-manual?fsm_download=350Z%2FCoupe%2F2004.5%2Ffwd.pdf#page=6) · [Nissan JDM steering FAQ](https://faq2.nissan.co.jp/faq/show/10830?site_domain=default) · [Mazda NA service wheel alignment](https://manuals.sucatisse.com/mx5-na/r/r-6) · [1990 Mazda USA brochure](https://www.motorologist.com/wp-content/uploads/1990-Mazda-Miata-MX5-brochure.pdf#page=9)

The Toyota adapter withholds **Caldina GT-FOUR**. Toyota's original Japanese launch release gives 5.5 m for its GT-FOUR dimensions, and all three corresponding Toyota.jp grades report 5.6 m. The Nissan Heritage source packet contained three radius mentions across 304 captured pages. Hypermini and the first Sunny pickup have no corresponding catalog model. Two exact 1987 BK10 Be-1 exhibits are eligible from the same matcher, and only one supplies a radius, so no steering overlay is emitted. Four-wheel steering is a distinct geometry. Honda's historical Prelude example gives 5.3 m with front steering and 4.8 m with four-wheel steering. [Toyota Caldina launch](https://global.toyota/en/detail/1993584) · [Toyota Caldina exact grade](https://toyota.jp/ucar/catalog/brand-TOYOTA/car-CALDINA/200209/1011575/) · [Nissan Be-1 with published radius](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/Be_1.html) · [Nissan Be-1 standard roof exhibit](https://www.nissan-global.com/EN/HERITAGE_COLLECTION/Be_1_standardroof.html) · [Honda four-wheel steering engineering history](https://global.honda/en/tech/serial/Honda_Super_Handling_part01/)

## Reproduce

```sh
python3 tools/vehicle_specs/toyota/lineage.py replay
python3 tools/vehicle_specs/compile_profiles.py --check
cargo run --locked -q -p frankenrace-sim --example turning_test -- \
  gran-turismo-4/gt4_toyt0008 1.505 \
  gran-turismo-4/gt4_toyt0024 1.455 \
  gran-turismo-4/gt4_toyt0050 1.515
```
