# Original Midnight Club Los Angeles vehicle mass

The Xbox 360 Complete Edition stores a `Mass` field in the `vehSim` base tune for each of the 64 catalog entries. Frankenrace uses 37 original-game values as donor masses where no independent mass takes precedence. The US 2009 Mitsubishi Eclipse GT Spyder uses a conditional estimate from the documented factory range. [Source receipt](receipt.json) · [Physical comparison](physical-comparisons.json)

## Source and qualification

The extraction index binds each exact catalog code to one `resources/vehicle/<code>/<code>.xct` member in `xarchive_cache.rpf`. The replay reads that span from the supplied disc image, verifies its stored SHA-256, decompresses RSC5/LZX, and matches the tune root and both embedded owners to the code. The receipt records the archive entry, offsets, hashes, owner names and exact four-byte field words. [Original-game extraction and format notes](https://github.com/nicolas-found42/carmodels/blob/main/games/midnight-club-los-angeles/README.md) · [Decoded records](receipt.json)

The original `default.xex` image assigns the `Mass` property to offset `0x70` within `vehSim`. PowerPC instructions at `0x8236c8d8` and `0x8236c8f4` construct the pointer to descriptor `0x827e6d8c`, which points to the literal `Mass` at `0x82048fd0`. The code loads `0x70` at `0x8236c914` and stores it at descriptor offset 8 at `0x8236c920`. The replay checks the executable, the decrypted image and those words. The resource stores the value as a big-endian float. The separately named `_base` and `_mods` sections distinguish stock and modified states. The V8 Vantage records 1,709 kg in base and 1,550 kg in mods. [Executable and resource receipt](receipt.json)

The original game’s loading convention remains unknown. Cars with existing published or estimated mass values keep those values. The four DUB entries have distinct owners and payloads and each shares its base and mods masses with the regular car. The police vehicle, four motorcycles and GT-R placeholder keep their prior mass selection. The four bike figures span 230–280 kg, with the treatment of riders, fluids and equipment unresolved. The GT-R tune records 2,000 kg and a zeroed engine curve. The archive inventory includes DLC GT-R showroom names without a corresponding DLC tune. [Qualification decisions](receipt.json)

## Comparison with prior estimates

The comparison uses the same 16 already-authored passenger references for both methods without tuning either to those references. The prior estimate comes from the runtime’s MC3 class average and catalog-length adjustment. The published references include curb weights, an instrumented test weight and brochure values with limited loading detail. [Per-car comparison](benchmark.json)

| Mass input | Mean absolute error | Median absolute error |
| --- | ---: | ---: |
| Original MCLA base mass | 35.13 kg | 23.50 kg |
| Previous class estimate | 295.15 kg | 156.73 kg |

The largest difference in that set is the S600 at 2,091 kg from the game and 2,250 kg from the published reference. The full-size Range Rover and Range Rover Sport donor masses of 2,650 and 2,572 kg agree with reported Supercharged values. The adjacent US 2009 Range Rover Sport brochure gives 2,572–2,614 kg unladen for its Supercharged grade. [S600 comparison](benchmark.json) · [US Range Rover Sport specifications](https://www.auto-brochures.com/makes/landrover/Range%20Rover%20Sport/Land%20Rover_US%20RangeRoverSport_2009.pdf#page=57) · [2008 Range Rover Supercharged](https://www.edmunds.com/land-rover/range-rover/2008/st-100946104/features-specs/)

### 2009 Mitsubishi Eclipse GT Spyder

Rockstar and the US Xbox store identify the DLC vehicle as the 2009 Eclipse GT. The original model shows a fabric roof with a small inset rear window, identifying the Spyder body. Mitsubishi’s US brochure gives curb weights of 3,688 lb (1,672.849 kg) for the six-speed manual and 3,754 lb (1,702.786 kg) for the five-speed automatic. The table leaves the curb loading components unspecified. The game model’s transmission remains unresolved. [Rockstar DLC announcement](https://www.rockstargames.com/videos/1876t5s5) · [US Xbox listing](https://www.xbox.com/en-US/games/store/south-central-vehicle-pack-1/BPZ7C45S92Q3) · [Native vehicle render](../../../assets/cars/midnight-club-los-angeles/mcla_vpd_mit_eclipse_09.webp) · [Mitsubishi US specifications](https://www.auto-brochures.com/makes/Mitsubishi/Eclipse/Mitsubishi_US%20Eclipse_2009.pdf#page=12)

The original game’s 1,400 kg is below all eight curb weights in the brochure. The prior class estimate is 1,372.6 kg. The authored estimate of 1,687.817 kg uses the midpoint of the two GT Spyder candidates. Its error is at most 14.969 kg across the two documented transmissions, compared with 302.786 kg for the donor and 330.186 kg for the class estimate. The original figure remains available in the receipt and in the single-car audit’s physical comparison. [Curb candidates and audit status](physical-comparisons.json)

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
