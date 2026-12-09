# South Central Range Rover identities

Rockstar's February 25, 2009 announcement names the two and only SUVs in South Central Premium Upgrade as the **2008 Range Rover Supercharged** and **2008 Range Rover Sport Super Charged**. The Complete Edition contains two distinct full-size and Sport vehicle packages, showroom assets and base tunes. Their original engine horsepower data confirm the same exact grades. The previous catalog text `Land Rover HSE '08` was produced by expanding the archive stem. The retained English localization member contains no exact text key for either DLC code. [Rockstar / Take-Two original release](https://ir.take2games.com/static-files/1fb58ed0-e18b-4ec1-9f81-a4bc4ac67317#page=1) · [Exact localization method](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/midnight-club-los-angeles-names.md) · [Current display aliases](../../tools/carmodels/bake_cars.py)

| Stable catalog code | Original package | GLB wheelbase / rear track | Original base mass | Original Engine.MaxHorsePower |
|---|---|---:|---:|---:|
| `MCLA_VPD_LR_HSE_08` | `vpd_lr_hse_08`, full-size L322 | 2.911858 / 1.861525 m | 2,650 kg | 400.0 (`43c80000`) |
| `MCLA_VPD_LR_SPORT_08` | `vpd_lr_sport_08`, L320 Sport | 2.745842 / 1.558000 m | 2,572 kg | 390.0 (`43c30000`) |

The wheelbase measurements use the original body skeleton's axle anchors in the existing GLB coordinate frame. Factory dimensions are 2.880 m for the L322 and 2.745 m for the L320. The assignment discriminates the two bodies even after allowing for the full-size asset's 32 mm wheelbase difference. Widths and rooflines reflect distinct packages and help identify the body family. The Sport trim atlas includes `HSE` as well as `SPORT` lettering. A UV spot check found samples on the `SPORT` row used by the fender mesh and found no hits for the sampled `HSE` row. The sample does not certify every badge or customization piece. The official product guides describe trim-specific grilles and badges, while the native engine values resolve the competing powertrain identities directly. Game render track and mass describe the modeled artifacts. [Body dimensions, L322](https://landrover.narod.ru/engines.pdf#page=109) · [Body dimensions, L320](https://landrover.narod.ru/engines.pdf#page=110) · [Game mass receipts](mcla-mass/receipt.json) · [Land Rover guide, L322 exterior](https://www.auto-brochures.com/makes/landrover/LandRover_US%20Full%20Line_2009.pdf#page=24) · [Land Rover guide, L320 exterior](https://www.auto-brochures.com/makes/landrover/LandRover_US%20Full%20Line_2009.pdf#page=25)

## Native power and drivetrain control

The original Complete Edition executable registers `Engine` at `vehSim+0x90` through descriptor `0x827e6fd8` and instructions at `0x8236ca74`, `0x8236ca78` and `0x8236ca80`. It registers `MaxHorsePower` at Engine offset `+0x04` through descriptor `0x828115f4` and instructions at `0x8255eb30`, `0x8255eb40` and `0x8255eb50`. In both hash-pinned decoded tunes, the verified `vehSim` base pointer resolves to offset 18608 and the engine pointer to 20336. The stored big-endian word at offset 20340 gives the two horsepower values in the table. Both records also give idle/optimal/max RPM of 1000/5800/6300. The original top-speed and gear speed controls are game parameters. The Corvette Z06 control stores 516 and the Evo X stores 325 in the same property, so a match to published horsepower is an independent identity check here, with no general factory-spec inference for other cars. The published peak RPM and torque below come from Land Rover. [Executable and tune verifier](../../tools/carmodels/check_mcla_range_rovers.py)

The two SUV tunes have the native AWD selector and six forward ranges. Both expose the same arcade speed parameters (45 mph reverse, 40 mph low and 158 mph high), so those parameters cannot distinguish the final drives. The two North American Supercharged gearbox setups have genuine differing finals in the manufacturer bulletin. [Land Rover L322 drivetrain](https://landrover.narod.ru/engines.pdf#page=92) · [Land Rover L320 drivetrain](https://landrover.narod.ru/engines.pdf#page=93)

## North American road profiles

Rockstar does not declare the regulatory market. The LA context and the exact agreement between game horsepower and North American output, down to the 10-hp difference, support using the bulletin's SAE columns for these versions. Land Rover's EEC columns report different powers. The exact 2007-on bulletin sections and the adjacent US product guide separate the two models. The competing naturally aspirated 4.4 L HSE variants are rated at 305 hp for the full-size Range Rover and 300 hp for the Sport. [Land Rover L322 engine data](https://landrover.narod.ru/engines.pdf#page=32) · [Land Rover L320 engine data](https://landrover.narod.ru/engines.pdf#page=33)

| Applied field | Range Rover Supercharged | Range Rover Sport Supercharged |
|---|---:|---:|
| 4.2 L SAE power at 5,750 rpm | 400 bhp / 298.280 kW | 390 bhp / 290.823 kW |
| SAE torque at 3,500 rpm | 420 lb-ft / 569.444 N·m | 410 lb-ft / 555.885 N·m |
| Six high-range forward ratios | 4.171 / 2.340 / 1.521 / 1.143 / 0.867 / 0.691 | Same I–VI ratios |
| Reverse ratio | 3.403 | 3.403 |
| Final drive | 3.730 | 3.540 |
| Nominal front torque fraction | 0.50 | 0.50 |

The service manuals describe the nominal DD295 50:50 split. This is a fixed model input for the current simulator, with no active clutch control inferred. Model masses remain the original base-tune values. [L322 workshop transfer box](https://lemon-manuals.org.ua/Land%20Rover/2008/Range%20Rover%20%28LM%29%20V8-4.2L%20SC/Repair%20and%20Diagnosis/Transmission%20and%20Drivetrain/Transfer%20Case/Description%20and%20Operation/Part%201/) · [L320 workshop transfer box](https://diagnostdata.com/land-rover/range-rover-sport/l320-2005-2009/remont/transfer-case/transmission/four-wheel-drive-systems/)

## Road-load and terminal-speed comparisons

The EPA's MY2008 file has two agreeing tests of the 390 hp Sport Supercharged with the `AJ42-07A` engine code, 256 in³, six-speed automatic, AWD and 3.54 final drive. Their target A/B/C values are 60.350, 0.50700, 0.029600 in the source's US units, or 268.450174 N, 5.044847 N/(m/s), and 0.658848 N/(m/s)². Both test rows label compression as 10.5:1, compared with the factory's 9.1:1. The exact model, engine, rating, drive and gearing agree. The qualified road-load profile uses the two target tuples as published. The full-size EPA configuration `27AP2111` has the same engine code but reports 395 hp against the North American retail 400 hp. Its 57.980, 0.54340, 0.029600 US-unit tuple stays experimental. The 6,000 lb in both EPA test groups is equivalent inertia on the dynamometer. [EPA MY2008 file](https://www.epa.gov/sites/default/files/2016-07/08tstcar.csv) · [Accepted Sport records](epa/accepted.json)

| 120 Hz level-road benchmark | Full-size 0–60 / terminal | Sport 0–60 / terminal |
|---|---:|---:|
| Earlier profiles | 7.559 s / 154.46 mph | 5.393 s / 190.99 mph |
| SAE profile correction, generic road losses | 5.804 s / 170.25 mph | 5.846 s / 175.24 mph |
| Same corrected profiles with EPA targets | 5.836 s / 152.76 mph, experimental | 5.893 s / 148.63 mph, selected |
| Land Rover UK MY2008 manufacturer claims | 7.1 s / 130 mph | 7.2 s / 140 mph |

Replacing generic drag and rolling loss addresses part of the terminal-speed discrepancy. EPA target force describes the combined road-load fit in the certification cycles, and the solver extrapolates that fit to the reported terminal speeds. The estimated engine curve and driveline efficiency, starting and shifting behavior and potential speed-control calibration remain important sources of uncertainty. The UK figures have no measurement protocol in the model-year tables. The earlier Sport launch material explicitly describes a 140 mph electronic limit, and a December 2005 US instrumented Sport test reports 141 mph at the governor. I did not identify an exact MY2008 US governor setting from the manufacturer for either vehicle. The UK figures enter the benchmark as manufacturer claims for the corresponding trim, with market scope recorded. [Land Rover MY2008 UK Range Rover performance](https://www.allcarcentral.com/Land_Rover-pdf/Land%20Rover_Range%20Rover_2008_UK-Enginesandperformance.pdf#page=2) · [Land Rover MY2008 UK Sport performance](https://allcarcentral.com/Land_Rover-pdf/Land%20Rover_Range_Rover_Sport_2008_UK-Enginesandperformance.pdf#page=2) · [Land Rover Sport launch announcement](https://www.classicdriver.com/en/article/new-range-rover-sport-technical-specifications) · [Original Car and Driver test, December 2005 issue](https://www.scribd.com/document/899828618/Car-and-Driver-magazine-December-2005)

## Reproduce

The raw native replay accepts a local decrypted executable image and the two decoded stock tuning resources. The offline catalog checks use the tracked display map and SAE profile facts.

```sh
python3 tools/carmodels/check_mcla_range_rovers.py /path/to/xex-image.bin /path/to/decoded-tunes
python3 -m unittest tools.carmodels.test_bake_cars
cargo run --release -p frankenrace-sim --example vehicle_test -- --top-speed \
  --car midnight-club-los-angeles/mcla_vpd_lr_hse_08 \
  --car midnight-club-los-angeles/mcla_vpd_lr_sport_08
```
