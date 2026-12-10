# Per-Car Physics Spec Sourcing Audit (1,262 Cars)

Roster breakdown (`assets/cars/catalog.json`): **730 GT4**, **339 GT1**, **94 MC3**, **64 MCLA**, **35 FR2** (total **1,262**).

---

## 1. Pipeline: Original Game Data -> Compiled JSON -> Runtime `RunningGear`

### Runtime overlay order (`crates/frankenrace-sim/src/vehicle.rs:474-614`)
`CarModelSpec::running_gear()` (`car_catalog.rs:117-121`) calls `RunningGear::for_model(car)`:
1. **Base defaults + MC3 handling prior** (`vehicle.rs:475-546`):
   - `assets/mc3_handling.json` (`mc3_handling.rs:9`) supplies exact `mass_kg`, `hp_base` -> `power_kw`, `opt_rpm` -> `power_rpm`, `max_rpm` -> `redline_rpm`, `num_gears` -> `gear_count` for 94 MC3 cars, and class-averaged defaults for all other games.
   - `assets/mc3_drivetrain.json` (`vehicle.rs:451-457,502-505`) supplies `front_drive_fraction` for 73 MC3 RWD/FWD cars.
   - `assets/prius_hybrid.json` (`vehicle.rs:508`) attaches `HybridEnvelope` for 2 GT4 Priuses.
   - All other fields initialize to hardcoded fallbacks (`front_weight = 0.52`, `cg_height_m = 0.50`, `final_drive = 3.70`, `tire_radius_m = 0.32`, `drag_area_m2 = 0.66 * width / 1.8`, `tire_mu = 1.0`, `steering_lock_rad = STEER_LIMIT_RAD (0.46)`, `suspension = None`, `tires = None`, `front_diff/rear_diff = Open`, `abs_enabled = [true, true]`, `yaw_inertia_scale = 1.0`).
2. **Overlay 1 — Donor layer** (`vehicle.rs:459-471,547-562`): `assets/gt_stock.json` + `assets/additional_stock.json`.
3. **Overlay 2 — Bulk qualified OEM/regulatory layer** (`vehicle.rs:443-449,547-562`): `assets/bulk_vehicle_specs.json`.
4. **Overlay 3 — Authored published layer** (`vehicle.rs:435-441,547-562`): `assets/vehicle_specs.json`.
5. **Post-overlay synthesis** (`vehicle.rs:563-613`): synthesizes missing `redline_rpm`, `torque_nm`, `torque_rpm`, geometric `gears`, `rear_track_m`, `reverse_ratio`, and defaults for `SuspensionSpec`, `TireSpec`, `drivetrain_inertia`.

### Extractors & Original Game Files vs Unwired Parameters on Disk

| Game | Extractor -> Asset | Original Source Files | Already Wired into `RunningGear` | Present on Disk / Extracted, **NOT** Wired |
|---|---|---|---|---|
| **GT4** (730) | `tools/carmodels/gt4_iso.py` -> `assets/gt4_iso_specs.json`; `extract_gt_stock.py` -> `assets/gt_stock.json` | `reference/gt4.iso` + PAL fallback `../carmodels/games/gran-turismo-4/...` | Chassis dims, mass, `front_weight`, `front_drive_fraction`, `torque_curve` (729), gears/CVT, `tire_mu`, `brake_force_caps_n` (727), `suspension` (727), `tires` (727), diffs (730), `awd_control` (166), `drivetrain_inertia` (730), `turbo` (261), `abs_enabled` (730), `active_wing_rear_area_m2` (8), `fan_downforce_n` (1) | `chassis.yaw_factor` (32 unique values), `aero.cd_pct` + `frontal_area_m2` (730), `steering_and_assists.steer_limit_deg` (730), `suspension.unsprung_mass_front/rear`, `suspension.ride_height_*_mm` (wired to `gt_stock.json` for 727 cars but unused at runtime in `chassis_suspension.rs`). 3 non-standard-wheel cars (`gt4_benz0001`, `gt4_daih0017`, `gt4_dmlr0001`) skip `suspension`/`tires`/`brakes`. |
| **GT1** (339) | `tools/carmodels/extract_gt_stock.py` -> `assets/gt_stock.json` | `../carmodels/games/gran-turismo/cars/_metadata/sections/*.bin` | 178 stock SPEC + 159 race bodies + 323 overhangs | Unparsed tables on disk: `33.bin` `SUSPENS`, `31.bin`/`32.bin` `STABILZ`, `16.bin` `BRAKE`, `17.bin` `BRKCTRL`, `34/36/37.bin` `TIRE*`, `35.bin` `TURBINE`, `18.bin` `CLUTCH`, `22.bin` `FLYWHEL`, `29.bin` `PRPSHFT`, native static axle load. |
| **MC3** (94) | `tools/mc3maps/extract_mc3_handling.py`, `extract_mc3_drivetrain.py`, `extract_additional_stock.py` | `reference/mc3.iso` + preview GLBs | `mass_kg`, `power_kw`, `power_rpm`, `redline_rpm`, `gear_count`, `front_drive_fraction` (73), render dims | `assets/mc3_handling.json` unwired fields: `brake_decel`, `drag`, `downforce`, `yaw_damp`, `turn_const`, `friction_mult`, `slide_friction`, `hb_rear_coef`, `top_mph_base/full`; `vehCarSim` binary `front_brake_coef`, `steer_scalar`, `ang_c_damp`, `reverse_mph`, `WheelFront`/`WheelBack`. |
| **MCLA** (64) | `extract_mcla_stock.py`, `extract_additional_stock.py` | MCLA Xbox 360 ISO `*.xct` + preview GLBs | 36 native base `mass_kg`, render wheelbase/tracks | Already decoded in `evidence/vehicle-sources/mcla-engine/receipt.json` (64) & `mcla-drivetrain/receipt.json` (64): `MaxHorsePower`, `IdleRPM`, `OptRPM`, `MaxRPM`, `DrivetrainType`, `NumGears`. |
| **FR2** (35) | `extract_additional_stock.py` (`fr2_profiles`) | `../carmodels/games/ford-racing-2/_shared/config/*.DAT;1` | `mass_kg`, `power_kw`, `wheelbase_m`, `front_drive_fraction`, `gear_count`, `gears`, `final_drive`, `redline_rpm` | Plain-text tables on disk: `CARSETUP.DAT;1`, `BODYDATA.DAT;1`, `BRAKDATA.DAT;1`, `ENGDATA.DAT;1`, `GEARDATA.DAT;1`, `TYREDATA.DAT;1`. |

