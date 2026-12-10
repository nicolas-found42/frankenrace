# Automotive Proving Ground Suspension Obstacle Courses & Integration Blueprint

**Date:** 2026-12-09  
**Purpose:** Primary-source engineering reference for procedural suspension-testing obstacle courses in FrankenRace's Proving Ground (`proving-ground/flat_pad`), reconciled against `frankenrace-sim` (`proving_ground.rs`, `chassis_suspension.rs`, `physics.rs`, `dynamics.rs`, `world_collider.rs`, `weekend.rs`).

**Citation Convention:** Published dimensions, speeds, spectral classes, and thresholds are cited to primary standards (ISO 8608, ISO 2631-1, SAE J2730, FHWA/ITE/NACTO), official proving ground technical docs (HORIBA MIRA, Millbrook, Applus+ IDIADA, Smithers), and foundational vehicle-dynamics literature (Gillespie). Synthesized engineering CAD parameters (e.g., lane widths, run-up lengths, compacted `~900 m x 900 m` pad coordinates) are explicitly tagged **`synthesized`**.

---

## 1. Taxonomy of Suspension-Testing Obstacle Courses

Proving ground surfaces are engineered to isolate distinct dynamic modes of the sprung body, unsprung corner mass, anti-roll bars, bump stops, and tire carcass:

| Mode / Subsystem Isolated | Canonical Proving Ground & Road Obstacles | Primary Physical Excitation Mechanism |
| :--- | :--- | :--- |
| **1.1 Heave & Ride Frequency (1.0–2.5 Hz) / Pitch Excitation** | Long-wave sinusoidal pitch undulations; Watts / sinusoidal / flat-top speed humps & tables; dip/crest swells; highway expansion joints | Long-wavelength ($\lambda \ge 3\text{ m}$) vertical displacement matching sprung-mass natural frequency ($1.0\text{--}1.5\text{ Hz}$ passenger; up to $\sim 2.5\text{ Hz}$ sport/stiff). Wheelbase filtering ($L / \lambda$) shifts response between pure heave ($L = k\lambda$) and pure pitch ($L = (k + 0.5)\lambda$). |
| **1.2 Wheel-Hop & Unsprung Mass (8–18 Hz) / High-Freq Damper Bleed** | Washboard / corrugated strips (symmetric & staggered); transverse cleats & sharp step-up/drop-off edges; milled/thermoplastic rumble strips; Belgian pavé / granite sett cobblestone | Short-wavelength ($\lambda \approx 0.1\text{--}1.0\text{ m}$) or sharp-edged step inputs with broad high-frequency spectral content exciting unsprung mass resonance ($\sim 10\text{ Hz}$ passenger baseline, $8\text{--}18\text{ Hz}$ range), testing high-speed damper bleed/cavitation and tire vertical compliance. |
| **1.3 Roll, Anti-Roll Bar & Warp / Cross-Axle Articulation** | Alternating/staggered moguls (frame-twist / twist ditch); asymmetric single-wheel bumps / one-sided cleats; alternating $180^\circ$ L/R phase-shifted sine-wave roll lanes; off-camber undulations | Left-right phase opposition ($180^\circ$ L/R) or diagonal cross-axle height offsets ($100\text{--}300\text{ mm}$) inducing roll moments, anti-roll bar torsional loading, chassis warp/twist, and cross-axle suspension travel limits. |
| **1.4 Bump-Stop / Jounce-Rebound / Impact Harshness** | Square-edge potholes (single-wheel & staggered); $45^\circ$ / $90^\circ$ kerb strikes (crawl to moderate speed); deep compression dips / drop slabs | High-amplitude, rapid vertical and longitudinal spindle impulses driving suspension travel into progressive jounce bumpers and testing rebound cavitation, pinch-shock resistance, and structural survivability. |
| **1.5 Combined Handling + Ride (Grip over Roughness)** | Mid-corner chatter bumps / apex cleats; uneven-surface braking lanes (washboard / pavé ABS); crested & cambered rough S-bends (e.g., HORIBA MIRA Pavé S-bend) | Simultaneous lateral ($a_y$) or longitudinal ($a_x$) tire slip with vertical normal-load oscillation ($\Delta F_z / F_{z0}$), exposing tire contact loss, camber/toe bump-steer kinematics, and ABS/ESC modulation over broken surfaces. |

---

## 2. Exact Metric Geometry, Profile Equations & Test Protocols

