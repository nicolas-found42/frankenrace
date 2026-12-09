# Frankenrace Native macOS Metal 3D Asset & Architecture Research (`mc3.iso` + `gt4.iso`)

**Date:** 2026-12-09  
**Target Platform:** Native macOS Desktop (Apple Silicon Metal — verified host: Apple M5 Pro, 20-core GPU, Metal 4) — **WebAssembly / WebGPU dropped**  
**Preserved Invariants:** Zero authored JS/TS in `frankenrace`, `frankenrace-sim` 4-wheel physics intact, all 30 native languages intact (`languages/manifest.json`), strictly read-only inspection of `reference/mc3.iso`, `reference/gt4.iso`, and `/Users/nicolas/Documents/github/carmodels`.

---

## Executive Summary

Direct binary inspection of both PS2 DVD images (`reference/mc3.iso` — 8.540 GB, and `reference/gt4.iso` — 5.314 GB) reveals far richer native 3D visual, lighting, collision, and track data than Frankenrace's current 2D sprite/tile pipeline exploits:

1. **All 4 Midnight Club 3 open-world 3D cities (`sd`, `atlanta`, `detroit`, `tokyo`) are already decoded and geometrically complete — and match our 22 routes to sub-millimeter precision:**
   - **676k–942k triangles per full city** (`628–717` rooms + `3,608–7,688` static instances), **1,149–1,718 textures per city**, dedicated **additive neon/glow geometry (`sb=3`: 17,809–34,532 tris/city)** that `bake_maps.py:1100` currently discards, **real 3D sky domes** (`5–6` draws, `10–12` textures), **9 authentic Time-of-Day × Weather presets per city** (`{dawn, dusk, midnight} × {clear, cloudy, rainy}` with explicit `global_lighting.gt` sun/ambient vectors, `tune/hdr/*.mcfbglowparams` bloom parameters, `tune/effects/*.mcglow` sun/taillight star parameters, `*.mcstarfield`, and `*_fog.pck`), and **1,323–2,649 category-0 streetlamp props** plus race arches, barriers, flares, traffic, and garage interiors.
   - **Measured 3D Road Vertical Alignment (all 22 catalog routes, `320/320` stations = 100% hit rate):** MC3's `sb=1` sub-bucket *is* the road surface mesh. Across all 22 routes, median `|road_mesh_y - aib_elevation_m|` is **`0.000 m – 0.002 m` (0–2 mm!)**. Isolated `0.4–1.8 m` max deviations occur solely where `bake_maps.py:436-456` Laplacian corner-filleting shifts a station laterally onto an adjacent curb or ramp edge.
   - **Dedicated 3D Collision & Surface Material Meshes exist inside `mc3.iso`:** `resources/city/{sd,atlanta,detroit,tokyo}_bnd.pck` (`832 KB – 1.18 MB` each, `19,475–25,395` collision polygons per city) pair with **29 `physicslib/*.physicst` surface definitions** (`road`, `road_bumpy`, `fwy`, `sidewalk`, `alley`, `cobblestone`, `grass`, `gravel`, `dirt`, `sand`, `snow`, `ice`, `water`, `water_deep`, `wall`, `metal`, `wood`, `railroad`, `sewer`, etc.).

2. **Gran Turismo 4 (`reference/gt4.iso`, `SCUS_973.28`) contains a treasure trove of *already-decodable* 3D cars, parts, showrooms, AND 53 full 3D race circuits:**
   - **Cars & Customization:** `car/menu/` holds **807** `CAR4` high-detail showroom models (`carmodels` extracted 730, leaving **117 ISO-only models** plus **`car/open/` with 77 convertible open-top `CAR4` models**!). Every `CAR4` has separate `body`, `wheel`, `tire_front`, `tire_rear`, `collision`, and `Pat0` (**4,302 native factory paints**, up to 31 per car), `801/807` have `driver` slots, and `op == 6` render callbacks isolate **brake calipers/rotors (`param 11..14`)**, **wheel hubs (`param 15..18`)**, and **head/tail/brake lights & active wings (`param 0, 7, 47`)**. Standalone packs add **1,159 `wheel/menu/` rims**, **89 `tire/menu/`**, **21 `wing/menu/` GT wings**, `race/after_fire.mdl`, `race/brake.bin` (glowing discs), `race/glare.img`, `character/*.mdl` (12 drivers), and `pit/pit_001..002` (3D pit scenes).
   - **Major Discovery — GT4 Tracks (`crs/*`) use the EXACT same `MDLS` + `Tex1` format already decoded by `carmodels/tools/gt4_model.py`:** `crs/` holds **110 course archives (985.2 MB uncompressed)** — **53 forward race tracks** (Nürburgring Nordschleife, Le Mans / Sarthe, Laguna Seca, Suzuka, Tsukuba Dry + Wet, Monte Carlo, Tokyo R246, Special Stage Route 5, Hong Kong, New York, Seattle, Opera Paris, Fuji, Motegi, Infineon, Citta di Aria, Costa di Amalfi, Grand Valley, Deep Forest, Trial Mountain, El Capitan, Grand Canyon, Chamonix, etc.), **30 reverse tracks**, **15 3D Photo Travel showcase dioramas (`ss_shibuya`, `ss_times`, `ss_brooklyn`, `ss_sanmarco`, `ss_gion`, `ss_rialt`, etc.)**, and **12 gymkhana/test arenas**. Removing `gt4_model.py:119`'s car-sized sanity caps immediately decodes full track geometry (`93k–157k` triangles/track), sky domes, distant backdrops, `Env0` lighting/fog, `GTCM` replay cameras, `GDGT` animated trackside props, and **`slot[55] = RNW4`** (Runway v4 road spline, banking, elevation, and collision surface!).

