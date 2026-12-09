# Midnight Club Los Angeles engine inputs

The Xbox 360 Complete Edition supplies engine tune values for all 64 catalog entries. Its on-disk power is mechanical horsepower. The original values remain in this receipt. The driving profiles use the published 2009 Mitsubishi Eclipse GT engine and a documented representative manual powertrain for each of the 2006 Mazda RX-8 Shinka and Nissan 350Z Roadster. [Engine receipt](receipt.json) · [Vehicle profiles](../../../assets/vehicle_specs.json)

## Original field meanings

The verified native `vehSim` object points to `Engine` at `0x90`. The executable registration writes offset `0x94` to `Trans` and `0x90` to `Engine`. The engine object registers `MaxHorsePower`, `IdleRPM`, `OptRPM` and `MaxRPM` at offsets `0x04`, `0x08`, `0x0c` and `0x10`. These are big-endian 32-bit floats. The executable registers those engine fields at `0x8255eb50`, `0x8255eb5c`, `0x8255eb74` and `0x8255eb80`. [Source format and executable fingerprints](../mcla-mass/receipt.json)

The original engine routine loads `MaxHorsePower` at `0x825591e0` and divides by internal angular speed before multiplying by 550.0 at `0x82559200`. The constant at `0x8207d398` is the mechanical horsepower conversion in foot-pounds-force per second. An RPM getter separately multiplies by `9.549296` at `0x8207d394`, the seconds-to-minutes and radians-to-turns conversion. The benchmark converts one mechanical hp to 0.745699872 kW. Native `OptRPM` is a tuning threshold, while `MaxRPM` controls the simulated engine speed. The comparison with real peak-power RPM and redline tests whether those quantities are useful proxies. [Raw engine readings](receipt.json)

## Held-out performance

The rated-power panel has 18 same-identity road cars with independent published values. It excludes motorcycles, concepts, the police car, DUB variants, the GT-R placeholder and both Range Rover calibrations covered in a separate study. The comparison uses the existing runtime class fallback and the existing benchmark’s name similarity. The naive name-neighbor panel admits similar labels from another game and has 10 common cases. The strict name-neighbor version additionally excludes matching model families and has nine eligible cases. [Per-car references and paired metrics](benchmark.json) · [Additional independent controls](controls.json)

| Test | Native-ID MAE | Class-only MAE | Naive nearest-name MAE |
| --- | ---: | ---: | ---: |
| Rated power, all 18 reference points | 14.21 kW | 167.70 kW | |
| Rated power, same 10 name-neighbor points | 13.87 kW | 174.77 kW | 224.85 kW |
| Peak-power speed, all 15 reference points | 436.7 rpm | 745.1 rpm | |
| Peak-power speed, same four name-neighbor points | 737.5 rpm | 300.8 rpm | 950.0 rpm |
| Redline, all three reference points | 550.0 rpm | 826.8 rpm | |

The original values are useful research leads where the class default is especially broad. The native Cobalt SS is 249 hp against Chevrolet’s published 205 hp, and the worst rated-power error in the measured panel is 53.69 kW for the CL 65 AMG. The period classics still need exact engine and SAE gross/net qualification. The original `OptRPM` and `MaxRPM` findings do not establish a physical peak or limiter across the roster. [Cobalt factory specifications](https://www.gm.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/2006-Chevrolet-Cobalt.pdf#page=15) · [Matched error data](benchmark.json)

## Physical profiles

Mitsubishi rates the 2009 Eclipse GT Spyder’s V6 at 265 hp at 5,750 rpm and 262 lb-ft at 4,500 rpm for both transmissions. MCLA also gives 265 horsepower but sets its OptRPM to 6,500. The runtime uses the independently sourced 197.610466 kW and 355.224302 N·m with their published speeds. [Mitsubishi US specifications](https://www.auto-brochures.com/makes/Mitsubishi/Eclipse/Mitsubishi_US%20Eclipse_2009.pdf#page=12) · [DLC identity evidence](../mcla-mass/README.md#2009-mitsubishi-eclipse-gt-spyder)

The stock interior resources for the Shinka and 350Z Roadster show a short central lever in a round boot. The owner manuals depict the automatics with a selector gate. The Shinka’s native six forward slots are consistent with either production gearbox. The 350Z’s native five forward slots are consistent with the production automatic count, while its specific interior depicts a manual-looking selector. The native archive has a single stock interior for this player-model code, so there is no second automatic interior record for this comparison. The driving profile chooses the coherent six-speed manual factory setup as representative for each car. These are in the estimated layer because the physical transmission of the game entry is still inferred. [2006 Mazda owner manual](https://www.mazdausa.com/siteassets/pdf/owners-optimized/2006/rx8/2006-rx-8-owners-manual.pdf#page=143) · [2006 Nissan owner manual, starting and driving](https://manualzz.com/doc/2078883/nissan-350z-2006.5-vehicle-owner-s-manual) · [Native transmission receipt](../mcla-drivetrain/receipt.json)

| Vehicle and physical option | Rated mechanical hp and rpm | Redline | First overall reduction | Top overall reduction |
| --- | ---: | ---: | ---: | ---: |
| RX-8 Shinka 6MT, selected | 232 at 8,500 | 9,000 rpm | 16.7094 | 3.7463 |
| RX-8 Shinka 6AT | 212 at 7,500 | 7,500 rpm | 15.2134 | 2.5026 |
| 350Z Roadster 6MT, selected | 300 at 6,400 | 7,000 rpm | 13.4232 | 2.8092 |
| 350Z Roadster 5AT | 287 at 6,200 | 6,600 rpm | 11.8838 | 2.7997 |

Overall reduction is the selected gear multiplied by the axle ratio. The manual and automatic torque figures are common for the US Shinka and differ on the 350Z. The selected source rows pair the manual torque, power, RPM and full gear ratios. Mazda’s Canadian 2006 and US 2007 manuals agree on the manual ratios, while the Canadian automatic ratings differ in their peak RPM. Nissan’s 2006 US service manual gives the full 6MT ratios and its same-generation brochure gives the matching axle ratio. [Mazda US 2006 brochure](https://www.auto-brochures.com/makes/Mazda/RX-8/Mazda_US%20RX-8_2006.pdf#page=10) · [Mazda Canadian 2006 ratios](https://xr793.com/wp-content/uploads/2022/07/2006-Mazda-RX8-CN.pdf#page=6) · [Mazda US 2007 ratios](https://news.mazdausa.com/download/2007-RX-8-Spec.pdf#page=8) · [Nissan US 2006 press kit](https://usa.nissannews.com/en-US/releases/2006-nissan-350z-coupe-and-roadster-press-kit) · [Nissan US 2006 manual transmission specifications](https://www.nicoclub.com/service-manual?fsm_download=350Z%2FCoupe%2F2006%2Fmt.pdf#page=58) · [Nissan six-speed final drive](https://xr793.com/wp-content/uploads/2022/10/2006-Nissan-350Z-Specs-UK.pdf#page=6) · [Nissan 2006 US peak RPM comparison](https://www.kbb.com/nissan/350z/2006/specs/)

```sh
python3 tools/carmodels/check_mcla_engine.py > /tmp/mcla-engine-benchmark.json
cmp /tmp/mcla-engine-benchmark.json evidence/vehicle-sources/mcla-engine/benchmark.json
python3 tools/carmodels/check_mcla_engine.py --iso "$MCLA_ISO" --carmodels ../carmodels > /tmp/mcla-engine-receipt.json
cmp /tmp/mcla-engine-receipt.json evidence/vehicle-sources/mcla-engine/receipt.json
```