---

## 2. Baseline Pre-Milestone-3 Field Coverage (1,262 Cars)

| `RunningGear` Field | Sourced | Est. | Fallback |
|---|---:|---:|---:|
| `wheelbase_m` | 1,262 | 0 | **0** |
| `mass_kg` | 1,252 | 2 | **8** |
| `power_kw` | 1,238 | 3 | **21** |
| `gear_count` | 1,228 | 0 | **34** |
| `rear_track_m` | 1,210 | 0 | **52** |
| `power_rpm` | 1,205 | 3 | **54** |
| `front_track_m` | 1,203 | 0 | **59** |
| `width_m` | 1,164 | 0 | **98** |
| `final_drive` | 1,148 | 2 | **112** |
| `gears` | 1,137 | 5 | **120** |
| `torque_nm` | 1,135 | 2 | **125** |
| `torque_rpm` | 1,132 | 2 | **128** |
| `front_drive_fraction` | 1,102 | 126 | **34** |
| `reverse_ratio` | 1,081 | 2 | **179** |
| `redline_rpm` | 1,027 | 4 | **231** |
| `length_m` | 1,005 | 0 | **257** |
| `front_overhang_fraction` | 935 | 0 | **327** |
| `height_m` | 916 | 0 | **346** |
| `torque_curve` | 887 | 2 | **373** |
| `front_weight` | 750 | 3 | **509** |
| `tire_radius_m` | 746 | 6 | **510** |
| `front_diff` / `rear_diff` | 730 | 0 / 1 | **532 / 531** |
| `drivetrain_inertia` | 730 | 0 | **532** |
| `abs_enabled` | 730 | 0 | **532** |
| `suspension` (incl. ride height) | 727 | 0 | **535** |
| `tires` | 727 | 1 | **534** |
| `brake_force_caps_n` | 727 | 0 | **535** |
| `cg_height_m` | 0 | 731 | **531** |
| `yaw_inertia_scale` | 0 | 730 | **532** |
| `turbo` | 261 | 0 | **1,001** |
| `awd_control` | 166 | 0 | **1,096** |
| `tire_mu` (non-1.0 override) | 161 | 1 | **1,100** |
| `steering_lock_rad` | 3 | 16 | **1,243** |
| `drag_area_m2` | 11 | 4 | **1,247** |

---

## 3. Post-Milestone-3 Pure Game-Derived State (1,262 / 1,262 Donor Coverage, Zero OEM Overrides)