### 2.1 Excitation Frequency Math & Speed-Sweep Physics

For any periodic surface of spatial wavelength $\lambda$ ($\text{m}$) traversed at speed $v$ ($\text{m/s} = V_{\text{km/h}} / 3.6$), the temporal vertical excitation frequency $f$ ($\text{Hz}$) is:

$$f = \frac{v}{\lambda} = \frac{V_{\text{km/h}}}{3.6 \cdot \lambda}$$

Because a fixed physical lane has constant $\lambda$, varying test speed sweeps $f$ across vehicle resonance bands. Conversely, a **swept-wavelength ("chirp") strip** driven at constant speed sweeps $f$ continuously in one pass.

| Surface Geometry | $\lambda$ (m) | 15 km/h (4.17 m/s) | 30 km/h (8.33 m/s) | 50 km/h (13.89 m/s) | 80 km/h (22.22 m/s) | 100 km/h (27.78 m/s) | Dominant Mode Excited |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **Tight Washboard** | 0.60 | 6.94 Hz | **13.89 Hz** | 23.15 Hz | 37.04 Hz | 46.30 Hz | Wheel hop (15–35 km/h); harshness (>50 km/h) |
| **Standard Washboard** | 0.75 | 5.56 Hz | **11.11 Hz** | **18.52 Hz** | 29.63 Hz | 37.04 Hz | Peak wheel hop at 25–40 km/h (9.3–14.8 Hz) |
| **Coarse Chatter** | 1.00 | 4.17 Hz | 8.33 Hz | **13.89 Hz** | 22.22 Hz | 27.78 Hz | Wheel hop (30–55 km/h) |
| **Short Pitch / Speed Hump Train** | 3.70 | **1.13 Hz** | **2.25 Hz** | 3.75 Hz | 6.01 Hz | 7.51 Hz | Body bounce / pitch at 15–35 km/h |
| **Medium Pitch Undulation** | 6.00 | 0.69 Hz | **1.39 Hz** | **2.31 Hz** | 3.70 Hz | 4.63 Hz | Primary ride (25–50 km/h) |
| **Highway Long-Wave Swell** | 12.00 | 0.35 Hz | 0.69 Hz | **1.16 Hz** | **1.85 Hz** | **2.31 Hz** | Highway primary bounce / pitch (50–100 km/h) |

