# Original Midnight Club Los Angeles vehicle mass

The Xbox 360 Complete Edition stores a `Mass` field in the `vehSim` base tune for each of the 64 catalog entries. Frankenrace currently selects 36 of these original-game values, down from 37 before the US 1999 Mitsubishi Eclipse GSX adopted the published five-speed manual curb weight. The US 2009 Eclipse GT Spyder uses its published six-speed manual curb weight. [Source receipt](receipt.json) · [Physical comparison](physical-comparisons.json) · [1999 Eclipse GSX sources](../epa/README.md#engine-power-and-driven-axle)

## Source and qualification

The extraction index binds each exact catalog code to one `resources/vehicle/<code>/<code>.xct` member in `xarchive_cache.rpf`. The replay reads that span from the supplied disc image, verifies its stored SHA-256, decompresses RSC5/LZX, and matches the tune root and both embedded owners to the code. The receipt records the archive entry, offsets, hashes, owner names and exact four-byte field words. [Original-game extraction and format notes](https://github.com/nicolas-found42/carmodels/blob/main/games/midnight-club-los-angeles/README.md) · [Decoded records](receipt.json)

The original `default.xex` image assigns the `Mass` property to offset `0x70` within `vehSim`. PowerPC instructions at `0x8236c8d8` and `0x8236c8f4` construct the pointer to descriptor `0x827e6d8c`, which points to the literal `Mass` at `0x82048fd0`. The code loads `0x70` at `0x8236c914` and stores it at descriptor offset 8 at `0x8236c920`. The replay checks the executable, the decrypted image and those words. The resource stores the value as a big-endian float. The separately named `_base` and `_mods` sections distinguish stock and modified states. The V8 Vantage records 1,709 kg in base and 1,550 kg in mods. [Executable and resource receipt](receipt.json)

The original game’s loading convention remains unknown. Cars with existing published or estimated mass values keep those values. The four DUB entries have distinct owners and payloads and each shares its base and mods masses with the regular car. The police vehicle, four motorcycles and GT-R placeholder keep their prior mass selection. The four bike figures span 230–280 kg, with the treatment of riders, fluids and equipment unresolved. The GT-R tune records 2,000 kg and a zeroed engine curve. The archive inventory includes DLC GT-R showroom names without a corresponding DLC tune. [Qualification decisions](receipt.json)

## Comparison with prior estimates

The current comparison uses the same 18 published passenger masses for both methods, without tuning either method to those values. The 16 historical controls are unchanged. The two added Eclipse references select the factory manual configuration using the original game's forward gear count and driven wheels. The class estimate uses the runtime’s MC3 class prior and catalog-length adjustment. The published references include curb weights, an instrumented test weight and brochure values with limited loading detail. [Per-car comparison](benchmark.json) · [Historical 16-car comparison](https://github.com/nicolas-found42/frankenrace/blob/c15959f73959606bb18c4ebfed7ed23ecfea5711/evidence/vehicle-sources/mcla-mass/benchmark.json)

| Panel | Mass input | Mean absolute error | Median absolute error |
| --- | --- | ---: | ---: |
| Historical 16 | Original MCLA base mass | 35.13 kg | 23.50 kg |
| Historical 16 | Class estimate | 295.15 kg | 156.73 kg |
| Current 18 | Original MCLA base mass | 46.57 kg | 23.50 kg |
| Current 18 | Class estimate | 286.19 kg | 156.73 kg |

The largest historical difference was the S600 at 2,091 kg from the game and 2,250 kg from the published reference. The 2009 Eclipse GT Spyder now has the largest difference at 272.849 kg. The 1999 Eclipse GSX is 3.247 kg below its factory curb value in the original game. The full-size Range Rover and Range Rover Sport donor masses of 2,650 and 2,572 kg agree with reported Supercharged values. The adjacent US 2009 Range Rover Sport brochure gives 2,572–2,614 kg unladen for its Supercharged grade. [Per-car comparison](benchmark.json) · [US Range Rover Sport specifications](https://www.auto-brochures.com/makes/landrover/Range%20Rover%20Sport/Land%20Rover_US%20RangeRoverSport_2009.pdf#page=57) · [2008 Range Rover Supercharged](https://www.edmunds.com/land-rover/range-rover/2008/st-100946104/features-specs/)

### 2009 Mitsubishi Eclipse GT Spyder

Rockstar and the US Xbox store identify the DLC vehicle as the 2009 Eclipse GT. The original model’s fabric roof and inset rear window identify the Spyder body. In the exact DLC tune, `DrivetrainType=1` denotes front-wheel drive and `NumGears=8` gives six forward positions after excluding reverse and neutral. The US GT Spyder came with a six-speed manual at 3,688 lb (1,672.849 kg) curb or a five-speed automatic at 3,754 lb (1,702.786 kg) curb. The table leaves the curb loading components unspecified. [Rockstar DLC announcement](https://www.rockstargames.com/videos/1876t5s5) · [US Xbox listing](https://www.xbox.com/en-US/games/store/south-central-vehicle-pack-1/BPZ7C45S92Q3) · [Native vehicle render](../../../assets/cars/midnight-club-los-angeles/mcla_vpd_mit_eclipse_09.webp) · [Native drivetrain receipt](../mcla-drivetrain/receipt.json) · [Mitsubishi US specifications](https://www.auto-brochures.com/makes/Mitsubishi/Eclipse/Mitsubishi_US%20Eclipse_2009.pdf#page=12)

The native count selects the manual curb weight, 14.968 kg below the former midpoint estimate and 272.849 kg above the original game tune. The previous class estimate was 1,372.6 kg. All eight brochure weights and the original tune remain in the audit. [Curb candidates and audit status](physical-comparisons.json)

Mitsubishi’s US parts catalog assigns manual transaxle assembly `2500A133` to both the 2009 GT coupe and GT Spyder. The exact MY2009 3.8-liter 6G75 service table identifies `F6MBA-1-LKJA` and gives ratios 3.214, 2.238, 1.535, 1.171, 1.085 and 0.790, with 3.456 in reverse. Mitsubishi’s F6MBA technical manual explicitly maps final reduction 3.777 to first through fourth and 3.238 to fifth, sixth and reverse. The earlier manual establishes the shaft assignment, while the 2009 table independently supplies both numerical reductions. [GT Spyder part](https://parts.mitsubishicars.com/v-2009-mitsubishi-eclipse--spyder-gt--3-8l-v6-gas/manual-transmission--manual-transaxle) · [GT coupe part](https://parts.mitsubishicars.com/v-2009-mitsubishi-eclipse--gt--3-8l-v6-gas/manual-transmission--manual-transaxle) · [2009 service table](https://charm.li/images/IMP22Q313/asian609/969214321/) · [Mitsubishi transaxle technical information](https://tearstone.com/eclipsefsm/2006_PS24S_MMNA_TIM/GR00000100-00.pdf#page=5)

The EPA MY2009 234 cu in Spyder records carry 260 hp, while Mitsubishi publishes 265 hp for the MY2009 3.8-liter Spyder. The six-speed manual EPA tuple also differs from the automatic’s. The authoring uses Mitsubishi’s physical inputs and leaves the EPA road load unqualified. [EPA candidate comparison](../epa/README.md)

## Reproduce

```sh
python3 tools/carmodels/check_mcla_stock.py --benchmark
python3 -m unittest tools.carmodels.test_mcla_stock
python3 scripts/audit-vehicle-specs.py --car midnight-club-los-angeles/mcla_vpd_mit_eclipse_09
```

The build consumes the checked-in `assets/additional_stock.json`. The following optional recipe replays the source checks from the local disc image and sibling `carmodels` checkout. [Extraction tool](../../../tools/carmodels/extract_mcla_stock.py)

```sh
python3 tools/carmodels/extract_mcla_stock.py --carmodels ../carmodels --iso "$MCLA_ISO" > /tmp/mcla-mass-receipt.json
cmp /tmp/mcla-mass-receipt.json evidence/vehicle-sources/mcla-mass/receipt.json
python3 tools/carmodels/extract_additional_stock.py --carmodels ../carmodels --output /tmp/additional-stock.json
cmp /tmp/additional-stock.json assets/additional_stock.json
```
