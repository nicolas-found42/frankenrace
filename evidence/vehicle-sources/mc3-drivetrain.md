# Midnight Club 3 Remix native drivetrain categories

The extractor recovers the original manufacturer label and the `DrivetrainType` category for all 94 catalog vehicles. It assigns category 0 to rear drive and category 1 to front drive. Categories 2 and 3 retain the numeric field without a driven-axle classification or torque split. These are game inputs. Published exact physical profiles can override the axle fraction. [Generated profiles](../../assets/mc3_drivetrain.json) · [Extractor](../../tools/carmodels/extract_mc3_drivetrain.py)

## Native linkage

The pinned source extraction is the NTSC `SLUS_213.55` disc with SHA-256 `de199f7e7f57b7cb603a129217f7482d50644fd66558450dfeb5612857b732f9`. The extractor matches each catalog code with the vehicle carrier manifest and its own `resources/vehicle/<code>/<code>.pck`. It verifies the PCK against the manifest and corpus SHA-256 before following the root pointers. Root offsets `+0x34` and `+0x38` select the base and fully upgraded `vehCarSim` objects. Each object's little-endian field at `+0x50` is `DrivetrainType`. All 94 cars have the same category across both slots. The two original `tune/vehicle/vehicle.lst` members are byte-identical and provide one `Manufacturer` label per vehicle. The original Cobalt label reads `Dodge` and the Infiniti labels use `Infinity`. These labels record the game's metadata rather than corrections to real makes. [Native corpus layout](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/games/midnight-club-3-remix/README.md) · [Archived inventory](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/games/midnight-club-3-remix/cars/index.json)

The PAL `SLES_537.17` executable registers `DrivetrainType` by passing the address of the string at `0x641fcd` in `a2` and the object address plus `0x50` in `a3` at ELF file offsets `0xc17e4` to `0xc1800`. The adjacent registrations follow the same convention, including `Mass` at `+0x24` and `AirGravity` at `+0x4c`. The PAL executable SHA-256 is `7559cb42ef5c859f5a2db23b20f08fad4c863e6696e2156da461c36c4103a1e1`. Reading PAL's original `ASSETS.DAT` independently reproduced every stock and upgraded category and both lists' manufacturer labels. This inspection identifies the registered field and the sampled values. It does not resolve category-specific runtime torque distribution.

## Independent comparison

The tables count catalog vehicles. DOE/EPA rows match normalized make, exact model title and model year. A second comparison uses the DOE annual model-family title. Variant words remain part of the match. A group with conflicting driven axles or an unspecified axle is marked mixed. The final source uses exact normalized full make, title and year against GT1 and GT4 donor profiles. GT is a separate game, not a real-vehicle measurement. The DOE source version contains 50,744 rows. [DOE/EPA public vehicle data and field notes](https://www.fueleconomy.gov/feg/ws/index.shtml) · [GT stock fields](../../assets/gt_stock.json)

| Evidence | MC3 category | Front | Rear | Both | Mixed | Unmatched |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| DOE exact model | 0 | 0 | 11 | 0 | 1 | 54 |
| DOE exact model | 1 | 3 | 0 | 0 | 0 | 4 |
| DOE exact model | 2 | 0 | 0 | 2 | 0 | 16 |
| DOE exact model | 3 | 1 | 0 | 1 | 0 | 1 |
| DOE annual family | 0 | 0 | 6 | 1 | 2 | 57 |
| DOE annual family | 1 | 3 | 0 | 0 | 0 | 4 |
| DOE annual family | 2 | 0 | 0 | 3 | 2 | 13 |
| DOE annual family | 3 | 0 | 0 | 1 | 1 | 1 |
| GT exact model | 0 | 0 | 2 | 0 | 0 | 64 |
| GT exact model | 1 | 0 | 0 | 0 | 0 | 7 |
| GT exact model | 2 | 0 | 0 | 0 | 0 | 18 |
| GT exact model | 3 | 0 | 0 | 0 | 0 | 3 |

The 11 clear DOE exact matches for category 0 include the Nissan 350Z and Lexus IS 300. The three for category 1 are the Mitsubishi Eclipse, Volkswagen Jetta and Scion tC. The FWD DOE match for category 3 is the unqualified Mitsubishi Lancer. The broader family includes both front-drive and all-wheel-drive configurations, so it cannot select the game's apparent Evo variant. The category-0 `Diablo '98` matches the broad AWD family only and has no exact DOE title match. The virtual Zonda and Chevrolet SSR both use category 2. The existing published SSR profile specifies rear drive. These cases leave 2 and 3 unresolved for physics. Five previously unclassified front-drive records can replace the rear-drive default using native tuning: Eldorado, Jetta, Scion tC, Nissan Sportconcept and Dodge SRT4.

## Traffic and Midnight Club Los Angeles

MC3's 41 distinct `va_*.vehicle` traffic tuning records contain `SoundDrive` sections. The text-field inventory has no manufacturer, driven-axle or torque-split field, and the player-side `Vehicle` manufacturer lists do not join those traffic IDs. Sound assignments, wheel anchors, body appearance and a model-name guess fail as axle evidence. The catalog also links four police cars and one police motorcycle to their own `vp_` PCKs.

The MCLA index lists 106 exact `.xct` tuning owners, comprising 41 `va_`, 49 `vp_` and 16 `vpd_` packages. Frankenrace contains 64 of these profiles after excluding ambient traffic and the city bus. All 106 tuning paths have source archive names and hashes. The retained extraction contains zero `.xct` payloads and no source disc image, so this pass does not decode a native axle mode. Manufacturer tokens occur in all 64 selected native IDs, including `aud`, `mbz` and `mit`. Expansion to full makes is useful for a research join. It does not establish that a named trim, custom build or underlying driveline matches a production vehicle. [MCLA native archive index](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/games/midnight-club-los-angeles/cars/index.json) · [XCT decoder and its limits](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/tools/mcla_tuning.py)

The exact DOE join for the 64 MCLA assets has 9 rear, 1 front, 4 both, and 50 unmatched. The annual-family join has 6 rear, 2 front, 4 both, and 52 unmatched. The exact GT title join has no matches. The DOE front and all-wheel candidates are the 2009 Eclipse, 2008 R32, Audi R8, RS4 and S5. They are candidate road configurations, not recovered MCLA tuning. The stock S 600 and the game DUB variant are an example where transferring a real vehicle's axle layout would lose information. [Rockstar’s S 600 DUB feature](https://www.rockstargames.com/videos/298k7k49)

## Reproduce

```sh
python3 tools/carmodels/extract_mc3_drivetrain.py --output /tmp/mc3_drivetrain.json
cmp /tmp/mc3_drivetrain.json assets/mc3_drivetrain.json
```

The local cross-check at `.afk/research/bulk-drive/audit.py` emits the full per-ID match report, including DOE row IDs and exact GT matches. Pass `--fuel-zip` an official `vehicles.csv.zip` download and `--pal-iso` the optional owned PAL disc image to repeat field and cross-region checks. The tested DOE ZIP SHA-256 is `5aedc6ba26b38ffbfa7c5995a3c686b51af7151b7becc63e350a4d94ca4e25b4`.
