# Gran Turismo 4 stock brake inputs

The original GT4 database supplies front and rear service-brake torque and a parking-brake gain in **N·m per wheel**, with separate nominal front and rear tire radii in **metres**. The extractor publishes all five values for **727 of 730** GT4 catalog vehicles. The values describe the donor game's hardware gains. They do not establish physical brake torque, pedal response, ABS behavior, or available tire grip. [Generated stock profiles](../../assets/gt_stock.json) · [Extractor](../../tools/carmodels/extract_gt_stock.py)

## Stock parts and original units

The pinned PAL SCES-51719 `GT4_EU2560` database joins the catalog model to `GENERIC_CAR → DEFAULT_PARTS`, then resolves `BRAKE`, `FRONTTIRE` and `REARTIRE` by original table and row IDs. Each selected tire part in turn references a `TIRESIZE` record. The two radii use half the nominal rim diameter plus section width times aspect ratio. They describe the game's nominal outer geometry before loaded rolling-radius effects. [Pinned PAL volume and extraction inventory](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/gran-turismo-4-extraction.md) · [Pinned SpecDB decoder](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/tools/gt4_specdb.py)

In the original executable, `0x441950` copies BRAKE bytes 3–5 into expanded equipment at `0x178–0x17a`. The initializer at `0x362378–0x3623a0` and `0x36240c–0x362444` converts each byte by multiplying by 10 and by binary32 `0x411ccccc` (approximately 9.8), then stores the gains at CarData `0x1010/0x1014/0x1018`. The service request multiplies the matching gain for each wheel in `0x3511a0`. Its handbrake branch adds the parking gain separately where the wheel metadata marks the rear. The wheel-reaction routine at `0x36d230` subtracts this brake torque from the forward-rolling wheel's reaction torque. The other contribution has units of force times radius, establishing N·m at that interface. Original `0x34ba30` computes the axle tire radii used by that model. The CORE ELF used to inspect these instructions has SHA-256 `7d8359eb1e4807973c96e4a01d3a3abcb0aa5c2707bf18116f376585dbad5825`.

The Benz Patent Motor Wagen (`gt4_benz0001`) and Daihatsu Midget (`gt4_daih0017`) have three-wheel layouts and zero front track. The Daimler Motor Carriage (`gt4_dmlr0001`) has exceptional wheels. The extraction omits the five fields for those layouts, and the runtime uses its existing brake fallback for them. The ordinary GT4 rows contain 100 distinct torque triples. Their nominal full-request axle force sums range from **1.884 to 6.241 times game stock weight**, with median **2.811**. The nominal share of front force capacity ranges from **0.5995 to 0.6722**, with median **0.6156**.

## BMW M3 GTR native control

