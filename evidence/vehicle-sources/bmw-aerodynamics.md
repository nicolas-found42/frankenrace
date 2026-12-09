# BMW drag area and M3 CSL axle lift

Four BMW profiles use stock road-car drag areas from configuration-specific BMW technical sheets. An independent Sport Auto wind-tunnel test supplies the 2003 M3 CSL’s front and rear lift estimates. BMW’s figures are manufacturer-reported. The sheets identify the coefficient-area product and applicable model, and leave dynamometer or tunnel conditions, air density, and uncertainty unspecified. The dates below identify a publication, model-year table, or effective specification. No evidence identifies the donor game’s individual registration dates.

| Catalog suffix | Matched configuration | Drag area | Source row |
| --- | --- | ---: | --- |
| `gt4_bmw_0009` | European 2003 E85 Z4 3.0i soft-top roadster, 2,979 cm³, 170 kW and 300 Nm, six-speed manual and 3.07 final | 0.6685 m² | BMW Presse June 2003, effective September. `Luftwiderstand` in the 3.0i column pairs 0.35 with 1.91 m². [Technical sheet, PDF 1](https://www.treffseiten.de/bmw/info/daten_Z4_2.2i_2.5i_3.0i.pdf#page=1) |
| `gt4_bmw_0010` | European MY2004 E46 M3 coupe, 252 kW and 365 Nm S54, six-speed manual, 3.62 final, 225/45ZR18 front and 255/40ZR18 rear | 0.66 m² | BMW Belgium E46 Coupé AM 04, `Coefficient aérodyn.` in the M3 Coupé column reports 0.33 / 2.0 / 0.66. BMW Belgium’s AM 06 sheet also reports 0.66 despite a change in the rounded component fields. [AM 04 technical sheet, PDF 6](https://www.press.bmwgroup.com/belux/article/attachment/T0032927FR/53363#page=6) · [AM 06, PDF 2](https://www.press.bmwgroup.com/belux/article/attachment/T0027000FR/47155#page=2) |
| `gt4_bmw_0011` | European 2003 E46 M3 CSL coupe, 265 kW S54 and six-speed SMG | 0.683 m² | BMW Geneva March 2003, `Air drag`. The German technical sheet pairs 0.33 with 2.07 m². Sport Auto measured and reported drag area as 0.68 m² at its published precision. BMW Belgium’s AM 04 sheet gives 0.67 m² for its CSL column. [BMW press kit, PDF 18](https://www.press.bmwgroup.com/usa/article/attachment/T0022168EN_US/41493/AG030228_M3_CSL_Press_Kit_GB_finalversion.pdf#page=18) · [German technical sheet, PDF 1](https://www.treffseiten.de/bmw/info/daten_M3_CSL.pdf#page=1) · [Sport Auto’s original wind-tunnel report, p. 26](https://www.m3csl.de/images/misc/sa_supertest/SA_CSL_5.jpg) |
| `gt4_bmw_0014` | European 2005 E60 M5 sedan, 373 kW S85 V10 and seven-speed SMG | 0.701 m² | BMW Presse July 2004 production configuration, effective September. `Luftwiderstand` gives the CdA product. September launch kit corroborates that value, and the 2014 retrospective production sheet gives the equivalent rounded product 0.31 × 2.26 m². [Technical sheet, PDF 1](https://www.treffseiten.de/bmw/info/daten_M5_04_09.pdf#page=1) · [September launch pack, PDF 71](https://cdn3.vol.at/2006/02/BMW_M5.pdf#page=71) · [2014 retrospective production table, PDF 18](https://www.press.bmwgroup.com/canada/article/attachment/T0179464EN/265053#page=18) |

The legacy BMW PressClub links can redirect in a direct download. The BMW Belgium AM 04 and AM 06 records were read as indexed BMW PDF table text, with the maker, page, adjacent trim columns and substantive fit fields verified. Direct PDF restoration for those two remains unresolved. The direct mirrors below supplied the German-language manufacturer sheets and Sport Auto’s original report as files with matching content.

| Downloaded original or mirror | SHA-256 |
| --- | --- |
| BMW Presse Z4 technical PDF | `f1e0dfdc6aa9c7f635569ebad6847b1370693cfa164ee9a2eef1060a30607ddd` |
| BMW M3 CSL German technical PDF | `c07ce90aac1ca78b9e53c1e4ebd54f250cb07b7c39dbaab8297e970d30fb1206` |
| BMW Presse M5 technical PDF | `f5b210f289d7de89440c605a4af9564164b89a51ab1872c9e268f7935f9191a5` |
| BMW Presse M5 September launch pack mirror | `0490e113325a960281c5aec1811148cd905215d3830ebb2f8b8b764bbc474013` |
| Sport Auto Supertest, August 2003, printed p. 26 scan | `e1a6db2f28a067e4808332c12ae361c071965a00d0adb59c443458faba6d0a73` |

## M3 CSL wind-tunnel result

Sport Auto measured 1 kg-equivalent upward at the front and 10 kg-equivalent upward at the rear at 200 km/h. At an assumed air density of 1.225 kg/m³ and standard gravity of 9.80665 m/s², dividing the signed forces by dynamic pressure gives **−0.0051875177 m² front** and **−0.0518751771 m² rear** in the solver’s positive-downforce convention. Load changes are −9.81 N front and −98.07 N rear at the reported airspeed. The source does not give ambient pressure, temperature, moving-ground details or repeated measurement precision. The total coefficient area varies from −0.0608 to −0.0559 m² when assumed density varies from 1.15 to 1.25 kg/m³. The asset keeps the axle areas under `estimated`; the solver derives the total. [Sport Auto’s original instrumented results](https://www.m3csl.de/images/misc/sa_supertest/SA_CSL_5.jpg) · [Publisher’s results archive](https://www.auto-motor-und-sport.de/test/bmw-m3-im-supertest-die-fantastischen-vier-bmw-m3-generationen/technische-daten/)

## Before and after

At 120 Hz, the measured-input profiles change simulated terminal speed only on the Z4 among these four. It rises from **153.047 to 154.756 mph**, closing the difference to the stock 3.0i six-speed manufacturer claim of 250 km/h (155.343 mph) from **2.296 to 0.587 mph**. This is a compound drivetrain and drag outcome. The E46 M3, M3 CSL and E60 M5 settle within 0.01 mph of their common 250 km/h standard governor in both runs. That check verifies the active limits. The CSL report mentions 280 km/h for its limiter-removed configuration. [BMW Z4 technical sheet](https://www.treffseiten.de/bmw/info/daten_Z4_2.2i_2.5i_3.0i.pdf#page=1) · [Sport Auto’s original M3 CSL Supertest](https://www.m3csl.de/images/misc/sa_supertest/SA_CSL_5.jpg)

| Car | 0–100 mph before → after | Quarter mile before → after | 100–0 mph distance before → after |
| --- | ---: | ---: | ---: |
| Z4 3.0i | 13.209 → 13.144 s | 14.291 → 14.279 s | 319.057 → 319.470 ft |
| M3 | 11.015 → 10.968 s | 13.493 → 13.479 s | 320.811 → 321.316 ft |
| M3 CSL | 9.619 → 9.605 s | 13.011 → 13.006 s | 319.064 → 320.240 ft |
| M5 | 9.229 → 9.211 s | 12.845 → 12.835 s | 321.449 → 321.823 ft |

For the CSL, the independent 0–200 and 200–0 km/h times come from a combined launch-and-brake test. Sport Auto gives 1,421 kg for its car. The historical simulation below used a 1,310 kg setting derived from the mislabeled weight in BMW’s early press kit. The current stock setting uses BMW’s corrected 1,385 kg DIN figure. BMW’s production owner supplement gives 1,460 kg with 75 kg load and 90% fuel. The early kit’s 1,800 kg gross and 415 kg DIN load also imply 1,385 kg DIN, which agrees with the original GT4 stock data. [BMW curb figure](https://www.bmw-m.com/en/topics/magazine-article-pool/the-bmw-m3-csl.html) · [BMW DIN/EU correction](https://www.youtube.com/watch?v=rJvN8zva4jg) · [Production owner supplement](https://bimmertips.com/wp-content/uploads/BMWOwnersManuals/BMW-E46-m3-CSL-owners-manual.pdf#page=24)

The benchmark starts clocks at first command, interpolates the launch crossing at 200 km/h, and measures the separate full-pedal stop from 200 km/h through 0.1 m/s. The publication leaves the launch trigger, driver load, shift program, stopping threshold, surface and weather unspecified. Its 1.4 g lateral result describes a track passage. [Sport Auto’s original M3 CSL Supertest](https://www.m3csl.de/images/misc/sa_supertest/SA_CSL_5.jpg)

| CSL test | Sport Auto | Earlier 1,310 kg model, 120 Hz | Earlier model, 240 Hz | 120 Hz delta |
| --- | ---: | ---: | ---: | ---: |
| 0–200 km/h | 16.7 s | 14.57107 s | 14.57107 s | −2.12893 s |
| 200–0 km/h | 4.7 s | 5.41994 s | 5.41994 s | +0.71994 s |

The high-speed errors persist at both timesteps and bound what this result validates. The load, grip, drivetrain and test-protocol differences remain part of each comparison. Neither benchmark endpoint was used to set the drag or lift areas.

The historical sensitivity added 111 kg to reach the reported 1,421 kg. At 120 Hz it yielded a 15.360 s 0–200 km/h run and a 5.432 s stop from 200 km/h. Both times reproduced within 0.000002 s at 240 Hz. At the corrected 1,385 kg curb setting the same simulated maneuvers take 15.097 s and 5.428 s. Setting the test mass directly to 1,421 kg adds 36 kg and reproduces the earlier load sensitivity. The test leaves the contributions of driver, fuel and equipment unspecified. Runtime uses the authored mass directly for passenger cars, and the fleet sweep uses zero extra payload. [Original test sheet](https://www.m3csl.de/images/misc/sa_supertest/SA_CSL_5.jpg)

```sh
cargo run --release -q -p frankenrace-sim --example vehicle_test -- \
  --car gran-turismo-4/gt4_bmw_0011 --test-mass-kg 1421
```