*Wheelbase filtering note:* For a typical street-car wheelbase $L \approx 2.6\text{--}2.75\text{ m}$ (e.g., GT4 `BMW M3 '04` = $2.731\text{ m}$ in [catalog.json](file:///Users/nicolas/Documents/github/frankenrace/assets/cars/catalog.json)), $\lambda \approx 5.5\text{ m}$ places front and rear axles $180^\circ$ out of phase ($L \approx 0.5\lambda$, pure **pitch**), whereas $\lambda \approx 2.75\text{ m}$ places front and rear axles in phase ($L \approx 1.0\lambda$, pure **heave**).

### 2.2 Detailed Specifications by Obstacle Type (Primary Sources)

#### A. Speed Humps, Speed Tables & Sinusoidal Pitch Waves
- **Watts (Parabolic) Speed Hump** — ITE / FHWA / NACTO standard ([NACTO](https://nacto.org/publication/urban-street-design-guide/street-design-elements/vertical-speed-control-elements/speed-hump/), [FHWA Traffic Calming](https://highways.dot.gov/safety/speed-management/traffic-calming-eprimer/module-3-part-2)):
  - Length along travel: **$3.66\text{ m}$ ($12\text{ ft}$, typically $3.7\text{ m}$)**; general range **$3.7\text{--}4.3\text{ m}$ ($12\text{--}14\text{ ft}$)**.
  - Height: **$75\text{--}90\text{ mm}$ ($3.0\text{--}3.5\text{ in}$)**; classic Watts peak = **$75\text{ mm}$**.
  - Profile: $z(x) = H \left[1 - \left(\frac{2x - L}{L}\right)^2\right]$, $0 \le x \le L$.
  - Design speed: **$25\text{--}30\text{ km/h}$ ($15\text{--}20\text{ mph}$)** ($1.88\text{--}2.25\text{ Hz}$ on $3.7\text{ m}$).
- **Sinusoidal Speed Hump** — ITE / FHWA municipal profile:
  - Length / height: **$3.7\text{--}4.3\text{ m}$**, **$75\text{ mm}$** apex height.
  - Raised-cosine (haversine) equation ($dz/dx = 0$ at $x = 0, L$):
    $$z(x) = \frac{H}{2}\left(1 - \cos\left(\frac{2\pi x}{L}\right)\right) = H \sin^2\left(\frac{\pi x}{L}\right), \quad 0 \le x \le L$$
- **Flat-Top Speed Table** — FHWA / ITE standard:
  - Total length: **$6.7\text{ m}$ ($22\text{ ft}$)** = two **$1.83\text{ m}$ ($6\text{ ft}$)** ramps + **$3.05\text{ m}$ ($10\text{ ft}$)** flat plateau; height **$76\text{--}100\text{ mm}$ ($3\text{--}4\text{ in}$)**.
- **Long-Wave Pitch Undulations** — HORIBA MIRA / TRC Ohio / OEM durability literature ([HORIBA MIRA Proving Ground](https://www.horiba-mira.com/facilities/proving-ground/), [Review](https://www.researchgate.net/publication/275955342_Proving_ground_test_tracks_and_road_profiles)):
  - Wavelengths **$\lambda = 3.0\text{--}15.0+\text{ m}$** (HORIBA MIRA long-wave pitching section uses **6 sinusoidal bumps**); peak-to-valley amplitudes **$40\text{--}100+\text{ mm}$**; test speeds **$20\text{--}80\text{ km/h}$**.
  - Lane width & course length (`synthesized`): **$4.0\text{ m}$** lane width, **$60\text{--}120\text{ m}$** active wave train + **$40\text{ m}$** flat entry/exit pads.

#### B. Washboard / Corrugated Strips, Rumble Strips, Cleats & Belgian Pavé
- **Washboard / Corrugations:**
  - Wavelength **$\lambda = 500\text{--}1,000\text{ mm}$ ($0.5\text{--}1.0\text{ m}$)**, peak-to-valley amplitude **$20\text{--}50\text{ mm}$** ($z(x) = \frac{A_{\text{pp}}}{2}[1 - \cos(2\pi x/\lambda)]$).
  - Test speeds: **$25\text{--}60\text{ km/h}$** ($f = 7\text{--}33\text{ Hz}$, sweeping through $8\text{--}18\text{ Hz}$ wheel-hop resonance).
  - Course length (`synthesized`): **$45\text{ m}$** per frequency band ($\ge 45$ cycles at $\lambda \le 1\text{ m}$).
- **Transverse Cleats / Sharp Steps** — SAE J2730 / Proving Ground Harshness ([SAE J2730](https://www.sae.org/standards/content/j2730_201809/), [Smithers](https://www.smithers.com/services/automotive/tire-and-wheel-testing/ride-and-handling)):
  - SAE J2730 rectangular cleat sizes: heights **$10\text{--}20\text{ mm}$**; cross-sections **$10 \times 20\text{ mm}$**, **$20 \times 20\text{ mm}$**, or **$10 \times 50\text{ mm}$**, perpendicular ($90^\circ$) or inclined ($45^\circ / 60^\circ$).
  - Proving ground harshness/durability cleats: **$6.35\text{ mm}$ ($0.25\text{ in}$)** and **$12.7\text{ mm}$ ($0.5\text{ in}$)** rounded/semi-circular strips up to **$25.4\text{ mm}$ ($1.0\text{ in}$)** square-edge cleats at **$20\text{--}100\text{ km/h}$**.
- **Rumble Strips (FHWA Standard)** ([FHWA Rumble Strips](https://highways.dot.gov/safety/rumbled-strips)):
  - Milled recess: **$300\text{ mm}$ ($12\text{ in}$)** standard transverse width (range $127\text{--}406\text{ mm}$), **$13\text{ mm}$ ($0.5\text{ in}$)** depth.
  - Raised transverse work-zone strips: **$6\text{--}20\text{ mm}$ ($0.25\text{--}0.81\text{ in}$)** height.
- **Belgian Pavé / Granite Setts:**
  - Block geometry: granite setts typically **$100\text{--}200\text{ mm}$** plan dimensions with multi-centimeter vertical unevenness.
  - Facility benchmarks: [Millbrook Proving Ground](https://www.millbrook.co.uk/) Pavé = **$1.45\text{ km}$** ($30\text{--}50\text{ mph}$ / $48\text{--}80\text{ km/h}$); [HORIBA MIRA](https://www.horiba-mira.com/facilities/proving-ground/) Pavé = **$2.22\text{ km}$** across 3 straights + a **$220\text{ m}$ S-bend**; durability target speeds **$30\text{ km/h}$** (structural twist) and **$50\text{--}60\text{ km/h}$** (shock energy).
- **ISO 8608:2016 Stochastic Rough-Road Classes:**  
  $G_d(n) = G_d(n_0)(n/n_0)^{-w}$ with $n_0 = 0.1\text{ cycles/m}$, $w = 2$:
  - Class A (Very good): $G_d(n_0) = 16 \times 10^{-6}\text{ m}^3$
  - Class B (Good): $64 \times 10^{-6}\text{ m}^3$
  - Class C (Average): $256 \times 10^{-6}\text{ m}^3$
  - Class D (Poor): $1,024 \times 10^{-6}\text{ m}^3$
  - Class E (Very poor): $4,096 \times 10^{-6}\text{ m}^3$
  - Class F (Unpaved/gravel): $16,384 \times 10^{-6}\text{ m}^3$
  - Class G / H (Rough earth / boulder): $65,536$ / $262,144 \times 10^{-6}\text{ m}^3$

#### C. Twist Ditch / Frame Twister & Asymmetric Roll Obstacles
- **Chassis Twist / Staggered Moguls:**
  - Vertical differential wheel travel: **$100\text{--}300\text{ mm}$** ($100\text{--}180\text{ mm}$ passenger street cars; up to $300\text{ mm}$ SUV/off-road).
  - Profile (`synthesized`): left track $z_L(x) = \frac{H}{2}[1 - \cos(2\pi x/\lambda)]$, right track $180^\circ$ out of phase $z_R(x) = \frac{H}{2}[1 + \cos(2\pi x/\lambda)]$ ($\lambda = 4.0\text{--}5.0\text{ m}$), traversed at crawl **$5\text{--}15\text{ km/h}$**.
- **Alternating Roll Sine-Wave Lane (`synthesized`):**
  - $H = 60\text{--}80\text{ mm}$, $\lambda = 6.0\text{ m}$, $180^\circ$ L/R phase offset, speed **$25\text{--}50\text{ km/h}$** ($1.16\text{--}2.31\text{ Hz}$ roll excitation).

#### D. Square-Edge Potholes, Kerb Strikes & Drop Slabs
- **Square-Edge Potholes:**
  - Ride/durability potholes: **$12.7\text{--}25.4\text{ mm}$ ($0.5\text{--}1.0\text{ in}$)** depth ([Smithers](https://www.smithers.com/services/automotive/tire-and-wheel-testing/ride-and-handling)).
  - Structural abuse / misuse potholes: **$100\text{--}150\text{ mm}$** depth at **$30\text{--}50\text{ km/h}$** ([Applus+ IDIADA](https://www.applusidiada.com/global/en/what-we-do/proving-ground-and-tracks/tracks)).
  - Plan dimensions (`synthesized`): **$0.80\text{ m}$** longitudinal $\times$ **$0.70\text{ m}$** lateral so the tire drops cleanly to the bottom before impacting the vertical exit wall.
- **Kerb Strikes:**
  - Vertical step heights: **$100\text{--}150\text{ mm}$** civil curb height ([Applus+ IDIADA Misuse Area](https://www.applusidiada.com/global/en/what-we-do/proving-ground-and-tracks/tracks) spans **$100\text{--}300\text{ mm}$**), tested at **$90^\circ$** perpendicular and **$45^\circ$** oblique approach angles from crawl up to **$30\text{--}50\text{ km/h}$**.

---

## 3. Pass/Fail & Diagnostic Telemetry Metrics

### 3.1 Standards & Equations
- **ISO 2631-1 Whole-Body Vibration:**
  - Weighted RMS vertical acceleration: $a_w = \left[\frac{1}{T}\int_0^T a_w^2(t)\,dt\right]^{1/2}\;(\text{m/s}^2)$.
  - **Vibration Dose Value (VDV):** $\text{VDV} = \left[\int_0^T a_w^4(t)\,dt\right]^{1/4}\;(\text{m/s}^{1.75})$. When Crest Factor $\max|a_w(t)| / a_{w,\text{RMS}} > 9$, ISO 2631-1 requires VDV instead of RMS.
  - **ISO 2631-1 Annex C Comfort Bands ($a_w$):** $< 0.315$ Not uncomfortable; $0.315\text{--}0.63$ A little; $0.5\text{--}1.0$ Fairly; $0.8\text{--}1.6$ Uncomfortable; $1.25\text{--}2.5$ Very; $> 2.0\text{ m/s}^2$ Extremely uncomfortable.
  - **EU 2002/44/EC / ISO 2631-1 Daily Health Limits (VDV):** Action Value = **$9.1\text{ m/s}^{1.75}$**; Exposure Limit = **$17\text{ m/s}^{1.75}$**.
- **Gillespie Ride Damping Ratio ($\zeta$):** $\delta = \ln(x_1 / x_2)$, $\zeta = \delta / \sqrt{4\pi^2 + \delta^2}$ (passenger target $\zeta \approx 0.20\text{--}0.30$ at $f_n \approx 1.0\text{--}1.5\text{ Hz}$; performance/race $\zeta \approx 0.50\text{--}0.70+$).
- **Tire Contact & Wheel-Hop:** Normalized load variation $\sigma_{F_z} / F_{z0}$, peak $\Delta F_z / F_{z0}$ (lift-off when $F_{z,i} = 0$), tire contact loss %, and $8\text{--}18\text{ Hz}$ vertical wheel-load / spindle PSD peak.

### 3.2 Obstacle-Specific Diagnostic Criteria

| Obstacle Class | Primary Telemetry Channels / KPIs | Pass/Fail & Engineering Targets (`synthesized` unless cited) |
| :--- | :--- | :--- |
| **Speed Hump / Pitch Waves** | Settling time ($2\text{--}5\%$ band), overshoot, $\zeta$, $\theta_{\max}$, bump-stop contact | Street car $\zeta \in [0.20, 0.35]$ (Gillespie), $\le 1\text{--}2$ post-exit oscillations (`synthesized`), zero hard bump-stop bottoming at $25\text{--}30\text{ km/h}$, $a_w < 0.63\text{ m/s}^2$ steady waves (ISO 2631-1). |
| **Washboard / Rumble / Pavé** | Wheel-hop PSD ($8\text{--}18\text{ Hz}$), $\sigma_{F_z}/F_{z0}$, contact loss %, $a_w$ RMS | Tire contact loss $< 5\%$ street / $< 2\%$ performance (`synthesized`); $\sigma_{F_z}/F_{z0} < 0.30$ (`synthesized`). |
| **Twist Ditch / Roll Sine** | Corner differential travel $\Delta z_{\text{susp}}$, inside-tire lift count, $\phi_{\max}$ | Zero unintended inside-tire lift on moderate twist; clean cross-axle travel at $H = 160\text{ mm}$; symmetric L/R recovery (`synthesized`). |
| **Pothole / Kerb Strike** | Peak $a_z$ & $a_x$, VDV, Crest Factor, bump-stop contact ms | Progressive bump-stop engagement without sharp impulse spike; VDV $< 9.1\text{ m/s}^{1.75}$ per run (ISO 2631-1); wheel settles in $\le 1.5$ cycles (`synthesized`). |
| **Rough Cornering / Braking** | Braking distance delta vs. smooth baseline, ABS frequency, path drift $\Delta y$ | $< 15\%$ braking distance penalty on washboard/pavé vs. dry asphalt (`synthesized`); zero snap-oversteer from wheel-hop contact loss. |

---

## 4. First-Party FrankenRace Codebase Reconciliation & Integration Blueprint

### 4.1 Critical Gap Found During Codebase Audit (Must Fix Before Obstacles Test Real Suspension Physics)

Inspecting [physics.rs](file:///Users/nicolas/Documents/github/frankenrace/crates/frankenrace-sim/src/physics.rs#L385-L425), [dynamics.rs](file:///Users/nicolas/Documents/github/frankenrace/crates/frankenrace-sim/src/dynamics.rs#L659-L695), [chassis_suspension.rs](file:///Users/nicolas/Documents/github/frankenrace/crates/frankenrace-sim/src/chassis_suspension.rs#L280-L395), and [weekend.rs](file:///Users/nicolas/Documents/github/frankenrace/crates/frankenrace-sim/src/weekend.rs#L1465-L1522) shows **why current road bumps only rattle pitch/roll weakly and produce `heave_m = 0` on bumps**:

1. `physics.rs` (`L396-L424`) **already queries `WorldCollider::sample_ground` at all 4 wheel coordinates `[FL, FR, RL, RR]`** in Free Roam (`wheel_body_positions(...)`), **but discards `hit.height_m`**. Instead, `physics.rs:409-416` fabricates a synthetic sine ripple `wave = (wx_m * 3.1 + wy_m * 2.7).sin()` scaled by `hit.surface.bump_amp_m`.
2. `dynamics.rs` (`L660-L688`) feeds `curb_bump_mps2` into `curb_pitch_ax = front_bump - rear_bump` and `curb_roll_ay = right_bump - left_bump`, leaving **`total_aero` as the only input to the heave oscillator** in `chassis_suspension.rs:371-379`! Consequently:
   - Symmetric obstacles (`FL == FR`, such as a speed hump or symmetric washboard) cannot excite vertical heave at all (`heave_m == 0.000 m`, as observed in our Proving Ground `curb_jump_bump` Lab runs).
   - Wheel-hop / unsprung mass compliance ($8\text{--}18\text{ Hz}$), corner suspension travel limits on individual potholes/twist-ditches, and airborne tire contact loss ($F_{z,i} = 0$) from crest/ramp jumps are not coupled to per-wheel `WorldCollider` heights `z_road[4]`.
3. `weekend.rs` (`L1471-L1485`) snaps `car.elev_m = hit.height_m` purely from the car-center `(x_m, z_m)` ground hit.

#### Required Physics Coupling Upgrade (Before/Alongside Building the Obstacle Courses)
1. **Store per-wheel road heights `road_height_m: f64`** inside `CornerSurface` (`dynamics.rs:300`) directly from `hit.height_m` in `physics.rs:401-424` (relative to car-center mean road plane so flat hills keep steady normal loads).
2. **Add road-displacement excitation to `chassis_suspension::step_suspension_and_loads_detailed`**:
   - Compute wheel-plane heave residual $z_{\text{road,heave}}$, pitch gradient $\theta_{\text{road}}$, roll gradient $\phi_{\text{road}}$, and diagonal cross-axle warp $\Delta z_{\text{warp}} = \frac{1}{4}(z_{FL} - z_{FR} - z_{RL} + z_{RR})$ from `z_road[4]` and finite-difference `z_road_dot[4]`.
   - Excite sprung heave, pitch, roll, and per-corner wheel loads via spring rate $k_i \Delta z_i + c_i \Delta \dot{z}_i$ plus warp stiffness `(k_roll_f, k_roll_r)`, clamping $F_{z,i} \ge 0$ so inside/dropped wheels genuinely unload to `0 N` (wheel lift-off in Twist Ditch & Pot Holes) and trigger `bump_stop_hit` / `airborne` Lab events.
3. **Add optional 4-corner unsprung mass / tire vertical spring state** (`m_unsprung ~ 35-45 kg`, `k_tire ~ 180,000-240,000 N/m`) if true $10\text{--}15\text{ Hz}$ washboard wheel-hop resonance is needed cleanly without stiffening the $120\text{ Hz}$ integrator (substepped or implicit 2-DOF quarter-car per corner).

### 4.2 Corrections to Initial Research Draft (Reconciled Against Repo Geometry & Limits)
1. **Belgian Pavé Triangle Budget vs. `WorldCollider` (`CELL_SIZE_M = 16.0`):** Modeling a `140 m × 4.5 m` pavé strip as individual `150 mm × 150 mm` 3D quads (~28,000 quads / 56,000 triangles) would bloat `WorldCollider` cell lists and collision queries. **Correction:** Keep `WorldCollider` ground quads macro-scaled (step $\Delta x \ge 0.10\text{ m}$ on short washboards, exact edges for cleats/potholes/kerbs) and generate Belgian pavé / ISO Class E–F cobblestone height jitter deterministically in `physics.rs` from a multi-octave spatial hash of `(wx_m, wy_m)` over a dedicated surface ID (`id: 1` cobblestone / `bump_amp_m`), backed by a painted visual texture/checker quad strip at `1.0–2.0 m` resolution.
2. **Existing Twist Ditch Oversize in `proving_ground.rs` (`L626-L657`):** `proving_ground.rs` currently places a `90 m × 90 m` Twist Ditch (`X in [-265, -175], Z in [-85, +5]`) using `15 m` long × `45 m` wide ramps (`0.22 m` peak across `45 m` width = only `0.28°` roll slope!). **Correction:** A real car's track width is `1.45–1.65 m`, so staggered left/right moguls must have left/right halves split cleanly down the **lane centerline** (~`2.0 m` half-lane width, `4.0 m` total width) with `λ = 4.5 m` longitudinal steps (`Δx <= 0.45 m`) so left and right wheels actually sit on opposite heights.
3. **Proving Ground Coordinate Reconciliation:** Verified against `overlaps_special_zone` (`proving_ground.rs:267-296`) and Zones 5–13 (`L501-L725`):
   - **Occupied interior regions:**
     - Skidpad rings: `(-280, -280), R <= 60.5` → `X in [-341, -219], Z in [-341, -219]`
     - Friction Matrix: `X in [-32, +32], Z in [-292, -188]`
     - Wet Basalt Pad: `X in [112, 208], Z in [-308, -212]`
     - Aquaplaning Curve: `X in [100, 220], Z in [-190, -110]`
     - Old Twist Ditch: `X in [-265, -175], Z in [-85, +5]`
     - Parallel Gradient Hills: `X in [370, 480], Z in [-110, +90]`
     - Banked Bowl: `(-180, +180), R in [55, 145]` → `X in [-325, -35], Z in [+35, +325]`
     - Jersey Alley: `X ~ 0, Z in [+60, +160]`
     - 3-Level Spiral Garage: `(+220, +180), R <= 36` → `X in [+184, +256], Z in [+144, +216]`
   - Notice an **overlap in the researcher's generic sketch** if dropped blindly at center: it would collide with Friction Matrix, Wet Basalt, Jersey Alley, Banked Bowl, or Spiral Garage. Placing the 3 courses in the **open interior corridors** gives zero overlap with every existing zone and perimeter straight (`±490 m` interior bound):

| Course | Verified Non-Overlapping Coordinates | Occupied Footprint | Closest Existing Zone Margin |
| :--- | :--- | :--- | :--- |
| **Course A: Ride & Resonance Straight** (4 parallel `4.5 m` lanes + shoulders + `80 m` run-up/out) | `X in [-290, +290]`, `Z in [-465, -425]` (South corridor) | `580 m × 40 m` (`420 m` core + aprons) | `≥ 84 m` clear of Skidpad (`Z = -341`), Wet Basalt (`Z = -308`), and South perimeter road (`Z <= -490`) |
| **Course B: Low-Speed Articulation & Impact Loop** (replaces oversized old Twist Ditch) | `X in [-350, -170]`, `Z in [-135, -35]` (West-Mid corridor) | `180 m × 100 m` oval (`5.0 m` lane) | `≥ 84 m` clear of Skidpad (`Z = -219`) and `≥ 70 m` clear of Banked Bowl (`Z = +35`) |
| **Course C: High-Speed Rough-Road Handling Circuit** (`~980 m` lap, `8.0 m` width) | `X in [-10, +390]`, `Z in [+260, +440]` (North-East corridor) | `400 m × 180 m` circuit | `≥ 25 m` clear of Banked Bowl (`X = -35`), `≥ 44 m` clear of Spiral Garage (`Z = +216`), `≥ 50 m` clear of North perimeter road (`Z >= +490`) |

### 4.3 Proposed Procedural Obstacle Meshes (`WorldCollider` Triangle Constraints)

Every procedural surface triangle in `proving_ground.rs` must stay well under ~`10 m` span (optimal for `WorldCollider::CELL_SIZE_M = 16.0` and triangle count):
- **Course A Lane A1 (Pitch & Chirp, `Z in [-462, -457.5]`):**
  - `X = -210..-150`: 10-cycle haversine pitch train ($\lambda = 6.0\text{ m}$, $H = 75\text{ mm}$, step $\Delta x = 0.5\text{ m}$ -> 120 quads).
  - `X = -120..0`: $120\text{ m}$ chirp ($\lambda(x)$ smoothly tapering $8.0\text{ m} \to 0.6\text{ m}$, $A_{\text{pp}} = 30\text{ mm}$, adaptive $\Delta x = \min(0.25, \lambda(x)/10)$).
- **Course A Lane A2 (Wheel-Hop Washboard, `Z in [-454.5, -450]`):**
  - `X = -210..-165`: symmetric washboard ($\lambda = 0.75\text{ m}$, $A_{\text{pp}} = 30\text{ mm}$, step $\Delta x = 0.075\text{ m}$ -> 600 quads).
  - `X = -135..-90`: staggered $180^\circ$ L/R washboard (split along lane center $Z = -452.25$, $\lambda = 1.0\text{ m}$, $A_{\text{pp}} = 35\text{ mm}$, step $\Delta x = 0.10\text{ m}$ -> 900 quads).
- **Course A Lane A3 (Speed Humps & Cleats, `Z in [-447, -442.5]`):**
  - $3.7\text{ m}$ Watts hump ($H = 75\text{ mm}$), $3.7\text{ m}$ haversine hump ($H = 75\text{ mm}$), $6.7\text{ m}$ speed table ($H = 90\text{ mm}$), plus 4 SAE J2730 cleats ($20 \times 20\text{ mm}$ at $90^\circ$ and $45^\circ$).
- **Course A Lane A4 (Belgian Pavé & ABS Brake Box, `Z in [-439.5, -435]`):**
  - `X = -210..-70`: `140 m` cobblestone surface strip (`id: 1`, `bump_amp_m` / ISO 8608 Class E/F spatial-hash excitation) followed by a `50 m` smooth asphalt brake box (`X = -70..-20`).
- **Course B (Low-Speed Articulation & Impact Loop, `X in [-350, -170], Z in [-135, -35]`):**
  - **North leg (`Z = -40`, heading `-X`):** `45 m` staggered mogul Twist Ditch (`λ = 4.5 m`, `H = 160 mm`, split down lane centerline `Z = -40` into left `[-42.5, -40.0]` and right `[-40.0, -37.5]`).
  - **West/South legs:** Alternating single-wheel $25\text{ mm}$ cleats + 3 square-edge potholes (`0.80 m × 0.70 m`: two $25\text{ mm}$, one $100\text{ mm}$ with lateral bypass) + raised $125\text{ mm}$ kerb slab approached at $45^\circ$ and $90^\circ$.
- **Course C (High-Speed Rough-Road Handling Circuit, `X in [-10, +390], Z in [+260, +440]`):**
  - $R = 45\text{ m}$ Turn 1 with $3.5\text{ m}$ inner-apex radial chatter strips ($\lambda = 0.80\text{ m}$, $A_{\text{pp}} = 20\text{ mm}$).
  - $220\text{ m}$ crested/off-camber rough S-bend ($4\%$ adverse camber over $\lambda = 12\text{ m}$, $H = 120\text{ mm}$).
  - $50\text{ m}$ washboard braking zone ($\lambda = 0.75\text{ m}$, $A_{\text{pp}} = 25\text{ mm}$) entering Turn 2 ($R = 40\text{ m}$).

### 4.4 Proposed Physics Lab Scenarios & Static Spots (`lab_scenarios.rs` + `assets/lab/spots.json`)
- **Static Spots (Instant Reset & Free-Roam Testing):**
  1. `pg_ride_straight_entry` (`[-285, -452.25]`, heading `0°`): faces all 4 parallel Ride & Resonance lanes from the 80 m run-up pad.
  2. `pg_twist_ditch_entry` (`[-195, -40]`, heading `180°`): positioned 10 m ahead of the upgraded staggered `160 mm` Twist Ditch.
  3. `pg_pothole_kerb_entry` (`[-345, -110]`, heading `90°` / `0°`): ahead of the 25/100 mm square potholes & $45^\circ/90^\circ$ kerbs.
  4. `pg_rough_handling_entry` (`[+20, +270]`, heading `0°`): start/finish straight of Course C Rough-Road Circuit.
- **Scripted Scenarios (120 Hz Deterministic Closed/Open Loop):**
  1. `susp_chirp_sweep_60`: Closed-loop cruise control at $60\text{ km/h}$ down Course A Lane A1 ($8.0\text{ m} \to 0.6\text{ m}$ chirp, sweeping $2.08 \to 27.8\text{ Hz}$).
  2. `susp_washboard_35`: Constant $35\text{ km/h}$ down Lane A2 ($\lambda = 0.75\text{ m} \implies 13.0\text{ Hz}$ wheel hop + staggered L/R segment).
  3. `susp_speed_humps_30`: Constant $30\text{ km/h}$ over Watts hump, haversine hump, flat-top table, and SAE J2730 cleats on Lane A3 (extracts overshoot, $\zeta$, VDV, bump-stop hits).
  4. `susp_twist_ditch_10`: $10\text{ km/h}$ crawl across Course B Twist Ditch (logs max cross-axle differential travel & wheel lift-off `load == 0` ticks).
  5. `susp_washboard_brake_80`: Enter Course C Turn 2 $50\text{ m}$ corrugated braking zone at $80\text{ km/h}$ and apply ABS braking + turn-in.