The PAL `m3_gtr_alms_01` stock equipment selects BRAKE row **2367**, with the three relevant bytes `3c 26 3c`. Its front and rear TIRESIZE rows **780** and **870** contain `07 00 b4 36` and `08 00 b4 36`. The corresponding original American stock constructor was run in a controlled normal-road context using the pinned upstream Play! R5900 JIT, with an independent opcode-interpreter comparison of the initialized CarData. All 4,352 CarData bytes agreed. The native result at `0x1010–0x101b` is `ff bf b7 45 fe bf 68 45 ff bf b7 45`, giving **5879.999512 / 3723.999512 / 5879.999512 N·m**. The extracted torque gains match these bytes exactly. The native radii at `0x2c4–0x2cb` are `5c 6d a5 3e d5 56 ac 3e`, giving **0.3230999708 / 0.3365999758 m**. They agree within 0.1 µm with the stock nominal extraction, **0.3231 / 0.3366 m**. [Pinned Play! emulator revision](https://github.com/jpd002/Play-/commit/1f27232772e484bfb79364b751b84f41f4c87481)

The American executable capture identifies its target by SHA-256 `e0db8fec04eec28594c9d6946567d0bd7c6b1b50177427204e054fa34fcf7804`. Expanded equipment SHA-256 is `cf842a38d73103304e2da2b9316e099adf0ea85ab6411e7118189b3bcae88bdf`. Initialized CarData SHA-256 is `572905793b61abb6a71810c4bc2e021520796d1686418fe25645befe1cac278e`. The bytes above are the portable numeric receipt. They cover a cross-region stock control under the captured initialization conditions.

## Transfer limits

The solver converts the per-wheel torques into nominal axle ceilings with `2 × torque / matching radius`. The ratio of front to total service capacity supplies the initial front share of the request. The normalized request retains the common **1.65 × vehicle weight** gain at full pedal. The existing friction ellipse still allocates usable longitudinal and lateral force. The parking-brake request retains its base gain with a donor ceiling, and the speed limiter retains its existing distribution when it governs. [Implementation and fleet validation](braking-validation.md#stock-gt4-brake-hardware-and-a-normalized-pedal)

The direct experiment multiplied the donor's full force gain by the pedal value. It changed full-pedal stops by less than **0.007 ft** across the Ford GT, Acura NSX and E46 M3 controls at 60, 70 and 100 mph. The 2005 Ford GT's simulated 70–0 mph result stayed near **158.82 ft** against the published **173 ft**. At a fixed 30% pedal, direct transfer shortened the Ford's simulated 70-mph stop from **270.09 to 190.05 ft**. In a separate dry race-entry test, from 15 m/s at 30% pedal, the Ford ended the 0.5 s window at **12.076 m/s** with the baseline and normalized split and **10.824 m/s** with direct transfer. The independent road tests lack a matching partial-pedal trace. The normalized split therefore uses the donor hardware capacities while retaining the previous total pedal scale. [Ford road test](https://www.caranddriver.com/reviews/comparison-test/a15385739/aston-martin-db9-vs-ferrari-f430-ford-gt-lamborghini-gallardo-m-b-sl65-amg-porsche-911-turbo-s-cabriolet-comparison-tests/) · [Brake validation and additional physical controls](braking-validation.md)

The game also supplies a static steering-command cap in STEER byte 37, expanded to `0x28` and converted into radians at CarData `0x54`. It is **40° for 728 cars**, **38°** for the Toyota MTRC and **8°** for the Auto Union streamliner. The original controller also applies a speed-dependent command curve before individual-wheel mapping. Against five manufacturer turning-diameter controls, the shared 40° static cap increased approximate tire-center swept-diameter MAE from **1.598 to 2.209 m** and regressed four of five models. The geometry check used original wheelbase `L` and front track `t`, with tire-center diameter `2 × hypot(L, L / tan(angle) + t / 2)`. Published curb measurement conventions and actual tire width limit exact equivalence. The donor cap remains outside the physical steering profiles. [Ford GT brochure](https://autocatalogarchive.com/wp-content/uploads/2016/09/Ford-GT-2005-USA.pdf#page=2) · [BMW E46 M3 specifications](https://www.press.bmwgroup.com/italy/article/attachment/T0082320IT/125300#page=10) · [Honda NSX Type R specifications](https://www.honda.co.jp/factbook/auto/nsx-r/200205/11.html) · [Acura NSX specifications](https://acuranews.com/en-US/releases/1991-acura-nsx-specifications) · [Honda Civic Type R EP3 specifications](https://www.honda.co.jp/factbook/auto/civic-r/200110/08.html)

## Reproduction

Run the following from the repository root. The bulk regeneration requires the pinned sibling `carmodels` extraction. Supply `--carmodels PATH` if it lives elsewhere. The decoded PAL BRAKE and TIRESIZE tables have SHA-256 hashes `241fe87a5c75eed51d95824da4029a98c1ea3adb10e2658350b2f551ed6c2806` and `f8e1ca96085bb469fde3dbc6e5f27483499414510a6f031243a7c7873bfc39bc`, respectively.

```sh
python3 -B tools/carmodels/extract_gt_stock.py --output /tmp/frankenrace-gt-stock.json
cmp assets/gt_stock.json /tmp/frankenrace-gt-stock.json
```

This check replays the decoded BMW control and validates field coverage using only tracked files and Python's standard library. It compares a portable subset of the captured native result without executing the game.

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools/carmodels python3 - <<'PY'
import json
import struct
from pathlib import Path
from extract_gt_stock import gt4_brake_torque, gt4_tire_radius

stock = json.loads(Path("assets/gt_stock.json").read_text())
torque_fields = ("front_brake_torque_nm", "rear_brake_torque_nm", "handbrake_torque_nm")
radius_fields = ("front_tire_radius_m", "rear_tire_radius_m")
bmw = stock["gran-turismo-4/gt4_bmw_0003"]
torques = tuple(gt4_brake_torque(value) for value in bytes.fromhex("3c 26 3c"))
assert torques == tuple(bmw[field] for field in torque_fields)
assert struct.pack("<3f", *torques) == bytes.fromhex("ff bf b7 45 fe bf 68 45 ff bf b7 45")

native_radii = struct.unpack("<2f", bytes.fromhex("5c 6d a5 3e d5 56 ac 3e"))
for field, raw, expected in zip(radius_fields, ("07 00 b4 36", "08 00 b4 36"), native_radii):
    aspect, _, rim, width = bytes.fromhex(raw)
    radius = gt4_tire_radius({"aspect": aspect * 5, "rim_inches": rim / 10, "width_mm": width * 5})
    assert radius == bmw[field] and abs(radius - expected) < 1e-7

gt4 = {key: row for key, row in stock.items() if key.startswith("gran-turismo-4/")}
fields = set(torque_fields + radius_fields)
assert len(gt4) == 730
assert {key.rsplit("/", 1)[1] for key, row in gt4.items() if not fields <= row.keys()} == {
    "gt4_benz0001", "gt4_daih0017", "gt4_dmlr0001",
}
assert all(not (fields & row.keys()) or fields <= row.keys() for row in stock.values())
print("BMW original brake bytes, nominal radii and 727 GT4 brake profiles verified")
PY
```
