# GT1 native static axle loads and road-car comparators

Original US Rev 1 GT1 exposes a sprung-weight split and initializes normal force on each wheel. The two axle totals can be projected with original engine arithmetic for **334 of 339** GT1 Frankenrace asset IDs. The results are coarse native game inputs. The six-car solver exercise and primary-source physical controls provide no basis for applying the whole donor projection as a real-world correction.

## Source and calculation

The test reads the SHA-256-pinned US Rev 1 (SCUS_941.94) decompressed GTMAIN image and the decoded CARINF and SYSTEM entries already derived from the owned disc by the earlier chassis verifier. See the [original-input verifier and disc pins](../../tools/carmodels/check_gt1_race_bodies.py) and [prior identity receipt](gt1-race-body-check.json). The experiment runs original instructions using the existing Unicorn harness. It uses the prior fixed-square-root GTE leading-zero adapter. It then executes the original stationary wheel-force initialization instruction window on the assembled physics configuration. It does not run course queries, a suspension settling trace or a full race.

- Use the equipped SPEC index and selected RACING part to resolve the actual SYSTEM archive ordinal. Run the native SPEC constructor at `0x8006BAB4`. The period source reconstruction points to the candidate fields and physics path, while the pinned original instructions establish the result. [Original identity and equipment rules](gt1-race-bodies.md) · [Source analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_physics_reset.c)
- At `GTMAIN 0x8004EFF8`, the applicable stock physics constructor reads active SPEC unsigned byte `+0x12` and writes the front Q12 sprung share at configuration `+0x16` and complementary rear share at `+0x14` (loads at `0x8004F0A8` and `0x8004F0E4`, stores at `0x8004F140–144`). The longitudinal axle-arm calculation uses this same sprung proportion and the SPEC wheelbase. The original overhang fields are separate geometrical lengths.
- The constructor reads unsigned per-wheel front and rear unsprung masses from active SPEC `+0x71/+0x7D`, places their unconverted values at config `+0x168/+0x1B4`, and writes their gravity preloads to `+0x16C/+0x1B8`. Active total kg at SPEC `+0x5A` becomes four native mass units per kg at config `+0x28`. Front/rear sprung weights go to config `+0x4DC/+0x4E0`, observed at `0x80050F60` and `0x80051044`.
- Original instructions `0x80051664–0x80051728` use the preloads and sprung weights to write all four initialized normal forces to each WheelPhys `+0x14` and the corresponding grip/effective load fields. Front is wheels 0–1. Rear is 2–3. The test executes both original loops and checks the decoded value against integer arithmetic. [Wheel/car structure and offset analogue](https://github.com/virtualonno/turismo/blob/6877ec56738d19e5d06b2e5912af43a4c1fc2900/src/GTMAIN/car_physics.h)

```text
q_f = floor(ACTIVE_SPEC[0x12] * 4096 / 100)
q_r = 4096 - q_f
u_f, u_r = ACTIVE_SPEC[0x71], ACTIVE_SPEC[0x7d]   # per wheel, 4 units/kg
m = 4 * ACTIVE_SPEC.u16[0x5a]
w_s = floor((m - 2*(u_f + u_r)) * 40141 / 4096)
w_i = floor(floor(w_s*q_i / 4096) / 2) + floor(u_i*40141 / 4096)
front_total_fraction = (2*w_f) / (2*w_f+2*w_r)
```

Native gravity is `40141/4096 ≈ 9.80005 m/s²`. Force values divided by four give newtons under this native gravity. Native gross weight and the four initialized forces close to within 0–7 force units (0–1.75 N) in each replay, accounting for integer truncation. In normal stock use all 175 exact default configurations have 120 units per wheel on both ends (30 kg per wheel), so the whole-vehicle fraction is pulled toward 50%. The raw stock byte has only five values across these cars (45, 50, 55, 60, 65 percent), a strong reason to avoid assigning measurement precision. The full initialization projection rather than the sprung byte is the fraction corresponding to Frankenrace’s single static axle parameter.

## Native identities, alternatives and negative controls

All 803 shipped EQUIP rows across thirteen tables and 158 valid standalone shop RACING installations agree with the independent projected archive ordinal and both stock byte and all four normal forces. RACING changes active mass, which alone can change the final fraction even when the sprung share and unsprung mass are unchanged. A total of 43 selected IDs have multiple fractions somewhere across the replayed equipment set, with a maximum within-ID range of 0.4935 percentage points. Use exact default EQUIP0 for directly registered bodies. All 159 positively resolved race-modification-only archive IDs give a single fraction over their compatible shipped/shop recipes. The other two body-only archives (`a-odn`, `c-67n`) are unresolved. Direct `tceen` has no exact stock selection, and direct `cc67n` and `arodn` have other shipped equipment but no exact EQUIP0 selection. The conservative 334 excludes all five. Each original layout and source remains in the receipt.

| Original equipment control | Active weight | Sprung front | Native total front |
| --- | ---: | ---: | ---: |
| Viper GTS `dvpgn`, exact stock | 1,470 kg | 60% | 59.1718% |
| Viper GTS `dvpgr`, race modification | 984 kg | 60% | 58.7659% |
| Integra GS-R `hinsn`, stock | 1,210 kg | 60% | 58.9964% |
| Integra GS-R `hinsr`, race modification | 810 kg | 60% | 58.5071% |
| Viper with only body extents edited to 1.500/3.200 m | 1,470 kg | 60% | 59.1718% |
| Viper with only `SPEC+0x12` raised by 10 | 1,470 kg | 70% | 68.3628% |
| Viper with edited unsprung front/rear bytes 250/50 | 1,470 kg | 60% | 62.3685% |
| Viper in synthetic special setup mode 4 | 1,470 kg | 50% | 50.0000% |

The separate special mode uses fixed 50/50 and different geometry and does not identify stock loads. A changed nose or tail on the same physical setup leaves the result exactly unchanged. The Viper GTS-R standalone archive similarly named and visually linked to `dvpgr` is a different configuration and is not a proxy for the 984 kg modification. Raw eligible GT1 totals span 45.43–63.89% front in exact-default vehicles and 45.64–63.47% in unique body-only cases. The baseline used 52% front for all GT1 assets. The only authored change from this study is the OEM GS-R row below.

## Independent real-car controls

No GT4 donor weights, model-sourced aliases or duplicate cars contribute evidence. The primary sources separately identify production configurations and their stated load convention. Cases with unknown year, market, gearing or occupied state remain flagged rather than counting as an exact match. Raw `+0x12` and its complement are directions established by the original wheel-force paths, not chosen to improve this comparison.

| Catalog configuration | Source scope | Reference front % | Native whole-vehicle front % |
| --- | --- | ---: | ---: |
| `dvpgn` Viper GTS | 1996 US GTS 6MT first drive, game year unspecified. Loading and scale method unstated. | 49.0 | 59.17 |
| `hinsn` Integra GS-R | 1996 US OEM coupe 5MT, consistent 1210 kg and gears. Game year unspecified. | 64.0 | 59.00 |
| `hnsxn` NSX '91 | 1991 Acura US 5MT, chassis and 1365 kg match. GT1 Honda badge and some gears differ. | 42.0 | 45.43 |
| `ccrvn` Grand Sport | 1996 LT4 6MT, separate period estimate with driver. | 50.0 | 59.16 |
| `ccrcn` base C4 | 1993 US LT1 coupe scale, different model year from game. | 52.0 | 59.16 |
| `hpnvn` Prelude Type-SH | 1999 US Type SH scale, grade matches with game model year unconfirmed. | 63.1 | 59.12 |
| `tcegn` ST205 Celica GT-FOUR | Toyota UK 1994, same gears, market and curb mass differ. | 61.0 | 59.12 |
| `tspnn` Supra RZ | US 1993 2JZ-GTE 6MT scale, different curb mass and power than JDM donor. | 53.4 | 59.19 |
| `afo7n` FD3S RX-7 Type-R | 1993 US FD scale, compared to 1991 Japan spec. | 50.0 | 50.00 |
| `mgotn` GTO TwinTurbo | 1993 US 3000GT VR4 5MT scale, 1992 Japanese specification proxy. | 57.5 | 59.28 |
| `nzxsn` Fairlady Z twin-turbo 2-seater | 1993 US 300ZX Turbo 5MT scale, Japanese Version S proxy. | 53.7 | 63.81 |

[AutoWeek original Viper first drive](https://www.autoweek.com/news/auto-shows/a1963471/topped-its-lot-more-merely-roadster-roof/) · [Acura GS-R original technical figures](https://acuranews.com/en-US/releases/release-6b63042ee0312d5959491b004c34c9e9-1996-acura-integra-specifications) · [1991 Acura NSX technical figures](https://acuranews.com/en-US/releases/1991-acura-nsx-specifications) · [Road & Track Grand Sport](https://www.roadandtrack.com/new-cars/reviews/a9823/1996-chevrolet-corvette-grand-sport/) · [C/D 1993 original six-car test scan](https://www.derekspratt.com/PDFs/Automotive/1994%20Toyota%20Supra/Car%20%26%20Driver%20-%20Toyota%20Supra%20-%20September%201993.pdf) · [C/D Prelude Type SH weighing](https://www.caranddriver.com/reviews/a27505060/1999-honda-prelude-type-sh-by-the-numbers/) · [Toyota Celica UK technical sheet](https://media.toyota.co.uk/wp-content/uploads/sites/5/pdf/Celica-Gen6-GT-Four-UK-launch-pack.pdf#page=31)

Native whole-vehicle MAE is **5.32 percentage points** across all 11 compared with **5.25** for current 52% and **5.50** for the uncorrected sprung ratio. Across the three closest year/family sources the MAE is 6.20 versus 8.33, with the Viper native off by 10.17 points. Across five market proxies it is 3.92 for both. These numbers describe comparisons to their own configurations. The three closest rows remain conditional and the others are not exact-profile ground truth. Mazda's 1993 US marketing balance also claims 50:50 with driver and passenger. The British test reports 48:52 for its FD specimen. Do not pool these as independent exact Japanese Type-R validations. The NHTSA 1986 AW11 MR2 is a useful false comparator for the game’s 2.475 m SW20 MR2. A stock Supra RZ road test covers one body family even where both `tspnn` and `t-pnn` exist. [Mazda loaded balance](https://xr793.com/wp-content/uploads/2026/02/1993-Mazda-RX-7-Sports-Car.pdf#page=20) · [UK Motor Sport RX-7](https://www.docdroid.net/file/download/GJjmVre/motorsport-magazine-199303-pdf.pdf#page=53) · [NHTSA historical source coverage](nhtsa-inertia/README.md)

The earlier NHTSA audit found six loose historical same-year nameplate leads across all catalog entries among 495 measured configurations. Its full tables can derive static front axle fraction from measured longitudinal CG divided by independently reported wheelbase, but nameplate/load identification is insufficient. NCAP 2019–21 has axle-scale readings but no GT1-era overlap. The historic rating CSV omits measured front/rear weights. Public MLIT fuel-economy tables omit the axle fields. Period original publisher panels and OEM sheets can add direct individual controls, but this pass found no validated bulk real-world import.

## Same-mass simulator A/B and precedence

Using the current native benchmark’s absolute mass and optional fraction, run six stock IDs at 120/240 Hz with only the static fraction changed. Viper 0–60 changes from 5.054 to 5.841 s versus 4.0 s published, Grand Sport from 5.419 to 6.010 s versus C/D 5.1 s, and GS-R from 8.077 to 7.773 s versus 6.9 s. Straight braking changes less than 0.001 ft at an equal approach speed in these runs. Their near-total friction-force budget and current proportional load stiffness can mute straight-brake or lateral effects. The corresponding 300-ft skidpad changes are −0.0004, −0.0004 and +0.0048 g. Controls reproduce across both outer timesteps; simulation differences are not calibrated outcomes. Several underlying road endpoints had prior drivetrain model-selection exposure and should not be repurposed as fresh independent validation. [Existing reference roles and source scope](gt1-period-road-tests.md)

Retain this as a native GT1 replay result. A future explicit native-fidelity projection should carry the original data and selection as separate provenance. Prefer qualified physical source data for a real-profile scope. If eventually wired into runtime, independently confirm any rendered CG-based placement and authoritative collision/AI/slip paths, re-run 120/240 comparisons, and refresh reference attribution wherever a changed handling input can touch a calibrated endpoint. Never infer a physical cross-market axle fraction merely from native mode, body overhang or a good benchmark residual.

## Accepted U.S. Integra GS-R source

The active `gran-turismo/gt_simulation_hinsn` front axle fraction is **0.64**, from the U.S. Acura curb specification. The pinned U.S. GT1 default configuration is EQUIP0 row 100. Original SPEC length, wheelbase and mass are 4,380 mm, 2,570 mm and 1,210 kg, and the five ratios and final drive agree with the U.S. 170 hp B18C1 coupe. The 1994, 1996, 1997 and 1998 manufacturer sheets all state 64/36 for that coupe. The 1994 sedan is explicitly 62/38 and has a 4,525 mm length, 2,620 mm wheelbase and 1,254 kg curb mass. Later-year sedan agreements on the same percentage do not resolve its incompatible geometry and mass. The separate front and rear length fields in native physics do not establish the published nominal length, which is held at original SPEC +0x194. [Source projection and negative control](gt1-stock-gsr-axle.json) · [Existing regional configuration proof](gt1-street-redlines.md)

At 120 and 240 Hz the normal benchmark and an explicit 1,210 kg/0.64 replay produce identical metrics within each step size. The 120 Hz result is 7.650 s to 60 mph, 158.966 ft from 70 mph and 0.9578 g on the 300-ft skidpad. Compared with the same-mass 52% run, the FWD launch is 0.427 s quicker and the skidpad reading is 0.0116 g higher. The road-test values (6.9 s, 186 ft and 0.81 g) still differ, and neither grade matching nor this input resolves tire calibration. No other asset received a front axle fraction. The early NSX stays out of the authored projection. Factory U.S.–market and Swiss DIN references give 42/58, but the game’s Honda-marked car uses different middle gears and the Japanese source gives its identical split specifically with one occupant. [Acura U.S. specification](https://acuranews.com/en-US/releases/1991-acura-nsx-specifications) · [1991 Swiss scale and DIN mass](https://automobilrevue.ch/images/Honda-Jubil%C3%A4um/Honda-NSX-2.pdf#page=1) · [Honda Japan weight condition](https://www.honda.co.jp/factbook/auto/NSX/19900913/ns90-011.html)

Reproduce using the existing pinned original executable, or pass the owned disc and pinned executable unpacker to the verifier. The comparison tool explicitly runs 52% for the baseline so that the newly authored GS-R does not change the negative A/B.

```sh
uv run --no-project --with 'unicorn==2.1.4' python3 -B tools/carmodels/check_gt1_axle_load.py \
  --disc "$GT1_US_REV1_DISC" --unpacker "$GT1_PSLZ_UNPACKER" > /tmp/gt1-axle-loads.json
cargo build --release -p frankenrace-sim --example vehicle_test
python3 -B tools/carmodels/compare_gt1_axle_load.py \
  /tmp/gt1-axle-loads.json target/release/examples/vehicle_test
```