Per Q34 ("use game derived car specs/dimensions, no more real world"), `RunningGear::for_model` (`crates/frankenrace-sim/src/vehicle.rs`) now applies ONLY game-derived sources:
1. Baked 3D mesh & catalog dimensions (`CarModelSpec::{length_m, width_m}`) + MC3 native handling prior (`assets/mc3_handling.json`: `mass_kg`, `hp_base`, `opt_rpm`, `max_rpm`, `num_gears`, `drag`, `downforce`, `brake_decel`, `friction_mult`, `yaw_damp`, `turn_const`) + MC3 drivetrain (`assets/mc3_drivetrain.json`) + `hybrid::for_catalog_id`.
2. Pure donor layer (`assets/gt_stock.json` + `assets/additional_stock.json`, covering all **1,262 / 1,262** catalog IDs).
3. `assets/bulk_vehicle_specs.json` and `assets/vehicle_specs.json` real-world OEM overrides are **no longer overlaid** at runtime or deferred to during extraction.
4. `ride_height_front_m` & `ride_height_rear_m` are wired into `chassis_suspension.rs` (dynamic heave/roll/pitch bump-stop clearances) and `dynamics.rs` (ground-effect aero downforce scaling).

Additional game tables extracted & wired in Milestone 3:
- **GT4 (730):** `aero.cd_pct * frontal_area_m2` -> `drag_area_m2`, `steering_and_assists.steer_limit_deg` -> `steering_lock_rad`, `chassis.yaw_factor` -> `yaw_inertia_scale`, `4ws` -> `rear_steering`, `electric_drive` on MTRC, plus `suspension`/`tires`/`brake_force_caps_n` for all 730 cars (previously 727).
- **GT1 (339):** `13.bin` native `front_weight` (`0x12`), spring rates (`0x70`/`0x7c`), tire dimensions/radii (`0x66..0x6b`), and compound `tire_mu` (`0x86`) for all 178 SPEC vehicles.
- **FR2 (35):** `TYREDATA.DAT;1` (`RADIUS`, `WIDTH`, `ROAD_MAGIC_GRIP_NUMBER`, `WET_MAGIC_GRIP_PERCENTAGE`), `BRAKDATA.DAT;1` (`BRAKE_MAX_FORCE`), `CARSETUP.DAT;1` (`SUSPENSION_MOE`, `SUSPENSION_DAMPING`, `ANTI_ROLLBAR_STIFFNESS`, `CAR_GROUND_CLEARANCE`), and `BODYDATA.DAT;1` (`:MASS WHEEL` front/rear tracks).
- **MCLA (64):** `evidence/vehicle-sources/mcla-engine/receipt.json` + `mcla-drivetrain/receipt.json` + `mcla-mass/receipt.json` + XRSC axle bones for all 64 vehicles without OEM skips.
- **MC3 (94):** native PCK wheelbases/tracks/overhangs without OEM skips + `mc3_handling.json` native `drag`, `downforce`, `brake_decel`, `friction_mult`, `yaw_damp`, `turn_const` wired into `RunningGear::for_model`.

### Post-Milestone-3 Field Coverage (1,262 Cars)

| `RunningGear` Field | Sourced | Est. | Fallback |
|---|---:|---:|---:|
| `length_m` | 1,262 | 0 | **0** |
| `width_m` | 1,262 | 0 | **0** |
| `wheelbase_m` | 1,261 | 0 | **1** |
| `mass_kg` | 1,260 | 0 | **2** |
| `front_drive_fraction` | 1,260 | 0 | **2** |
| `gear_count` | 1,257 | 0 | **5** |
| `power_kw` | 1,255 | 0 | **7** |
| `rear_track_m` | 1,232 | 0 | **30** |
| `front_track_m` | 1,231 | 0 | **31** |
| `power_rpm` | 1,220 | 0 | **42** |
| `final_drive` | 1,166 | 0 | **96** |
| `gears` | 1,163 | 0 | **99** |
| `reverse_ratio` | 1,116 | 0 | **146** |
| `redline_rpm` | 1,075 | 0 | **187** |
| `suspension` (incl. ride height) | 943 | 0 | **319** |
| `tires` | 943 | 0 | **319** |
| `tire_radius_m` | 943 | 0 | **319** |
| `front_overhang_fraction` | 936 | 0 | **326** |
| `front_weight` | 908 | 0 | **354** |
| `height_m` | 908 | 0 | **354** |
| `brake (caps_n / mc3 brake_decel)` | 859 | 0 | **403** |
| `drag_area_m2` | 824 | 0 | **438** |
| `steering_lock_rad` | 823 | 0 | **439** |
| `yaw_inertia_scale` | 94 | 730 | **438** |
| `cg_height_m` | 0 | 730 | **532** |
| `front_diff` / `drivetrain_inertia` / `abs_enabled` | 730 | 0 | **532** |
| `tire_mu` (non-1.0 / native) | 295 | 0 | **967** |
| `turbo` | 261 | 0 | **1,001** |
| `awd_control` | 166 | 0 | **1,096** |