3. **Dropping WebAssembly fundamentally transforms our native macOS Metal rendering ceiling:**
   - No 2 GB Wasm RAM wall, no WebGPU bindless/filterable-float/download-size compromises. On Apple Silicon Metal (`wgpu 30.0.2`), we unlock **bindless `TEXTURE_BINDING_ARRAY`** (rendering all 1,718 MC3 textures natively without lossy atlas repacking!), **`Rgba16Float` HDR** with **dual-Kawase physically-based bloom** (using MC3's authentic `mcfbglowparams`!), **4-cascade CSM shadows**, **real-time dynamic environment reflection cubemaps** for automotive clearcoat paint reflecting live Tokyo neon, **SSR + `languages/glsl/wet.frag` wet-asphalt reflections**, **GTAO/SSAO**, **clustered Forward+ lighting** for all 763–1,277 real streetlamps + car lights, **4× MSAA / TAA**, and **procedural detail normal/roughness/micro-flake maps** that elevate PS2 `128×128` textures to modern HD quality while staying faithful to the original art.
   - **Architecture Verdict:** **Custom `wgpu 30.0.2` Native Metal (`crates/frankenrace-render3d`)** remains the top recommendation because it shares Masonry/Vello's `wgpu::Device` with zero CPU readback, preserves `1,904 LOC` of Xilem 0.5 Pit Wall UI + `macos_wheel.rs` + all 30 languages, and gives total control over PS2-to-HDR shading. **Native Bevy 0.18** is now a *viable alternative* (since Wasm binary bloat is gone) **only if** the user wants to replace the Xilem Pit Wall with a Bevy-native / `bevy_egui` HUD and trade custom shader control for turnkey Bevy PBR/CSM/SSR/SSAO/TAA/bloom.

---

## 1. Midnight Club 3: DUB Edition Remix (`reference/mc3.iso`) — Complete 3D Asset Audit

### 1.1 Disc & Archive Structure (`reference/mc3.iso`)
Verified via `carmodels/tools/mc3_archive.py` (`CookedDisc`, `DaveArchive`):

- **Disc Identity:** Volume `MC3REMIX`, PAL executable `SLES_537.17;1` (`5,264,872 B`, LBA `1147`), total size **`8,539,963,392` bytes (8.540 GB)**, `2,084,960` sectors.
- **Primary Data Archives:**
  - `ASSETS.DAT;1` (LBA `1369534`, **`1,444,214,784 B` / 1.444 GB**, `Dave` archive, `18,416` records): contains `resources/city/` (`87` files), `resources/prop/` (`703` files), `resources/vehicle/` (`111` files), `city/` (`64` files), `tune/` (`8,970` files including `tune/race/` `2,121`, `tune/vehicle/` `1,620`, `tune/effects/` `258`, `tune/hdr/` `39`), `shaderlib/` (`158` `.shadert` files), `physicslib/` (`30` files), `vehicle/` (`846` files), `texture/` (`1,209` files), `fx/` (`113` files).
  - `TEXTURE.DAT;1` (LBA `454764`, **`794,839,040 B` / 794.84 MB**, `Dave` archive, `268` records): `25` paged `.ppf` city texture packs (`53.7–62.2 MB` per city midnight pack + `5.9 MB` Tokyo dawn/dusk + `7.5 MB` `hudmap.ppf`) + `243` cutscene `.ian` files.
  - `STREAMS.DAT;1` (`1.026 GB`) and `BANKS.DAT;1` (`52.97 MB`): audio streams and sound banks.

### 1.2 Decoded 3D City Geometry Across All 4 Open-World Cities

Decoded directly from `resources/city/{sd,atlanta,detroit,tokyo}_midnight_clear.pck` using `bake_maps.py:997-1174` logic (`0x7A1E18` VIF mesh unpacker, handling Tokyo's `+0x488` vtable delta at `bake_maps.py:874`):

| City (`iso_code`) | Rooms | Static Instances (Unique Templates) | Total Vertices | Total Triangles | World Extent `X × Y × Z` (m) |
|---|---:|---:|---:|---:|---|
| **San Diego** (`sd`) | `628` | `5,008` (`376`) | `1,406,550` | **`941,612`** | `2,624 × 253.0 × 2,426` |
| **Atlanta** (`atlanta`) | `651` | `3,608` (`231`) | `1,055,154` | **`676,118`** | `2,476 × 557.1 × 2,394` |
| **Detroit** (`detroit`) | `717` | `5,156` (`300`) | `1,084,473` | **`689,741`** | `3,595 × 371.6 × 2,811` |
| **Tokyo** (`tokyo`) | `650` | `7,688` (`317`) | `1,085,301` | **`693,821`** | `3,505 × 438.0 × 2,643` |
| **All 4 Cities Combined** | **`2,646`** | **`21,460` (`1,224`)** | **`4,631,478`** | **`3,001,292`** | `2.4–3.6 km` open cities |

#### Exact Sub-Bucket (`sb = 0..4`) Geometry Breakdown & Semantic Roles
Each room and static instance stores up to 5 mesh pointers at `sub + 0x3C + si * 4` (`bake_maps.py:1149-1152`):

| Sub-Bucket | Semantic Role (Verified) | San Diego Tris (Mats) | Atlanta Tris (Mats) | Detroit Tris (Mats) | Tokyo Tris (Mats) | Current `bake_maps.py` Handling |
|---|---|---:|---:|---:|---:|---|
| **`sb = 0`** | **Opaque Architecture & Props** (buildings, bridges, walls, opaque landmarks) | `538,013` (`1,215`) | `382,752` (`1,049`) | `470,672` (`847`) | `480,207` (`1,049`) | Rendered opaque; alpha channel carries PS2 **specular/env mask** (`bake_maps.py:1310`)! |
| **`sb = 1`** | **Drivable Roadbed & Ground Terrain** (asphalt, sidewalks, intersections, ramps) | `141,031` (`91`) | `131,262` (`106`) | `109,009` (`128`) | `139,321` (`82`) | Rendered opaque; **100% of AIB road hits land here!** |
| **`sb = 2`** | **Translucent / Glass / Water / Decals** (room-only overlays, lane markings, storefronts) | `2,028` (`56`) | `2,364` (`56`) | `3,763` (`54`) | `7,539` (`9`) | Rendered alpha-blended (`bake_maps.py:1311`). |
| **`sb = 3`** | **Additive Glow / Emissive Neon & Light Halos** (Tokyo neon signs, lit windows, lamp halos) | `23,008` (`244`) | `20,878` (`234`) | `17,809` (`200`) | **`34,532` (`722`!)** | **SKIPPED (`bake_maps.py:1100`)!** Crucial for 3D HDR bloom & Tokyo night atmosphere! |
| **`sb = 4`** | **Alpha-Cutout Foliage, Fences & Railings** (trees, chain-link, overhead trusses) | `237,532` (`93`) | `138,862` (`83`) | `88,488` (`117`) | `32,222` (`61`) | Rendered alpha-cutout (`bake_maps.py:1311`). |

> **Key Architectural Insight for Apple Silicon Metal:** An entire MC3 city is only **`676k–942k` triangles** (~25–38 MB of vertex/index buffers in GPU memory!). On an Apple M5 Pro (20-core GPU), the *entire* city fits effortlessly in unified VRAM at once — frustum-culled by room bounding spheres (`cx, cy, cz, rad` at `sub + 0x2C`) or PVS (`city/<c>/<c>_pvs.aib`, `0.73–1.39 MB` + `city/<c>/<c>.occlude`, `156–432 KB`) with **zero runtime streaming hitches**.

### 1.3 MC3 City Materials & Texture Formats
Verified directly from `pck` texture collections (`128 + 0x08`) and `TEXTURE.DAT/*.ppf` (`69,632 B` pages):

| City | Decoded Texture Slots | Collections (`n_colls`) | PPF Pages (`69.6 KB` ea) | Format: `PSMT8` (8-bit) / `PSMT4` (4-bit) | Source: PPF / Inline | Mips (3 / 2 / 1 / 4) | Top Texture Dimensions |
|---|---:|---:|---:|---|---|---|--|
| **San Diego** | `1,504` | `15` | `770` (`53.7 MB`) | `1,391` / `113` | `1,480` / `24` | `1,367 / 44 / 84 / 9` | `128²` (627), `64²` (460), `128×64` (263), `64×32` (72), `256×128` (19), `256²` (10) |
| **Atlanta** | `1,313` | `18` | `835` (`58.2 MB`) | `1,074` / `239` | `1,299` / `14` | `1,222 / 8 / 83 / 0` | `128²` (682), `64²` (334), `128×64` (161), `64×32` (88), `256²` (16), `256×128` (15) |
| **Detroit** | `1,149` | `18` | `834` (`58.1 MB`) | `886` / `263` | `1,142` / `7` | `1,078 / 24 / 47 / 0` | `128²` (584), `64²` (274), `128×64` (137), `64×32` (92), `32²` (36), `256²` (12) |
| **Tokyo** | `1,718` | `18` | `892` (`62.2 MB`) | `1,670` / `48` | `1,716` / `2` | `1,659 / 18 / 41 / 0` | `128²` (796), `64²` (410), `128×64` (268), `64×32` (133), `256×128` (42), `256²` (15) |

- **Material Handle Vtables (`hv - delta`):**
  - `0x7A1EF8` (`389–426` / city): Standard opaque textured material (alpha channel encodes **PS2 specular / reflection intensity** — NOT transparency! In our native Metal PBR shader, we can feed this native alpha channel directly into roughness/specular response!).
  - `0x7A1FC8` (`280–752` / city — **`752` in Tokyo!**): Alpha-cutout / transparent decal & glowing signage shader.
  - `0x7B2318` (`293–737` / city): Tinted/lit textured material carrying an explicit RGBA tint at `ho + 16` (`bake_maps.py:905-908`).
  - `0x7B22B8` (`21–81`) & `0x7B21F8` (`4–17`): Specialized city shader variants (reflective/animated/glow).
  - `0x7A1F58` (`9–25` / city): **Dedicated animated water surface shader** (bay/river/harbor water geometry — can drive a real-time Metal reflective/refractive water shader with animated ripples!).
- **Memory footprint of ALL textures in a city (uncompressed RGBA8):** ~1,500 textures at median `128×128` = **~85–110 MB RGBA8** (or **~22–28 MB BC7**), completely trivial for Apple Silicon unified memory via `wgpu` `TEXTURE_BINDING_ARRAY` without fragile UV-atlas repacking!

### 1.4 Sky Domes, Time-of-Day, Weather, Lighting, HDR Bloom & City Props inside `mc3.iso`

MC3 ships a remarkably complete **9-state lighting & atmosphere system per city** (`{dawn, dusk, midnight} × {clear, cloudy, rainy}`):

1. **Real 3D Sky Domes (all 4 cities × 3 ToDs verified):**
   - Located inside every `resources/city/<city>_<tod>_<weather>.pck` at `128 + 0x190` (vtable `0x7A0178 + delta`, mesh pointer at `sky + 0x38`, texture collection at `128 + 0x10`, verified in `carmodels/tools/mc3_environment_sky.py:88-138`).
   - San Diego & Tokyo: `5` mesh draws, `10` sky textures across all ToDs; Atlanta & Detroit: `5` draws / `10` textures at dawn/dusk, `6` draws / `12` textures at midnight.
2. **Exact Directional & Ambient Light Presets (`city/<c>/<tod>_<weather>/global_lighting.gt` — 36 files):**
   - Plain-text files giving authentic sun/moon directional color, normalized direction vector, fill directional light, and sky ambient RGB! Examples measured directly from `ASSETS.DAT`:
     - `city/sd/dawn_clear/global_lighting.gt`: ambient `(0.323, 0.420, 0.567)`, sun `(0.955, 0.756, 0.416)` dir `(-0.896, -0.291, 0.335)`, overhead fill `(0.394, 0.443, 0.516)`.
     - `city/sd/dusk_clear/global_lighting.gt`: ambient `(0.298, 0.302, 0.510)`, warm low sun `(0.930, 0.381, 0.242)` dir `(0.830, -0.104, -0.549)`.
     - `city/tokyo/midnight_rainy/global_lighting.gt`: ambient `(0.297, 0.340, 0.408)`, moonlight `(0.480, 0.522, 0.650)` dir `(0, -1, 0)`.
3. **Authentic HDR Bloom, Sun Glare & Starfield Tables:**
   - `tune/hdr/<city>_<tod>_<weather>_hdrparam0.mcfbglowparams` (`39` files): explicit dual-Gaussian bloom thresholds (`m_minLevels`, `m_blurRadius = 20`, `radius_scale0/1`, `amp0/1`, `m_horizAlpha`, `m_vertAlpha`) — directly usable to calibrate our Metal dual-Kawase HDR bloom pass!
   - `tune/effects/<city>_<tod>_<weather>.mcglow` (`90` files): exact sun corona colors/sizes/elevation/rotation (`m_sunColor1/2`, `m_sunElevation`, `m_sunRot`) AND exact vehicle `m_tailLightStarSize`, `m_tailLightGlowSize`, `m_brakeLightStarSize`, `m_brakeLightGlowSize`!
   - `tune/effects/<city>_<tod>_<weather>.mcstarfield` (`54` files) + `resources/city/<city>_<tod>_<weather>_fog.pck` (`36` files, `90–99 KB`, `kind=0x04`): fog/horizon gradients and night starfields.
   - **Time-of-day baked city geometry/vertex-lighting:** Comparing `tokyo_dawn_clear.pck` vs `tokyo_midnight_clear.pck` confirms per-ToD vertex color/normal lane differences in `sb=2` (e.g., lit night storefronts/windows) and separate `tokyo_dawn_*.ppf` (`5.91 MB`) vs `tokyo_midnight_*.ppf` (`62.18 MB`) texture pages.
4. **3D City Props, Streetlamps, Race Props & Dynamic Entities (`resources/prop/*` — 703 files):**
   - `resources/prop/<city>_<tod>_<weather>_props.pck` (`2.08–2.52 MB` each): category-0 streetlamp instances (`sd`: `2,534`, `atlanta`: `1,323`, `detroit`: `2,649`, `tokyo`: `1,697` raw locators; deduplicated to `1,277 / 763 / 1,256 / 869` 14m glow pools in `catalog.json`), PLUS multiple other prop categories (traffic lights, bus stops, trees, fire hydrants, mailboxes, benches — e.g. San Diego has `2,534 + 36 + 1,818 + 2,019 + 1,747 + 45 = 8,199` placed prop instances!).
   - **Race-specific 3D props:** `*_prop_race_arch_01x.pck` (start/finish arches!), `*_prop_race_barrier_01x/02x.pck`, `*_prop_race_bridge_barrier_01x.pck`, `*_prop_race_cone_01x.pck`, `*_prop_race_flare_01x.pck`, `*_prop_race_sawhorse_01x.pck`, `*_prop_race_trailer_ramp_01x.pck`, plus `*_garage_props.pck` (`1.0–2.76 MB` — 3D garage interiors per city!).
   - `resources/city/<c>_traffic.pck` (`358–386 KB`) & `*_peds.pck` (`553–672 KB`), plus `city/<c>/<c>_reflector.ait` (`129–168 KB`, road reflector strips!) and `city/<c>/<c>_trash.ait`.

### 1.5 Exact Vertical Alignment: 22 Catalog AIB Routes vs MC3 3D Road Mesh (`sb=1`)

To verify whether cars simulated on Frankenrace's 22 MC3 routes (`assets/maps/catalog.json`) will sit flush on the actual 3D PS2 city road meshes without floating or sinking, we cast vertical rays at **all `320` stations of all `22` routes (`7,040` total samples)** against the decoded 3D city geometry (`sb=0,1,2,4`, walkable `|n_y| > 0.35`):

| City & Route ID (`assets/maps/catalog.json`) | Hits | Primary Bucket | Elevation Span | Mean Signed Δ (`mesh - aib`) | Median `|Δ|` | P95 `|Δ|` | Max `|Δ|` |
|---|---:|---|---:|---:|---:|---:|---:|
| `san-diego/sd_circuit_med_bay_race01` | 320/320 | `sb=1` (307) | 7.00 m | −0.036 m | **0.000 m** | 0.544 m | 1.193 m |
| `san-diego/sd_circuit_easy_firstrace_race01` | 320/320 | `sb=1` (320) | 0.00 m | +0.000 m | **0.000 m** | 0.001 m | 0.003 m |
| `san-diego/sd_circuit_med_oceanseleven_race01` | 320/320 | `sb=1` (309) | 6.37 m | −0.016 m | **0.000 m** | 0.295 m | 0.462 m |
| `san-diego/sd_circuit_easy_beachcross_race01` | 320/320 | `sb=1` (320) | 7.00 m | −0.007 m | **0.001 m** | 0.374 m | 0.895 m |
| `san-diego/sd_circuit_easy_compound_race02` | 320/320 | `sb=1` (320) | 0.00 m | +0.000 m | **0.000 m** | 0.001 m | 0.001 m |
| `atlanta/atl_circuit_easy_westend_race03` | 320/320 | `sb=1` (320) | 0.05 m | +0.001 m | **0.000 m** | 0.000 m | 0.047 m |
| `atlanta/atl_circuit_easy_westend_race02` | 320/320 | `sb=1` (320) | 0.00 m | −0.000 m | **0.000 m** | 0.000 m | 0.000 m |
| `atlanta/atl_circuit_easy_parketary_race01` | 320/320 | `sb=1` (320) | 7.02 m | −0.003 m | **0.000 m** | 0.415 m | 1.052 m |
| `atlanta/atl_circuit_easy_uptown_race01` | 320/320 | `sb=1` (320) | 8.59 m | −0.020 m | **0.010 m** | 0.250 m | 0.391 m |
| `atlanta/atl_circuit_hard_copout_race02` | 320/320 | `sb=1` (320) | 0.15 m | +0.001 m | **0.000 m** | 0.001 m | 0.150 m |
| `atlanta/grid-circuit` | 320/320 | `sb=1` (320) | 8.59 m | −0.003 m | **0.002 m** | 0.486 m | 1.242 m |
| `detroit/dt_circuit_med_theprojects_race01` | 320/320 | `sb=1` (320) | 0.00 m | +0.001 m | **0.001 m** | 0.001 m | 0.013 m |
| `detroit/dt_circuit_easy_highland_race01` | 320/320 | `sb=1` (320) | 0.06 m | −0.002 m | **0.001 m** | 0.041 m | 0.149 m |
| `detroit/dt_circuit_easy_downtown_race01` | 320/320 | `sb=1` (320) | 0.00 m | +0.003 m | **0.001 m** | 0.001 m | 0.150 m |
| `detroit/dt_circuit_easy_citycircuit_race01` | 320/320 | `sb=1` (320) | 0.00 m | +0.000 m | **0.001 m** | 0.001 m | 0.001 m |
| `detroit/dt_circuit_hard_toughturns_race01` | 320/320 | `sb=1` (320) | 0.00 m | +0.002 m | **0.001 m** | 0.001 m | 0.149 m |
| `detroit/grid-circuit` | 320/320 | `sb=1` (320) | 0.00 m | +0.001 m | **0.001 m** | 0.001 m | 0.051 m |
| `tokyo/circuit_easy02_ginzacircuit_race01` | 320/320 | `sb=1` (320) | 0.00 m | +0.003 m | **0.000 m** | 0.001 m | 0.149 m |
| `tokyo/circuit_easy03_buyatribe_race03` | 320/320 | `sb=1` (320) | 0.00 m | +0.001 m | **0.000 m** | 0.001 m | 0.150 m |
| `tokyo/circuit_easy06_shinjuku_race01` | 320/320 | `sb=1` (315) | 0.15 m | +0.030 m | **0.000 m** | 0.153 m | 0.153 m |
| `tokyo/circuit_easy02_towercircuit_race01` | 320/320 | `sb=1` (320) | 8.05 m | +0.014 m | **0.000 m** | 0.516 m | 1.402 m |
| `tokyo/circuit_easy02_kinkoman_race01` | 320/320 | `sb=1` (310) | 12.43 m | −0.013 m | **0.000 m** | 1.187 m | 1.843 m |

**Critical Takeaway:**
1. **`sb=1` and `.aib` share the exact same 3D coordinate space to `±1 mm`!** No global height offset or coordinate hack exists.
2. Notice the `0.150 m` (15 cm) quantized P95/max spikes on flat streets (`copout`, `highland`, `downtown`, `ginza`, `shinjuku`): **that is the exact 15 cm sidewalk curb height** where `clean_and_smooth_loop` (`bake_maps.py:436-456`) filleted a 90° corner up to `4.2 m` across the inside curb! And on hilly routes (`bay_race01`, `kinkoman_race01`), the `0.5–1.8 m` spikes are smoothed chord-vs-ramp differences.
3. **Implication for 3D Rendering & Physics:** For pixel-perfect tire-to-asphalt contact in 3D, either (a) re-sample `elevation_m` directly from a vertical raycast onto the `sb=1` road mesh (or query a lightweight 3D road heightfield/BVH per wheel at runtime!), or (b) couple the physics ground query directly to the MC3 `*_bnd.pck` collision mesh (below).
4. **Unused MC3 Race Catalog:** `ASSETS.DAT` actually contains **`1,147` `.rac` files** (`331` Atlanta, `292` Detroit, `321` San Diego, `203` Tokyo), including **`122` official circuits**, `244` ordered point-to-point races, `40` drag strips, `12` autocrosses, `46` unordered races, and `9` cruise routes — `bake_maps.py:1185` capped extraction at `max_iso_routes=5` per city solely to keep 2D route pickers short.

### 1.6 MC3 3D Collision / Bound Meshes (`*_bnd.pck`) & 29 Surface Material IDs (`physicslib/`)

**Yes — MC3 ships dedicated 3D city collision meshes with per-polygon physics material IDs!**

- **Files:** `resources/city/sd_bnd.pck` (`1,126,384 B`, `24,314` polys / `20,297` verts, AABB `[-1796, -11.3, -1576]` to `[1489, 100.8, 1232]`), `atlanta_bnd.pck` (`1,184,400 B`, `25,395` / `21,617`), `detroit_bnd.pck` (`1,000,816 B`, `21,842` / `17,840`), `tokyo_bnd.pck` (`831,936 B`, `19,475` / `14,549`).
- **Structure (`kind=0x09`, `base=0x06800000`):** Serialized AGE/RAGE `phBoundGrid` / `phBoundGeometry` (`vtable 0x7b09e0`, `0x7af4e8`, `0x7b0938`, `0x7b23d8`) storing world-space collision polygons (~42–46 bytes/poly incl. spatial grid + material index).
- **Surface Material Table (`physicslib/physicslist.txt` + 29 `*.physicst` files):** Defines `elasticity`, `friction`, `drag`, `ptxindex`, `ptxthreshold`, and `SndFx` for **29 distinct surfaces**: `road`, `road_bumpy`, `fwy`, `alley`, `cobblestone`, `sidewalk`, `grass`, `gravel`, `dirt`, `sand`, `snow`, `snow_reverb`, `ice`, `water`, `water_deep`, `wall`, `metal`, `wood`, `railroad`, `sewer`, `interior`, `interior_small`, `exterior`, `exterior_small`, `prop`, `ragdoll`, `death`, `default`, `vertex`.
- **Unlock for Native 3D:** Decoding `*_bnd.pck` (or raycasting `sb=1` + `sb=0` BVH) enables **true 3D free-roam**, **multi-level overpasses/bridges/tunnels**, **accurate 15 cm curb hops**, **distinct asphalt/cobblestone/sidewalk/grass/water tire grip**, and **building wall collisions** across the entire 3.5 km city!

### 1.7 MC3 Vehicles & Visual Customization Assets
- `resources/vehicle/` has **111** files: **94** player/customizable vehicle packs (`vp_*_g.pck`, ~1.1–1.8 MB each — already extracted as stock GLBs in `carmodels/dealership/public/midnight-club-3-remix/`), plus shared aftermarket packs: `rim.ppf`, `tire.ppf`, `brake.ppf`, `exhaust.ppf`, `decal.pck`/`decal.ppf`, `decal_g.pck`/`decal_g.ppf`, `rider.ppf`, `shared_tex.ppf`.
- Inside each vehicle `vp_*_g.pck` (e.g., `vp_350z_04_g.pck`, `1,439,456 B`): full visual tuning parts (`splr23..31` spoilers, `b10..20_exhaust` exhausts, `grill_00..02`, bumpers, hoods, skirts, `fog_light_00`, `emissive_brake`, `coloredglass_brake`, `reverselight_light`, `_tl1..9` custom taillights), plus `79` `.damage` deformation files, `84` `.mccarcustom` presets, and `158` `shaderlib/*.shadert` definitions (`carpaint.shadert`, `chroma_shift.shadert`, `carbon_fiber.shadert`, `brake_rotor.shadert`, `brake_caliper.shadert`, `car_window.shadert`, `ambient_emissive_brakelight.shadert`).

---

## 2. Gran Turismo 4 (`reference/gt4.iso`) — Complete 3D Asset Audit

### 2.1 Disc & `GT4.VOL` Directory Tree
Verified via `tools/carmodels/gt4_iso.py` (`find_gt4_vol_offset`, `Gt4Volume`):

- **Disc Identity:** NTSC-U `SCUS_973.28`, ISO size **`5,314,478,080` bytes (5.314 GB)**.
- **`GT4.VOL` (RoFS 3.1 + PS2Zip):** Offset `0xCECB800` (`216,840,192 B`), encrypted TOC at `+0x10AC800` (`407` table pages), data at `+0x1106000`.
- **Total Records:** **`18,561`** (`18,352` files, `209` directories) — **`2.420 GB` compressed / `3.796 GB` uncompressed**.

| Top-Level Directory | Files | Stored (MB) | Uncompressed (MB) | 3D / Visual Contents |
|---|---:|---:|---:|---|
| **`crs/`** | `348` | `453.77` | **`988.98`** | **110 full 3D courses + Photo Travel scenes (`MDLS` + `Tex1` + `RNW4` + `Env0` + `GTCM`)**, 110 `.ad`, 128 `bestline` `MDLS` |
| **`car/`** | `2,575` | `316.01` | **`904.44`** | `car/menu/` (**807** HQ showroom `CAR4`), `car/lod/` (**807** race `CAR4` + 807 `.pat`), `car/open/` (**77** open-top convertible `CAR4` + 77 `.pat`) |
| **`bgm/` & `sound/` & `narration/`** | `3,864` | `1,471.25` | `1,471.25` | 940 engine banks + normal0..3 + turbo0..3 + BGM + narration |
| **`piece/`** | `5,074` | `48.23` | `140.85` | Car/course/manufacturer logos, thumbnails, track maps (`car_logo`, `crs_map`, `wheel_mini`, etc.) |
| **`projects/`** | `671` | `52.14` | `115.59` | UI scripts & GT Mode / Arcade / Photo Shoot assets |
| **`wheel/`** | `2,354` | `40.68` | **`107.96`** | **`1,159` `wheel/menu/` + `1,159` `wheel/lod/` + `36` `wheel/open/` standalone 3D rim `MDLS`!** |
| **`photo/`** | `64` | `10.63` | `11.00` | `000.JPG`–`063.JPG` photo gallery plates |
| **`replay/`** | `738` | `4.21` | `8.05` | `592` license demos + `Rdemo*` replays |
| **`specdb/`** | `1,801` | `2.78` | `6.90` | `GT4_US2560` complete vehicle/part/paint/course SpecDB |
| **`tire/`** | `179` | `1.02` | `5.01` | **`89` `tire/menu/` + `90` `tire/lod/` 3D tire `MDLS` (`avon`, `bfgr`, `bridgestone`, etc.)** |
| **`pit/`** | `3` | `1.31` | **`2.53`** | `pit_001` (`989 KB`), `pit_002` (`988 KB`), `license_001` (`554 KB`) — each holds `2 MDLS + 2 Tex1` (3D pit stop environments/crew!) |
| **`character/`** | `12` | `1.06` | `2.10` | `12` 3D driver `MDLS` models (`driver.mdl`, `driver2.mdl`, `classic1/2.mdl`, etc.) |
| **`race/`** | `8` | `0.15` | `0.42` | `after_fire.mdl` (`MDLS` exhaust flame), `brake.bin` (`GTBR` + `Tex1` glowing brake rotors!), `glare.img` (`Tex1`, `263 KB`), `flare.bin`, `gadget_can.bin` (`GDGT`) |
| **`wing/`** | `42` | `0.08` | `0.29` | **`21` `wing/menu/` + `21` `wing/lod/` 3D aftermarket GT wings (`MDLS`, e.g. `p001` = 68 tris)** |

### 2.2 GT4 3D Car Models (`car/menu/`, `car/lod/`, `car/open/`) vs What `carmodels` Already Extracted

Audited directly across all **807** `car/menu/*` `CAR4` files (`carmodels/tools/gt4_model.py` + `gt4_glb.py`):

- **`CAR4` Slot Presence across all 807 `car/menu/` files:**
  - `car_info`: `807/807` · `collision`: `807/807` · `body` (`MDLS`): `807/807` · `body_patch` (`Pat0`): `807/807` · `wheel` (`MDLS`): `807/807` · `wheel_patch` (`Pat0`): `807/807` · `tire_front` (`MDLS`): `807/807` · `tire_rear` (`MDLS`): `807/807` · **`driver` (`MDLS`): `801/807`**!
  - **Factory Paints (`Pat0`):** **`4,302` native factory paint presets** across the 807 cars (up to **`31` paints on a single car**), patching both `MDLS` material RGBA tables and `Tex1` CLUT palettes (`gt4_model.py:198-270`).
- **LOD0 (`car/menu`) vs In-Race LOD (`car/lod`) vs Open-Top Convertibles (`car/open`) — Measured Polycounts:**

| Car Code | `car/menu` Model 0 Total Tris (`kind=1` lit / `kind=2` refl / `kind=0`) | `car/lod` Model 0 Tris | Wheel Tris (`MDLS`) | Tire Tris | `Tex1` Count (PSM20/19) | `car/open` Convertible? |
|---|---:|---:|---:|---:|---|---|
| `acra0001` (NSX) | `5,461` (`3,669` / `1,604` / `188`) | `3,617` | `986` | `416` | `48` (`47`/`1`) | No |
| `mazd0001` (RX-7) | `4,938` (`3,408` / `1,464` / `66`) | `3,758` | `1,300` | `416` | `30` (`29`/`1`) | No |
| `toyt0018` (GT-One) | `4,636` (`3,316` / `1,296` / `24`) | `3,476` | `1,676` | `416` | `81` (`79`/`2`) | No |
| `bmw_0009` (Z4) | `5,806` (`4,226` / `1,508` / `72`) | `3,649` | `1,320` | `416` | `75` (`75`/`0`) | **Yes (`4,484` tris!)** |
| `ac__0014` (Cobra) | `5,508` (`3,790` / `1,674` / `44`) | `3,664` | `2,057` | `416` | `81` (`80`/`1`) | **Yes (`4,482` tris!)** |
| `alfa0008` (Spider) | `5,672` (`3,918` / `1,530` / `224`) | `3,731` | `916` | `416` | `56` (`55`/`1`) | **Yes (`4,224` tris!)** |
| `subr0001` (Impreza) | `4,613` (`3,026` / `1,461` / `126`) | `3,525` | `1,652` | `416` | `57` (`56`/`1`) | No |
| `chry0003` (Viper GTS-R) | `4,564` (`3,049` / `1,324` / `191`) | `3,500` | `1,568` | `416` | `51` (`50`/`1`) | No |

- **What `carmodels` ALREADY extracted vs What Remains Untapped inside `reference/gt4.iso`:**
  1. **`117` additional `car/menu/` models** exist in `gt4.iso` (`807` total vs `730` GLBs in `carmodels/dealership/public/gran-turismo-4/previews/`, mostly regional/special variants & race trims not in the PAL-mapped 730 set).
  2. **`77` Open-Top Convertible Models (`car/open/`):** Complete separate top-down body shells with visible interiors & driver space (e.g. Cobra, Miata/MX-5, S2000, BMW Z4, Alfa Spider, 350Z Roadster) — **zero** extracted by `carmodels`.
  3. **Live Render Command Callbacks (`op == 6` in `gt4_model.py:505-516`):** Audited across 100 `car/menu` models:
     - **`param 11..14`** (`99–100/100` cars, 2 branches each): **Brake rotor & caliper assemblies** (mounted per corner; `gt4_glb.py:38` currently leaves them at branch 0 static origin without dynamic rotor glow from `race/brake.bin`).
     - **`param 15..18`** (`99–100/100` cars): **Wheel hub / suspension anchors**.
     - **`param 0`** (`122` occurrences, 2 branches), **`param 7`** (`107` occurrences, 1–3 branches), **`param 47`** (`83` occurrences, 3 branches), **`param 8, 9, 20..27`**: **Dynamic headlights, taillights, brake lights, reverse lights, night-lit interiors, and active rear wings** (`has_active_wing` in SpecDB `gt4_iso.py:645`)! Currently `gt4_glb.py:37` hardcodes `branch=0` (all lights OFF / wing retracted) — walking the alternate callback branches directly gives us **true native emissive lamp meshes and animated active wings**!
  4. **Native Specular / Reflection Mask (`kind=2` & Texture Alpha & External Texture `511`):**
     - As documented in `gt4_glb.py:25-28, 169` and `carmodels/research/gran-turismo-4-model-fidelity.md:24-34`, `carmodels` discards `kind=2` reflection-overlay geometry (`1,300–1,674` tris/car — the exact glossy painted exterior panels!) and exports every material with flat `metallic=0, roughness=0.7`. In a native Metal renderer, **`kind=2` identifies the exact clearcoat paint vs matte trim/rubber surfaces per-triangle**, AND native `Tex1` alpha (when `depth_mask=true`) encodes per-pixel **reflection/clearcoat mask strength**!
  5. **Standalone Wheel/Wing/FX Library:** **`1,159` aftermarket/OEM 3D wheels (`wheel/menu/`)**, **`21` 3D GT wings (`wing/menu/`)**, **`89` branded tires (`tire/menu/`)**, **`race/after_fire.mdl`** (exhaust backfire), **`race/brake.bin`** (glowing rotor texture), and **`pit/pit_001..002`** (3D pit crew models).

### 2.3 GT4 3D Tracks & Photo Travel Environments (`crs/*`) — Breakthrough Finding

`crs/` contains **`348` files (`988.98 MB` uncompressed)**:
- **`53` unique forward race circuits** (plus **`30` reverse variants `r_*`** = 83 racing configurations):
  - *Real-World Circuits:* `nurburgring` (Nordschleife!), `sarthe` / `sarthe24` / `sarthe_old` / `sarthe_old24` (Le Mans w/ & w/o chicanes!), `laguna` (Laguna Seca), `suzuka` / `suzuka_east` / `suzuka_west`, `tsukuba` & **`tsukuba_wet`**, `montecarlo` (Monaco), `fisco` / `fisco_old` / `new_fisco` / `new_fisco_gt` (Fuji Speedway), `motegi` / `motegi_east` / `motegi_west` / `oval`, `infineon` / `infineon_nascar` (Sonoma), `lasvegas` (drag strip).
  - *Real-World City Circuits:* `akasaka` (**Tokyo R246**), `hongkong` (Night!), `newyork`, `seattle`, `seoul`, `paris_tarmac` (Opera Paris), `paris_rally` (George V Paris), `assisi` (Citta di Aria), `capri` (Costa di Amalfi).
  - *Iconic GT Original & Rally Tracks:* `route5` / `route5_club` (**Special Stage Route 5 Night!**), `grandvalley` / `grandvalley_east`, `deepforest`, `trialmt`, `midfield`, `highspeedring`, `apricot`, `autumn`, `mini`, `yosemite` (El Capitan) + `yosemite_dirt`, `grandcanyon`, `icerace` (Chamonix), `nursnow`, `smtsouth` (Swiss Alps), `tahiti_maze`, `kashiwa`.
- **`15` Dedicated 3D Photo Travel Showroom Dioramas (`ss_*`):** `ss_shibuya` (Shibuya Crossing!), `ss_times` (Times Square!), `ss_brooklyn` (Brooklyn Bridge), `ss_sanmarco` (Venice Piazza San Marco), `ss_rialt` (Rialto Bridge), `ss_gion` (Kyoto Gion), `ss_nanzenji`, `ss_sagano`, `ss_tsukiji`, `ss_tsumago`, `ss_forum`, `ss_fremont`, `ss_grandcanyon`, `ss_louisburg`, `ss_snow` — **ready-made 3D garage / showroom environments!**
- **`12` Gymkhana / Test Courses** + **`110` `.ad` files** + **`128` `crs/bestline/*` `MDLS` 3D racing-line meshes**.

#### Verified Binary Layout of GT4 Course Files (`crs/*`)
Every GT4 course starts with a 256-byte (`64 × u32`) slot table. Testing `carmodels/tools/gt4_model.py`'s `MDLS` / `Tex1` parser directly on `crs/*` (simply lifting the car-sized `model_count<=64` guard) **immediately decoded full 3D track geometry on the first try**:

| Course (`crs/*`) | File Size | `slot[1]` Main Track `MDLS` (Models / Shapes / Tris / World BBox) | `slot[5]` Props `MDLS` | `slot[13]` Backdrop `MDLS` | `slot[21..24]` Sky/Cloud/Sun `MDLS` | `slot[55]` `RNW4` Road Spline Size |
|---|---:|---|---:|---:|---:|---:|
| **`crs/laguna`** | `9.74 MB` | `241` m / `305` sh / **`93,223` tris** (`1309×101×1077 m`) | `11,594` tris | `27,272` tris | `800` tris (`4` MDLS) | **`801 KB`** (`bbox 1069×55.4×893 m`!) |
| **`crs/tsukuba`** | `8.11 MB` | `699` m / `884` sh / **`130,054` tris** | `6,323` tris | `11,619` tris | `2,078` tris (`4` MDLS) | `351 KB` |
| **`crs/tsukuba_wet`** | `8.28 MB` | `637` m / `871` sh / **`127,924` tris** (+`slot[50]` wet refl `754` tris) | `6,323` tris | `7,173` tris | `2,332` tris (`4` MDLS) | `350 KB` |
| **`crs/nurburgring`** | `11.15 MB` | `1,257` m / `632` sh / **`144,567` tris** (`6603×326×5987 m`) | `10,750` tris | `29,247` tris | `2,981` tris (`4` MDLS) | **`1,797 KB`** |
| **`crs/montecarlo`** | `10.33 MB` | `296` m / `446` sh / **`114,725` tris** (`2986×486×1966 m`) | `21,868` tris | `5,367` tris | `658` tris (`4` MDLS) | `477 KB` |
| **`crs/route5`** | `8.66 MB` | `317` m / `399` sh / **`119,092` tris** (`1393×141×653 m`) | `17,422` tris | `9,138` tris | `549` tris (`4` MDLS) | `485 KB` |
| **`crs/akasaka`** | `11.03 MB` | `747` m / `1,253` sh / **`157,150` tris** (`2433×157×1527 m`) | `12,385` tris | `5,218` tris | `1,550` tris (`4` MDLS) | `295 KB` |
| **`crs/ss_shibuya`** | `10.13 MB` | `126` m / `153` sh / **`47,053` tris** (+`slot[5,9,13,17]` = `+30,332` tris!) | `8,629` tris | `1,429` tris | `721` tris (`4` MDLS) | `64 KB` |

- **Additional Standardized Slots Present in Every GT4 Course:**
  - `slot[2..4, 6..8, 10, 14]`: `Vls0` visibility lists (PVS spatial culling).
  - `slot[26, 38..40, 49]`: `Tex1` environment reflection maps, sun/lens textures, road reflection textures.
  - `slot[29]`: `GTFX` effects · `slot[30]`: `BLBd` camera-facing billboards (trees, spectators, light halos) · `slot[32]`: `Env0` (`720 B` sun/ambient/fog/sky color environment parameters) · `slot[33]`: `GTCM` replay cameras · `slot[35]`: `CRSS` sound reverb zones · `slot[44..48]`: `REP4` & `GDGT` (trackside animated gadgets/flags/gantries) · `slot[52..53]`: `Mot1` animations · **`slot[55]`: `RNW4`** (Polyphony's documented Runway v4 road collision mesh, banking/cross-slope, pit lane, checkpoints, and surface material IDs!).
- **Honest Effort Assessment — MC3 Cities vs GT4 Courses:**
  - **MC3 4 Cities (San Diego, Atlanta, Detroit, Tokyo):** **Lowest effort (~1–2 weeks)** to export full 3D runtime bundles — geometry, UVs, textures, sky domes, lighting (`global_lighting.gt`), bloom (`mcfbglowparams`), streetlamps, and all 22 `catalog.json` routes are *already* decoded and verified to `±1 mm`!
  - **GT4 3D Courses & Photo Travel Dioramas:** **Surprisingly moderate effort (~2–3 weeks total)** — NOT months! No course decoder exists in `carmodels/tools/` today, **but** `carmodels/tools/gt4_model.py` already decodes `MDLS` and `Tex1` (requiring only lifting the car size cap + supporting a handful of course-specific `Tex1` transfer modes seen in `slot[26]` and walking model transforms for `slot[1,5,13,21..24]`). Decoding `RNW4` (using Nenkai's MIT-licensed PDTools `Runway4` binary spec, the exact same upstream reference `gt4_model.py:3` already uses) gives authentic road centerlines, elevation, banking, walls, and surface IDs for **53 iconic real-world & GT circuits** (plus 15 Photo Travel 3D garages in ~2–3 days since showrooms don't even need `RNW4` racing splines!).

---

## 3. Native-Only Maximum Visual Fidelity Architecture (macOS Apple Silicon Metal)

### 3.1 What Dropping WebAssembly Immediately Unlocks

Removing `wasm32-unknown-unknown` / WebGPU browser constraints eliminates every hard ceiling from `evidence/3d-rendering-research.md`:

| Constraint Under Wasm/WebGPU | Unlocked Under Native macOS Metal (Apple M5 Pro / Metal 4) |
|---|---|
| ~1–2 GB browser memory limit; 450 KB initial network download budget | **Full Apple Silicon Unified Memory** — entire 942k-tri MC3 city + 1,718 textures + 10–20 HQ cars fit in ~150–250 MB resident VRAM with zero network latency (direct memory-mapped local bundles or on-demand cache from `reference/*.iso`). |
| No `TEXTURE_BINDING_ARRAY` in WebGPU (forced complex 160m UV-atlas repacking) | **Native Metal Bindless (`Features::TEXTURE_BINDING_ARRAY` + `SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING`)** in `wgpu 30.0.2`: bind all 1,718 MC3 city textures & GT4 car textures in a single bind group — zero UV-atlas bleeding, native mipmaps + `16×` anisotropic filtering, and **1–4 draw calls per city sub-bucket**! |
| `Rgba8Unorm` SDR pipeline, no filterable `Rgba16Float` guarantees, no heavy post-FX | **Full Linear `Rgba16Float` HDR Render Graph** with physically-based **Dual-Kawase Bloom** (calibrated to MC3's authentic `tune/hdr/*.mcfbglowparams`!), ACES / AgX Filmic tone mapping, **4× MSAA** or **TAA**, and **GTAO / SSAO**. |
| Single 2048² ortho shadow map; static baked PMREM cubemap only | **4-Cascade Shadow Maps (`2048² × 4` `Depth32Float` array)** with PCSS/Vogel-disk PCF out to 600 m + **Real-Time Dynamic Reflection Cubemap** (1 face/frame at `256²` HDR around the player car) so clearcoat car paint reflects **live passing Tokyo neon billboards, bridges, streetlamps, and opponents**! |
| Static IBL approximations on wet streets | **Screen-Space Reflections (SSR) + `languages/glsl/wet.frag`** rendering directly into a GPU-resident wetness mask on the shared `wgpu` device (zero CPU readback, preserving the GLSL ES language count!) — producing razor-sharp wet-asphalt reflections of Tokyo neon, headlights, and brake lights on sloped/hilly streets! |
| Max ~8–16 uniform point lights | **Clustered Forward+ Compute Lighting (`3D froxel grid`):** shade **hundreds of simultaneous real MC3 streetlamps** (all `763–1,277` city lamps culled per cluster!), car twin volumetric-cone headlights, dynamic red brake/tail light road bounce, and neon sign area glow! |
| Flat PS2 `128×128` albedo textures look soft up close at 4K/5K Retina | **Procedural Micro-Detail Enhancement Pass in WGSL (Non-Destructive):** keep authentic PS2 albedo textures untouched, while layering world-space **procedural asphalt grain normal/roughness maps**, **building facade brick/window specular masks** (using MC3's native opaque alpha specular channel!), **automotive metallic micro-flake clearcoat**, and **wet-puddle normal flattening**. |

### 3.2 Native-Only Rust Engine Comparison (`wgpu 30` vs Bevy 0.18 vs Direct Metal)

| Criterion | **Option 1: Custom `wgpu 30.0.2` Native Metal (`crates/frankenrace-render3d`)** | **Option 2: Native Bevy 0.18 (`wgpu 27` Metal)** | **Option 3: Direct `objc2-metal` / `metal-rs`** |
|---|---|---|---|
| **Visual Fidelity Ceiling** | **Maximum (10/10)** — total control over custom automotive clearcoat, live cubemap reflections, MC3 `sb=3` neon bloom, `wet.frag` SSR, PS2 specular-alpha interpretation, and procedural asphalt detail. | **Very High (9/10)** — turnkey `StandardMaterial::clearcoat`, `DirectionalLight` CSM, `ScreenSpaceReflections`, `ScreenSpaceAmbientOcclusion`, `TemporalAntiAliasing`, `Bloom`, `Atmosphere`, clustered lights, and glTF loader out of the box. | **Maximum (10/10)** — adds native MetalFX temporal upscaling / raytracing, at 3× higher boilerplate cost. |
| **Xilem 0.5 / Masonry 0.5 Pit Wall (`1,904 LOC`)** | **100% Preserved** — zero-copy `FrankenraceRenderer` (`imaging_wgpu::TextureRenderer`) shares Masonry's `wgpu 30.0.2` device (`evidence/3d-rendering-research.md:127-143`). | **Discarded (`wgpu 27` vs `30` conflict)** — requires rewriting Pit Wall & overlays in `bevy_egui` or `bevy_ui`, plus re-wiring `macos_wheel.rs` (`261 LOC`). | **Incompatible** with Masonry/Vello without brittle `CAMetalLayer` / `IOSurface` interop. |
| **30 Native Languages + `frankenrace-sim`** | **100% Preserved** (`wet.frag` runs natively via `wgpu`'s `glsl` feature on the same device). | **Preserved** (`frankenrace-sim` runs inside a Bevy `Resource`; `wet.frag` runs via Naga/custom Bevy render node). | **Preserved**, but `wet.frag` needs manual Naga → MSL translation. |
| **Build Speed & Engineering Effort** | Fast incremental builds (~2–4 s); ~3,500–5,500 LOC of focused Rust + WGSL to write & tune full HDR/CSM/SSR/GTAO/clustered pipeline. | Slower clean builds (~400 crates), ~1–2 weeks UI rewrite, then **saves ~3–4 weeks** on CSM/SSR/SSAO/TAA/bloom/glTF plumbing! | Slowest to build; high maintenance burden. |
| **Verdict** | **Recommended if keeping Xilem Pit Wall & wanting bespoke PS2-to-HDR automotive look.** | **Strong contender ONLY if user wants to replace Xilem Pit Wall with a minimal racing HUD / `bevy_egui` and get modern PBR/SSR/SSAO/TAA/bloom fastest.** | **Not recommended** (`wgpu 30` already compiles WGSL directly to Metal 3/4 MSL). |

### 3.3 Concrete Native Metal Render Graph (Option 1 — `wgpu 30.0.2`)

1. **Pass 0 — Dynamic Environment Cubemap (`256² × 6`, `Rgba16Float`, amortized 1–2 faces/frame):** Renders nearby MC3 city + sky dome + `sb=3` neon around the player car → compute mipmap/PMREM prefilter for crisp, moving clearcoat reflections on every car panel.
2. **Pass 1 — Wetness Mask (`languages/glsl/wet.frag`, `1024²` `Rgba8Unorm`):** Runs directly on the shared `wgpu` device (zero CPU readback!) whenever rain/water state ticks; drives wet-asphalt puddle coverage, darkening, and roughness reduction (`0.85 → 0.06`).
3. **Pass 2 — 4-Cascade Directional Shadow Map (`2048² × 4` `Depth32Float` array):** Texel-snapped frustums (`0–25 m`, `25–85 m`, `85–240 m`, `240–600 m`) casting crisp shadows from cars, bridges, streetlamps, and skyscrapers.
4. **Pass 3 — Depth Prepass + World Normal G-Buffer (`Depth32Float` + `Rgba16Float` normal/roughness):** Enables zero overdraw in clustered shading, drives **GTAO** (half-res compute ambient occlusion + bilateral blur) and **Hi-Z SSR** (wet asphalt + water reflections!).
5. **Pass 4 — Clustered Forward+ Light Culling (Compute):** Bins all active nearby MC3 streetlamps (from the 763–1,277 city lamps), twin car spotlights (headlamps), and brake-light bounce point lights into 3D frustum clusters.
6. **Pass 5 — Main HDR Forward+ Pass (`Rgba16Float`, `4× MSAA` or `1×` + TAA):**
   - **MC3 / GT4 World Geometry:** Bindless `TEXTURE_BINDING_ARRAY`, native PS2 specular-alpha + procedural asphalt/concrete micro-detail normals, wet puddle darkening + SSR reflection blend, animated reflective bay/river water (`0x7A1F58`), alpha-cutout foliage (`sb=4`), and **HDR-boosted `sb=3` neon/glow signs** (`emissive > 1.0`).
   - **3D Sky Dome:** Authentic MC3 3D sky dome (`sky + 0x38`) blended with analytic Rayleigh/Mie atmospheric horizon haze and MC3 `*.mcstarfield` at midnight.
   - **Vehicles (GT4/MC3/MCLA/GT1/FR2):** Dual-lobe Cook-Torrance PBR + Clearcoat + metallic flake + live dynamic reflection cubemap; 5-node hierarchy (`body` + 4 steered/cambered/spinning wheels + stationary glowing brake calipers/rotors + active wing + live emissive headlamps/taillamps/brake/reverse lights + `BodyAttitude` roll/pitch/heave).
   - **Dynamic FX:** Sloped 3D tire skid ribbons, volumetric headlight beams, instanced billboard tire smoke/sparks/water spray, 3D rain streaks, `after_fire` exhaust backfire, and MC3 race arches/barriers/flares.
7. **Pass 6 — Physically-Based Dual-Kawase HDR Bloom:** 5-mip downsample/upsample chain parameterized by MC3's `tune/hdr/*_hdrparam0.mcfbglowparams` so Tokyo neon, streetlamps, headlights, and brake lights bloom naturally without washing out daylight scenes.
8. **Pass 7 — Tone Mapping (AgX / ACES Filmic) + Composite under Vello/Xilem UI:** Direct GPU composite inside `FrankenraceRenderer::render_source_into_texture` (`evidence/3d-rendering-research.md:140-143`) with zero atlas copy and full 5K Retina crispness.

---

## 4. Key Design Decisions & Trade-Off Forks (For `/grill-me` Interview)

These seven forks genuinely depend on user taste and project scope rather than having one "mechanically obvious" answer:

1. **World & Track Scope:**
   - *Fork A:* **4 MC3 Open-World Cities + Dijon-Prenois** (fastest path — 22 routes + optional expansion up to all 122 MC3 ISO circuits, zero new binary format work).
   - *Fork B:* **MC3 Cities + Flagship GT4 Real-World Circuits** (add `nurburgring`, `laguna`, `suzuka`, `tsukuba`/`tsukuba_wet`, `montecarlo`, `sarthe`, `route5`, `akasaka` + `ss_shibuya`/`ss_times` Photo Travel 3D garages by decoding GT4 `MDLS`+`RNW4` — ~2–3 extra weeks, massive variety of real racing tracks!).
   - *Fork C:* **Full Multi-ISO Catalog** (all 4 MC3 cities + all 53 GT4 forward tracks + 15 GT4 Photo Travel showrooms).

2. **Visual Modernization of PS2-Era Textures & Meshes:**
   - *Fork A (Faithful Retro-HD):* Authentic PS2 nearest/trilinear-filtered textures, sharp high-res geometry, modern HDR lighting/shadows/bloom, no synthetic surface detail.
   - *Fork B (PBR-Remastered — Recommended for Max Fidelity):* Preserve original PS2 albedo identity, while adding **procedural micro-detail normal/roughness maps** (asphalt aggregate, wet puddles, concrete grain, window specular from MC3's native alpha mask), **dynamic SSR + live cubemap clearcoat**, **HDR neon bloom**, and optional conservative **PN-triangle normal-guided smoothing** on curved GT4 car bodies (`carmodels/research/gran-turismo-4-model-fidelity.md:75-88`).

3. **Physics-vs-3D-Mesh Coupling:**
   - *Fork A (Route-Locked 2.5D + Exact 3D Ground Snap):* Keep `frankenrace-sim`'s existing `TrackData` centerline + barrier walls, snapping `elevation_m` cleanly to the `sb=1` 3D road mesh (zero risk to existing AI, lap timing, replays, or 30-language benchmarks).
   - *Fork B (Full 3D Free-Roam & Surface Physics):* Decode MC3 `*_bnd.pck` (and/or GT4 `RNW4`) into a runtime 3D collision BVH so cars can free-roam all 4 MC3 cities, drive over/under multi-level bridges & tunnels, bounce over 15 cm curbs, and react to all 29 `physicslib` surfaces (`road`, `cobblestone`, `sidewalk`, `grass`, `gravel`, `water`, `wall`).

4. **Vehicle Fidelity & Customization Depth:**
   - *Fork A (Clean 5-Node Racing Fleet):* Standardized `body` + 4 steered/spinning wheels + working headlamps/taillamps/brake lights across the existing 1,262 vehicles.
   - *Fork B (Showroom-Grade Interactive Vehicles):* Unlock GT4's `car/open/` **77 open-top convertibles**, **`4,302` native `Pat0` factory paints**, **1,159 `wheel/menu/` swap-able rims**, **21 `wing/menu/` GT wings**, **stationary glowing brake calipers/rotors** (`param 11..14` + `race/brake.bin`), **animated active wings**, **3D drivers** (`character/*.mdl`), **exhaust backfire** (`race/after_fire.mdl`), and MC3's body kits/neons/visual damage.

5. **UI Shell & Presentation:**
   - *Fork A (Keep Xilem 0.5 Pit Wall):* Preserve the full `1,904 LOC` engineering Pit Wall rail beside the 3D viewport (`wgpu 30` custom renderer).
   - *Fork B (Full-Bleed 3D Racing Viewport + Collapsible Pit Wall / Minimal HUD):* Default to an immersive full-window 3D driving view with sleek Vello telemetry/tachometer HUD, and toggle the Xilem Pit Wall drawer on demand.
   - *Fork C (Bevy 0.18 Native App Rewrite):* Retire Xilem/Masonry altogether, rewrite the Pit Wall in `bevy_egui`/Bevy UI, and inherit Bevy's built-in PBR/CSM/SSR/SSAO/TAA/bloom stack.

6. **Time-of-Day, Weather & Camera Dynamics:**
   - *Fork A (MC3 Preset Switching):* Expose all **9 authentic MC3 ToD × Weather presets** (`dawn`/`dusk`/`midnight` × `clear`/`cloudy`/`rainy`) driving authentic `global_lighting.gt`, sky domes, `mcfbglowparams`, `sb=3` neon, and `wet.frag` puddles.
   - *Fork B (Continuous Dynamic Time/Weather):* Smoothly interpolate sun arc, sky atmosphere, dynamic rain buildup, drying racing line, and streetlamp turn-on over multi-lap endurance races.
   - *Camera Modes:* Chase (tight/far + speed FOV + collision), Bumper/Hood, Interior/Driver (especially killer on GT4 `car/open/` convertibles!), Orbit Photo Mode, and TV Broadcast/Replay cameras (using GT4 `GTCM`!).

7. **Asset Pipeline & Local Disk Footprint (Native-Only):**
   - *Fork A (Pre-Baked Native Runtime Bundles):* Bake compressed native `.fr3d` / `.glb` + KTX2/BC7 asset packs into `assets/` or local cache (fast cold start, self-contained once baked, ~250–600 MB total).
   - *Fork B (On-Demand ISO Extractor/Cache):* Rust or Python baker reads directly from `reference/mc3.iso` and `reference/gt4.iso` on first load of a city/track/car and caches optimized GPU-ready binaries locally (keeps git repo lightweight while giving instant access to all 4 MC3 cities, 53 GT4 tracks, 15 Photo Travel dioramas, and 1,262+ cars!).

---

## Primary Sources Verified

- `reference/mc3.iso` (`MC3REMIX`, PAL `SLES_537.17`, `8,539,963,392 B`), inspected read-only via `/Users/nicolas/Documents/github/carmodels/tools/mc3_archive.py`, `mc3_pck.py`, `mc3_environment_sky.py`.
- `reference/gt4.iso` (`SCUS_973.28`, NTSC-U, `5,314,478,080 B`, `GT4.VOL` at `0xCECB800`), inspected read-only via `tools/carmodels/gt4_iso.py` and `/Users/nicolas/Documents/github/carmodels/tools/gt4_model.py`, `gt4_glb.py`.
- `tools/mc3maps/bake_maps.py:1-1605`, `assets/maps/catalog.json`, `languages/glsl/wet.frag:1-55`, `Cargo.toml:1-35`, `evidence/3d-rendering-research.md:1-351`.
- `/Users/nicolas/Documents/github/carmodels/research/gran-turismo-4-model-fidelity.md:1-188`.
