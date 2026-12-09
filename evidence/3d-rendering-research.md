# Frankenrace 3D Rendering Research & Architecture Evaluation

**Date:** 2026-12-09  
**Visual Benchmark:** `/Users/nicolas/Documents/github/rx7-drift` (*After Hours* — visuals only; physics ignored)  
**Target Codebase:** `/Users/nicolas/Documents/github/frankenrace` (Native macOS desktop + `wasm32-unknown-unknown` WebGPU)

---

## Executive Summary & Verdict

Making Frankenrace 3D at the visual quality bar of `rx7-drift` is **medium engineering difficulty — not a ground-up rewrite**, provided we build a focused custom `wgpu 30` 3D renderer rather than adopting a monolithic Rust game engine.

Three verified findings in this repository dramatically lower the real cost compared to a typical 2D-to-3D port:

1. **Zero-CPU-readback `wgpu 30.0.2` composition already exists in Frankenrace's exact UI stack.** Inspecting the installed crate sources for `masonry_winit 0.5.0`, `imaging_vello 0.0.3`, `imaging_wgpu 0.0.3`, and `vello 0.12.1` confirms that `MasonryState::new::<Renderer>` accepts any custom `imaging_wgpu::TextureRenderer` sharing Masonry's `wgpu::Device`/`Queue`, and `VelloRenderer::bind_image` wraps `vello::Renderer::override_image` to composite a GPU-resident `wgpu::Texture` directly into Vello's image atlas (up to `8192×8192`) with zero CPU readback. On WebAssembly (`crates/frankenrace-app/src/wasm.rs`), Frankenrace *already* owns the `wgpu::Device`, `wgpu::Surface`, and WGSL blit pass.
2. **`frankenrace-sim` already computes almost every 3D kinematic channel needed.** Body roll/pitch/heave (`BodyAttitude`), 4-wheel steer/camber/spin/temperature/lock/ABS (`WheelForces`), motorcycle lean (`lean_rad`), real vehicle geometry (`RunningGear` height, wheelbase, tracks, overhangs, tire radius, headlamp/taillamp anchors), and smooth cubic Hermite road elevation/grade (`RouteSpec::elevation_and_grade_at`) are already live.
3. **All 1,262 vehicles and all 4 Midnight Club 3 open-world cities already originate from 3D donor meshes.** `tools/carmodels/bake_cars.py` rendered Frankenrace's 2D WebP car sprites *from 3D GLB files* in `/Users/nicolas/Documents/github/carmodels` (where **10/10 sampled GLBs across all 5 donor games already contain separate named wheel nodes**), and `tools/mc3maps/bake_maps.py` *already* decodes all 4 complete 3D textured MC3 cities from `reference/mc3.iso` into Blender.

> **Catalog Ground-Truth Note:** While `reference/mc3.iso` contains many `.rac` circuits, `assets/maps/catalog.json` currently ships **22 MC3 routes** (5 San Diego, 6 Atlanta, 6 Detroit, 5 Tokyo; `max_iso_routes=5` in `tools/mc3maps/bake_maps.py:1185`) plus **1 classic Dijon-Prenois circuit** = **23 active routes** (`crates/frankenrace-sim/src/track_catalog.rs:431-447`). All 22 MC3 routes carry 320-station `elevation_m` profiles (up to `12.43 m` vertical span on Tokyo's Wangan Highway Loop); Dijon-Prenois currently has an empty `elevation_m` (flat `y = 0`).

### Recommended Path

**Avenue A (Custom `wgpu 30` 3D renderer) executed via Avenue D (staged procedural hybrid) + Avenue E (re-baked runtime GLB cars and chunked 3D MC3 city geometry):**

- **Do NOT adopt Bevy, Fyrox, `three-d`, or `rend3`.** Every mid-level or full Rust 3D engine either breaks `wgpu 30.0.2` compatibility (Bevy 0.18 uses `wgpu 27`; `rend3 0.3` is in maintenance mode on `wgpu 0.12`), uses OpenGL/WebGL2 instead of `wgpu` (`three-d 0.19`), or forces discarding Xilem 0.5 / Masonry 0.5 and rewriting 1,904 LOC of desktop Pit Wall UI plus macOS racing wheel integration.
- **Keep `frankenrace-sim`, all 30 native languages, zero authored JS/TS, Xilem/Masonry desktop UI, and Trunk Wasm WebGPU 100% intact.** Fold `languages/glsl/wet.frag` (the sole render-coupled language of the 30) into the shared `wgpu` device so wet puddles render directly on 3D asphalt on both desktop and Wasm without CPU readback.

---

## 1. Visual Benchmark Audit: `rx7-drift` (Visuals Only)

`/Users/nicolas/Documents/github/rx7-drift` (*After Hours*) achieves a cohesive, glossy, late-night Tokyo garage aesthetic using **zero external 3D models, zero external texture images, and zero external fonts**. The entire offline deliverable (`index.html`) is **845 KB**, of which **654 KB** is vendored `vendor/three-0.160.1.min.js`. All visuals come from **~2,415 lines of TypeScript** (`scene.ts`: 818, `rx7.ts`: 761, `parked-car.ts`: 302, `tire-effects.ts`: 243, `render.ts`: 111, `mesh-merge.ts`: 50, plus ~130 lines of camera/visual sync in `game.ts`).

### 1.1 Exact Visual Techniques Inventory

| Visual Subsystem | `rx7-drift` Implementation | Primary Source Citation | Transferability to Frankenrace 3D |
|---|---|---|---|
| **Renderer & Color Pipeline** | Three.js `0.160.1` `WebGLRenderer`, MSAA (`antialias: true`), DPR capped at `1.6`, `SRGBColorSpace`, `ACESFilmicToneMapping` (`exposure = 1.08`), exponential distance fog `FogExp2("#17232b", 0.0115)`. | `rx7-drift/src/scene.ts:37-52` | **Direct 1:1 port** in WGSL: 4× MSAA render target (optional toggle on low-end Wasm) + ACES Filmic tone-mapping + exponential height/distance fog tuned per `LightMode` (`Day`/`Dusk`/`Night`). |
| **Shadows** | Single `DirectionalLight` with `2048×2048` `PCFSoftShadowMap`, tight `38m × 46m` ortho frustum (`left/right = ±19`, `top/bottom = ±23`), `bias = -0.0004`, `normalBias = 0.025`, `radius = 2`. Shadow camera follows the car snapped to `1/32 m` texel increments to eliminate shimmer; `shadowMap.autoUpdate = false` refreshed only when `casterMoved`. | `rx7-drift/src/scene.ts:47-49, 545-559`; `rx7-drift/src/game.ts:832-839, 910-915` | **Direct 1:1 port** in WGSL: 2048² depth pass with texel-snapped ortho frustum (or 2-cascade CSM for long racing sightlines) + 9-tap PCF filtering. |
| **IBL / Car Paint Reflections** | **Key visual secret:** Generates a procedural `PMREMGenerator` environment cubemap at startup from a synthetic `envScene` containing bright un-tonemapped ceiling fluorescent strips (`0xf2ffe9`) and colored red/teal side bounce panels (`0xa34234`, `0x6ca7b7`). Combined with `MeshPhysicalMaterial` (`metalness: 0.64, roughness: 0.27, clearcoat: 1.0, clearcoatRoughness: 0.13`), this puts crisp moving specular streaks across curved car panels. | `rx7-drift/src/scene.ts:575-597`; `rx7-drift/src/rx7.ts:31-37` | **High-leverage 1:1 port:** Bake/compute 3 compact prefiltered PMREM cubemaps (`Day` sky+sun, `Dusk` sunset horizon, `Night` city lights + overhead strips) on GPU once at startup (~150 LOC WGSL compute/render pass). |
| **Scene Lighting** | 1 `HemisphereLight` (`0xc6e2ec` / `0x494b46`, intensity `2.05`), 1 shadow-casting `DirectionalLight` (`2.7`), 4 non-shadow `PointLight`s (2 overhead warm, 1 red, 1 teal), plus un-tonemapped emissive fixture strips (`MeshBasicMaterial` with `toneMapped: false`). | `rx7-drift/src/scene.ts:96-108, 535-574` | **Direct port**, extended with dynamic nearby streetlamps culled from `CityMapSpec::streetlamps_world` (already 763–1,277 lamps/city!) — e.g. top 8–16 nearest point lights in a uniform/storage buffer. |
| **Planar Floor Reflection** | True mirrored-camera offscreen render pass (`640×400` / 48% viewport capped at `768×480`, `HalfFloatType` if supported, clip plane at `y = 0.03`), composited on a `y = 0.008` plane via custom GLSL 5-tap box blur + Fresnel `pow(1 - viewDir.y, 3)` alpha (`0.055 + f * 0.16`). | `rx7-drift/src/render.ts:6-110` | **Does NOT generalize to hilly tracks!** Planar mirror reflections require a single flat plane (`y = 0`). Works only on flat Dijon or indoor showrooms; on sloped MC3 streets (`±8 m`), replace with **IBL cubemap + wet-asphalt roughness/specular modulation driven by `languages/glsl/wet.frag`**. |
| **Car Geometry & Materials** | Procedural lofted body (`112×20` top shell with Gaussian fender bulges, side skins with circular wheel-well cutouts, `CatmullRomCurve3` arch lips & panel seams, curved canopy glass, pop-up headlamps, 4 circular tail lamps, 5-spoke wheels with stationary calipers, Canvas2D license plate/badge decals). Static parts merged per material via `mergeMeshGeometry` to cut draw calls to ~10/car. | `rx7-drift/src/rx7.ts:17-760`; `rx7-drift/src/parked-car.ts:7-302`; `rx7-drift/src/mesh-merge.ts:10-50` | **Ideal fallback/Stage-1 recipe** for procedural vehicles, AND exact material-batching blueprint for re-baking the 1,262 donor GLBs (separate body vs 4 spinning/steering wheel pivots). |
| **Dynamic Car Lights & Grounding** | Brake lights modulate `emissiveIntensity` (`0.32 -> 2.0`); soft radial-gradient `contact` shadow quad (`3.4m × 6.2m`, `y = 0.016`) anchors the car independent of shadow-map resolution; additive radial `headPool` quad (`4.6m × 11m`, `y = 0.019`) projects headlamp spill on the floor. | `rx7-drift/src/scene.ts:748-796`; `rx7-drift/src/game.ts:850-860` | **Direct port**, conformed to road pitch/elevation (`elevation_and_grade_at`) using `CarModelSpec::headlamps` / `taillamps` and `CarState::braking_visual`. |
| **Environment & Ground** | Single flat `76m × 92m` concrete floor with procedural `2048×2048` Canvas2D texture (noise, stains, joints, stall paint, pre-baked rubber) + `256×256` tiled bump map; batched static `BoxGeometry` walls/columns/beams/skyline + Canvas2D signs. | `rx7-drift/src/scene.ts:181-692` | Frankenrace's worlds are `2.7–3.7 km` open cities + a circuit, not a `76×92 m` room — requires chunked/extruded geometry instead of a single floor texture. |
| **Skid Marks & Tire Smoke** | Pre-allocated ring buffer of `1,800` dynamic skid quads (`polygonOffset`, `opacity: 0.51`) sampled at 60 Hz; `112`-particle `Points` smoke buffer with custom perspective-scaled soft-disc shader (`pow(1 - d², 2) * vAlpha`). | `rx7-drift/src/tire-effects.ts:15-243` | **Direct port** driven directly by `sim.fx.skids`, `sim.fx.particles`, and per-wheel `CarState::wheel_skidding[4]` (rendered as camera-facing instanced quads in WGSL since `PointList` size is locked to `1 px` in WebGPU!). |
| **Camera Rig** | 3 modes (Chase `7.4m / h 3.15m`, Wide `10.2m / h 4.7m`, Bonnet `z+1.15m / h 1.12m`) + mouse-drag/button orbit yaw; exponential heading lag (`exp(-dt * 4.7)`), speed look-ahead (`2.7 + speed * 0.07`), speed-reactive FOV (`59° + min(5, speed * 0.15)`), ray-vs-AABB `cameraCollision`. | `rx7-drift/src/game.ts:436-448, 792-909` | **Direct port**, paired alongside Frankenrace's existing broadcast views (`Wide`, `Stand`, `Entry`, `Exit`, `Service`). |
| **Post-Processing** | **None.** Zero bloom pass, zero motion blur, zero SSAO, zero SSR. | `rx7-drift/src/render.ts:71-100` | Proves that clean clearcoat PBR + procedural IBL + sharp shadows + ACES tone mapping delivers ~90% of the visual impact without heavy post-FX passes. |

> **Important WebGPU Portability Detail:** `rx7-drift` uses WebGL `gl_PointSize` for tire smoke (`tire-effects.ts:117`). In WebGPU / `wgpu`, `PrimitiveTopology::PointList` always renders 1-pixel points; tire smoke and sparks in `wgpu` must use **instanced camera-facing billboard quads** (trivial in a vertex shader: 4 vertices per instance, ~20 lines of WGSL).

---

## 2. Frankenrace Current Render Pipeline & 3D Readiness Audit

### 2.1 Locked Dependency Stack (`Cargo.toml` & `Cargo.lock`)

Verified directly from `Cargo.toml:1-35` and `Cargo.lock`:

| Crate | Locked Version | Role in Frankenrace |
|---|---|---|
| `wgpu` / `wgpu-core` / `wgpu-hal` | `30.0.2` (feature `glsl`) | GPU abstraction (Metal on macOS, WebGPU on Wasm) |
| `naga` | `30.0.2` | Shader compiler (WGSL + GLSL ES frontend for `wet.frag`) |
| `vello` / `vello_shaders` | `0.12.1` | Compute-based 2D vector renderer (HUD, UI, current 2D canvas) |
| `imaging` / `imaging_vello` / `imaging_wgpu` | `0.0.2` / `0.0.3` / `0.0.3` | Retained scene recording & `wgpu` renderer/external-image traits |
| `xilem` / `xilem_core` | `0.5.0` | Reactive desktop UI framework |
| `masonry` / `masonry_core` / `masonry_winit` | `0.5.0` | Widget tree, layout, accessibility, `winit` + `wgpu` host |
| `winit` | `0.30.13` | Native desktop windowing & event loop |
| `peniko` / `kurbo` / `parley` | `0.6.1` / `0.13.1` / `0.12.0` | Color/image types, 2D geometry, text shaping |

### 2.2 Current Rendering Architecture (Desktop & Wasm)

- **Native Desktop (`crates/frankenrace-app/src/lib.rs:221-252`, `crates/frankenrace-ui/src/lib.rs:27-75`):**
  - `FrankenraceApp` implements `winit::application::ApplicationHandler<MasonryUserEvent>` and forwards events to `MasonryState::new::<VelloRenderer>(...)`.
  - Xilem lays out a `flex_row` containing `race_stage` (a `zstack` with a `canvas(...)` widget plus `grid_sheet_overlay`, `result_sheet_overlay`, `replay_controls_overlay`) and `pit_wall_rail` (`crates/frankenrace-ui/src/pit_wall.rs`, 1,246 LOC).
  - A `tokio::time::interval(16ms)` task ticks `state.tick_frame()`; the `canvas` widget calls `frankenrace_render::render_race_canvas(...)` (`crates/frankenrace-render/src/world.rs:482-683`) to record 2D vector + raster draw commands into `imaging::record::Scene`.
- **WebAssembly (`crates/frankenrace-app/src/wasm.rs:243-570`, `web/index.html`, `Trunk.toml`):**
  - Pure Rust (`wasm-bindgen`, `web-sys`) with zero authored JS/TS — strictly enforced by `scripts/check-docs.py:172-181`, which fails CI if any `*.js|cjs|mjs|ts|tsx|jsx` exists outside `target/`, `_site/`, `.git/`, `dist/`.
  - `run_webgpu_app()` *already* initializes its own `wgpu::Instance`, `wgpu::Surface` (`#frankenrace-canvas`), `wgpu::Device`, `wgpu::Queue`, an offscreen `vello_tex` (`Rgba8Unorm`, `STORAGE_BINDING | TEXTURE_BINDING`), `vello::Renderer`, and a custom WGSL fullscreen blit pipeline (`BLIT_WGSL`, `wasm.rs:27-50, 310-382`).
  - Controls & pit wall live in declarative HTML (`web/index.html`) driven by Rust `web-sys` event listeners.
- **30-Language Coupling Audit (`languages/manifest.json:1-32`):**
  - 29 of the 30 languages run inside `frankenrace-runtimes` / `frankenrace-sim` / `frankenrace-audio` and are completely orthogonal to 2D vs 3D rendering.
  - **Only 1 language touches the renderer:** **GLSL ES** (`languages/glsl/wet.frag`), evaluated by `crates/frankenrace-render/src/wet_surface.rs:11-691`. Currently, `GpuWetPipeline::try_new()` spins up a *separate* headless `wgpu::Device` on desktop and performs synchronous GPU-to-CPU readback (`staging_buf.map_async` + `device.poll`, `wet_surface.rs:381-409`) to hand an `ImageData` to Vello, while Wasm falls back to `CpuWetFallback` (`wet_surface.rs:424-555`). Moving to a shared `wgpu` 3D renderer actually **improves** this: `wet.frag` can render directly to a GPU-resident wetness texture on the shared device (zero CPU readback, GPU-accelerated on both desktop and Wasm, still incrementing `rt.count("GLSL ES")`).

### 2.3 What 3D Data Frankenrace Already Has

| 3D Channel / Data | Exact Source Location | Details |
|---|---|---|
| **Chassis 6-DOF Attitude** | `crates/frankenrace-sim/src/chassis_suspension.rs:102-109` | `BodyAttitude { roll_rad, roll_rate_rad_s, pitch_rad, pitch_rate_rad_s, heave_m, heave_rate_mps }` — already used to fake 2D sprite skew in `world.rs:572-589`. |
| **Per-Wheel Kinematics & Telemetry (`[FL, FR, RL, RR]`)** | `crates/frankenrace-sim/src/dynamics.rs:42-56, 83` | `steer_rad`, `camber_rad`, `omega_rad_s`, `temp_c`, `locked`, `abs_active`, `slip_angle_rad`, `slip_ratio`, `on_grass`, `on_curb`, `load_n`. |
| **Motorcycle Lean** | `crates/frankenrace-sim/src/dynamics.rs:75, 220-222` | `lean_rad` computed physically for bikes (`is_bike()`). |
| **Full Vehicle Physical Envelope** | `crates/frankenrace-sim/src/vehicle.rs:273-360` | `length_m`, `width_m`, `visible_width_m`, `height_m`, `wheelbase_m`, `front_overhang_fraction`, `front_track_m`, `rear_track_m`, `tire_radius_m`, `cg_height_m`, `active_wing_rear_area_m2`. |
| **Lighting & Paint Anchors** | `crates/frankenrace-sim/src/car_catalog.rs:86-111`; `types.rs:333` | Per-car `headlamps: Vec<[f64; 2]>`, `taillamps: Vec<[f64; 2]>`, `accent_hex`, `vehicle_class`, `braking_visual`. |
| **Track Centerline, Widths & Elevation** | `crates/frankenrace-sim/src/track_catalog.rs:153-234` | 320 stations `(pts_x_m, pts_z_m, elevation_m, half_w_m)` on all 22 MC3 routes, plus C¹-continuous monotone cubic Hermite `elevation_and_grade_at(station)` and `Barriers::limit(s, side)`. |
| **City Streetlamp Coordinates** | `crates/frankenrace-sim/src/track_catalog.rs:122` | Exact world positions of MC3 streetlamps: San Diego `1,277`, Detroit `1,256`, Tokyo `869`, Atlanta `763`. |
| **FX & Race Props** | `crates/frankenrace-runtimes/src/ffi.rs:121-145`; `world.rs:550-675` | `SkidMark`, `Particle` (smoke, turf, sparks, boost), start/finish gantry + Verilog red lights, Piet roof proximity signal, pit crew stall poses, 6-sector rain & wetness (`sim.showers`, `sim.water`). |
| **3D Donor Vehicle Meshes (Offline)** | `/Users/nicolas/Documents/github/carmodels/dealership/public/` (`tools/carmodels/bake_cars.py:4`) | All 1,262 vehicles come from real GLBs (~1.32 GB total across GT4, GT1, MC3, MCLA, FR2) with separate named wheel nodes. |
| **3D Donor MC3 City Decoder (Offline)** | `tools/mc3maps/bake_maps.py:997-1174` + `reference/mc3.iso` | Full PS2 room + static-instance triangle/UV/texture decoder already builds all 4 complete 3D textured cities in Blender (1,036–1,356 decoded textures/city cached in `.afk/map_bake_cache/tex_*`). |

### 2.4 What Is Genuinely Missing for 3D

1. **Sim-to-3D Elevation Accessors & Dijon Elevation:**
   - `RouteSpec::elevation_and_grade_at` (`track_catalog.rs:197`) is currently `pub(crate)`; it needs a `pub` wrapper (or per-frame `world_elevation_m` + road pitch/normal exposed directly for each car, skid, and particle).
   - Dijon-Prenois (`track_catalog.rs:433-447`, `tools/track-study/circuit.json`) is strictly 2D (`elevation_m` is empty, `grade_at` returns `0.0`). For 3D, Dijon either renders flat (`y = 0`) initially or gets a 320-station elevation profile authored from real Dijon-Prenois topographic data (~30 m vertical relief in reality).
2. **2.5D Physics Boundaries (What `frankenrace-sim` Does *Not* Model):**
   - **No road banking / cross-slope camber:** `gradient_at` (`track_catalog.rs:181-194`) is explicitly constant across lateral cross-sections (`lat`). Visual road ribbons should stay level laterally (matching physics) so tires never float or sink on one side.
   - **No multi-level / overpass vertical collision or airborne jumping:** All 22 MC3 routes are filtered to be 2D-non-self-intersecting (`segs_intersect_2d` in `bake_maps.py`) with `sky_clear >= 0.70`, and car physics run on the 2D `(x, y)` plane with projected longitudinal grade gravity. In full 3D MC3 cities, bridges/overpasses exist visually nearby, so camera collision and route curbs must prevent driving off bridges or clipping into overpasses.
   - **Wheel spin angle integration:** `CarState` tracks `dynamics.wheels[i].omega_rad_s` (`rad/s`), not integrated cumulative wheel spin angle per wheel — trivially accumulated in the 3D render state (`wheel_spin[i] += omega_rad_s * dt`).
3. **Runtime-Ready 3D Assets:**
   - Raw donor GLBs from `carmodels` are **not** runtime-ready: GT4 models average ~387 raw materials & 175 images per car (PS2 palette splits), MCLA models reach 96,332 triangles and 4–13 MB each, and total size is ~1.32 GB. They require an offline optimization/atlasing/wheel-pivot normalization bake step.
   - MC3 cities have 1,036–1,356 individual textures per city; real-time 3D streaming requires spatial chunking (matching the existing 160m tile grid) + texture atlasing/arrays + LOD/distance culling.
4. **3D Graphics Infrastructure:**
   - Perspective projection, depth buffer (`Depth32Float`), PBR/clearcoat + IBL shaders, shadow map pass, 3D skybox/atmosphere (`Day`/`Dusk`/`Night`), 3D rain streaks, 3D camera rig (Chase/Wide/Bonnet/Orbit + 3D versions of Broadcast/Pit Grandstand/Replay cameras), and 3D viewport composition into Xilem/Masonry and Wasm.

---

## 3. Architectural Avenues Analysis

### Avenue A: Custom `wgpu 30` 3D Renderer Composed with Existing Xilem/Masonry + Vello + Wasm

**Verdict: Strongly Recommended (Best Architectural Fit)**

#### Verified Desktop Integration Seam (`masonry_winit 0.5.0` + `imaging_vello 0.0.3` + `vello 0.12.1`)

Direct inspection of the installed Cargo registry sources reveals **first-class native `wgpu 30` hooks** already built into Masonry 0.5 and `imaging_vello 0.0.3`:

1. **`MasonryState::new::<Renderer>` is generic over `imaging_wgpu::TextureRenderer`:**
   - In `masonry_winit-0.5.0/src/event_loop_runner.rs:267-293`, `MasonryState::new::<Renderer>` constructs the renderer via `Renderer::create(handle.adapter, handle.device, handle.queue)` (`imaging_wgpu-0.0.3/src/lib.rs:206-245`).
   - In `crates/frankenrace-app/src/lib.rs:235`, replacing `MasonryState::new::<VelloRenderer>(...)` with `MasonryState::new::<FrankenraceRenderer>(...)` gives our 3D renderer **the exact same `wgpu::Adapter`, `wgpu::Device`, and `wgpu::Queue`** that `VelloRenderer` uses.
   - Additionally, `MasonryState::add_wgpu_features` / `set_wgpu_limits` (`event_loop_runner.rs:333-373`) and `AppDriver::on_wgpu_ready(&mut self, wgpu: &WgpuContext<'_>)` (`app_driver.rs:26-40, 111`) allow requesting extra `wgpu` features/limits cleanly before device creation.

2. **Two Zero-CPU-Readback Composition Strategies on Desktop:**

   - **Option A1 — `imaging::ExternalImage` via `VelloRenderer::bind_image` (Simplest, 100% Xilem-native):**
     - `imaging_vello::VelloRenderer` implements `imaging_wgpu::TextureImageRenderer` (`imaging_vello-0.0.3/src/lib.rs:656-696`).
     - Calling `vello_renderer.bind_image(&handle, &scene3d_texture)` binds any same-device `Rgba8Unorm` texture with `TextureUsages::COPY_SRC` via `vello::Renderer::override_image` (`imaging_vello-0.0.3/src/lib.rs:333-356`, `vello-0.12.1/src/lib.rs:538-600`).
     - In `crates/frankenrace-ui/src/lib.rs:33`, the Xilem `canvas(...)` widget draws that `ExternalImage` handle at `(0, 0)` and then draws the existing Vello HUD, minimap, labels, `grid_sheet_overlay`, `result_sheet_overlay`, and `replay_controls_overlay` directly on top — preserving 100% of Xilem layout, clipping, hit-testing, accessibility, and pit-wall chrome.
     - **Verified Constraints:** (a) Vello's image atlas max dimension is `MAX_ATLAS_SIZE = 8192` (`vello_encoding-0.12.1/src/image_cache.rs:10`), so even Retina 2× 4K viewports fit, *however* `VelloRenderer::render_to_view` re-copies the override texture into the atlas every frame (`imaging_vello-0.0.3/src/lib.rs:331-343`); (b) the texture must be `Rgba8Unorm` (not `Rgba8UnormSrgb`), so the 3D fragment/tonemap pass must encode linear → sRGB explicitly before writing.

   - **Option A2 — Direct GPU Composite inside `FrankenraceRenderer::render_source_into_texture` (Zero Atlas Copy, Lowest Latency):**
     - On each frame, `masonry_winit` calls `renderer.render_source_into_texture(&mut scene, target)` where `target.view` is an `Rgba8Unorm` texture with `STORAGE_BINDING | TEXTURE_BINDING | COPY_DST | RENDER_ATTACHMENT` (`vello_util.rs:319-339`, `event_loop_runner.rs:680`).
     - `FrankenraceRenderer` can: (1) render the 3D viewport into a dedicated offscreen `scene3d_tex` (with 4× MSAA resolve), (2) render Masonry/Vello into an offscreen `vello_tex` (leaving the race-stage canvas background transparent by punching out/clearing the race rect or using `window.base_color = Color::TRANSPARENT`), and (3) run a single trivial WGSL fullscreen composite pass into `target.view` that blends `vello_tex` over `scene3d_tex` inside the race-stage subrect!
     - **Benefit:** Zero atlas copy overhead, scales effortlessly to 5K Retina displays, and mirrors the exact Wasm pipeline below.

3. **Verified WebAssembly Integration (`crates/frankenrace-app/src/wasm.rs`):**
   - `wasm.rs:257-388` already owns `wgpu::Device`, `wgpu::Queue`, `wgpu::Surface`, `vello_tex`, and `BLIT_WGSL`.
   - Adding 3D on Wasm requires **zero architectural change**: render the 3D scene into a `scene3d_tex` (or directly to the swapchain frame), run Vello HUD into `vello_tex` with `base_color: Color::TRANSPARENT` (`wasm.rs:516`), and alpha-blend `vello_tex` over `scene3d_tex` inside `BLIT_WGSL` (`wasm.rs:47-49`, changing `blend: None` at `wasm.rs:370` or sampling both textures in one fragment pass).
   - **Shared Core Crate:** A single pure-Rust `crates/frankenrace-render3d` crate (depending only on `wgpu`, `glam`, `bytemuck`, `gltf`, `frankenrace-sim`) drives **both** desktop and Wasm with identical WGSL shaders and zero JS/TS!

- **Strengths:** Zero `wgpu` version conflict (`wgpu 30.0.2`), preserves 100% of Xilem/Masonry Pit Wall + Vello HUD + 30 languages + `macos_wheel.rs` + `wasm.rs`, tiny binary/Wasm overhead (~300–500 KB added to Wasm), fast incremental compiles, full control over automotive clearcoat + IBL + `wet.frag` integration.
- **Weaknesses:** We author and maintain ~2,500–4,000 LOC of Rust + WGSL rendering code (camera, PBR+clearcoat shader, IBL baker, shadow map, glTF loader, instanced billboards/skids) rather than inheriting an engine's scene graph.

---

### Avenue B: Bevy (`bevy 0.18` / `bevy_render` App Shell)

**Verdict: Viable only for a full-app rewrite; poor fit for Frankenrace's current architecture**

- **Current Release & `wgpu` Compatibility (Primary-Source Verified):**
  - Bevy 0.16 ships with `wgpu 24`, Bevy 0.17 with `wgpu 26`, and **Bevy 0.18** ships with **`wgpu 27.0.x`** (`crates.io/crates/bevy`, [Bevy 0.18 release / GitHub](https://github.com/bevyengine/bevy)).
  - Frankenrace's `Cargo.lock` pins **`wgpu 30.0.2`** via `vello 0.12.1` and `masonry 0.5.0`. Because `wgpu 27` and `wgpu 30` have incompatible types, **you cannot share a GPU device between Bevy 0.18 and Masonry 0.5 / Vello 0.12.1**.
  - Companion crates for Bevy 0.18 exist — `bevy_vello 0.13.x` ([github.com/linebender/bevy_vello](https://github.com/linebender/bevy_vello)) and `bevy_egui 0.39.x` ([github.com/vladbat00/bevy_egui](https://github.com/vladbat00/bevy_egui)) — but they require running **Bevy as the top-level window/event-loop/ECS host**.
- **Impact on Frankenrace:**
  - **Destroys the Xilem 0.5 + Masonry 0.5 desktop UI:** All `1,904 LOC` of `crates/frankenrace-ui` (`lib.rs`, `pit_wall.rs`, `overlays.rs`, `state.rs`, `theme.rs`) would have to be rewritten in `bevy_egui` or `bevy_ui`, and `macos_wheel.rs` (`objc2-game-controller`) would need re-wiring into Bevy's input schedules.
  - **Wasm WebGPU weight & compile times:** Bevy 0.18 supports `wasm32-unknown-unknown` with `features = ["webgpu"]` (or `"webgl2"` fallback), which is a genuine advantage for non-WebGPU browsers; however, Bevy pulls ~400+ crates, dramatically increasing clean build times and producing significantly larger `.wasm` binaries (typically 15–30+ MB unstripped / 5–12 MB compressed).
  - **ECS impedance mismatch:** `WeekendSim` is already a deterministic, self-contained simulation struct coordinating 30 native language FFI runtimes (`frankenrace-runtimes`). Wrapping it in Bevy ECS means mirroring `WeekendSim` into Bevy components every frame while fighting Bevy's asset/schedule ownership.
- **When Avenue B would make sense:** Only if the user explicitly decided to **retire Xilem/Masonry** and turn Frankenrace into a Bevy-first 3D game with `bevy_egui` pit wall and free built-in glTF PBR, CSM shadows, clearcoat (`StandardMaterial::clearcoat`), bloom, and WebGL2 fallback.

---

### Avenue C: Mid-Level Rust 3D Engine Crates (`three-d`, `rend3`, `Fyrox`)

**Verdict: Disqualified across all three candidates**

| Crate | Latest Version | Graphics Backend | `wgpu` Compatibility vs Frankenrace (`30.0.2`) | Assessment |
|---|---|---|---|---|
| **`rend3`** | `0.3.0` (`crates.io/crates/rend3`) | `wgpu` | **`wgpu 0.12`** (18 major versions behind!) | **Disqualified.** Officially flagged **`MAINTENANCE MODE`** on GitHub (`BVE-Reborn/rend3`); no active releases for modern `wgpu`. |
| **`three-d`** | `0.19.0` (`crates.io/crates/three-d`, `github.com/asny/three-d`) | **OpenGL / WebGL2 (`glow`)** | **None (does not use `wgpu`)** | **Disqualified.** Cannot share a `wgpu`/Metal device with Masonry/Vello or WebGPU in `wasm.rs`; macOS deprecated OpenGL 4.1 in macOS 10.14. |
| **`Fyrox`** | `1.0.0` (`fyrox.rs`, `github.com/FyroxEngine/Fyrox`) | Default **OpenGL 3.3 / GLES 3.0**; new opt-in `fyrox-graphics-wgpu` (`backend_wgpu`) | Incompatible / engine-owned `wgpu` lifecycle | **Disqualified.** Full monolithic game engine with its own editor, scene graph, UI (`fyrox-ui`), and event loop; `backend_wgpu` is newly introduced behind a feature flag. Carries all the disruption of Bevy without Bevy's `wgpu`/WebGPU maturity or `bevy_vello` ecosystem. |

---

### Avenue D: Staged 2.5D / Tilted-3D / Procedural-3D Hybrid (Execution Strategy)

**Verdict: Strongly Recommended as Phase 1 on top of Avenue A**

Rather than blocking 3D until all 1,262 GLBs and all 4 MC3 3D cities are re-exported and QA'd, Avenue D makes **100% of Frankenrace's catalog playable in real 3D on Day 1** using the exact procedural playbook proven in `rx7-drift`:

1. **Extruded 3D Track Ribbons (All 23 Routes Immediately):**
   - For every route (`TRACK_N = 320` stations), extrude a smooth C¹ road mesh directly from `(pts_x_m, pts_z_m, elevation_m, half_w_m)` + `Barriers::limit` (with UV tiling along arc-length `s`), 3D painted rumble kerbs (`TrackData::kerbs`), concrete/steel guardrails or city curb walls, checkered start/finish line, 3D start/finish gantry with live Verilog red lamps, and procedural terrain/water skirts.
   - Even before importing full 3D MC3 city buildings, draping the existing city tile textures (`assets/maps/<city>/overview.webp` / `t_<gx>_<gz>.webp`) onto a ground skirt outside the ribbon + extruding simple streetlamp poles from `city.streetlamps_world` gives instant spatial grounding and skyline cues.
2. **Procedural `rx7-drift`-Grade Parametric 3D Vehicle Generator (All 1,262 Vehicles Immediately):**
   - Generate clean, clearcoat-shaded 3D vehicle meshes parameterized directly by `RunningGear` (`length_m`, `width_m`, `height_m`, `wheelbase_m`, `front_overhang_fraction`, `front_track_m`, `rear_track_m`, `tire_radius_m`) and `CarModelSpec` (`vehicle_class`, `accent_hex`, `headlamps`, `taillamps`, `is_bike()`).
   - 5–6 body archetypes (`coupe/sports`, `sedan/hatchback`, `racecar/LMP`, `suv/pickup`, `muscle/classic`, `motorcycle`) using `rx7.ts`'s exact lofted cross-section + wheel-well cutout + curved canopy + 5-spoke wheel technique — driven live by `BodyAttitude` (`roll_rad`, `pitch_rad`, `heave_m`), `lean_rad`, and `wheels[4]` (`steer_rad`, `camber_rad`, `omega_rad_s`).
3. **Seamless Upgrade Hook:** Any vehicle with a runtime-baked 3D GLB (Avenue E) transparently overrides its procedural proxy, and any city with chunked 3D building geometry layers directly around the extruded road network!

---

### Avenue E: Asset Strategy for 1,262 Vehicles & 23 Routes (4 MC3 Cities + Dijon)

#### E.1 Empirical Inventory of Existing 3D Donor Assets on Disk

Audited directly from `/Users/nicolas/Documents/github/carmodels/dealership/public/` and `tools/carmodels/bake_cars.py`:

| Donor Game | Non-Traffic GLBs | Raw Disk Size | Sampled Tri Range | Median File / Mats / Imgs | Separate Wheel Nodes? | Real-Time Readiness |
|---|---|---|---|---|---|---|
| **Gran Turismo 4** (`gran-turismo-4`) | 730 | 533.7 MB | 4,073 – 7,350 | 617 KB · **387 mats · 175 imgs** | **10/10** (`wheel_front_left`, `tire_*`) | Polycount ideal; **must merge/atlas materials** (387 draw calls raw!). |
| **Gran Turismo 1** (`gran-turismo`) | 342 | 212.3 MB | 500 – 815 | 548 KB · 29 mats · 24 imgs | **10/10** (`Native wheel 0..3`) | Ultra-light polycount; easy material merge. |
| **Midnight Club 3** (`midnight-club-3-remix`) | 94 | 262.3 MB | 5,891 – 10,262 | 2,857 KB · 69 mats · 8 imgs | **10/10** (`whl_*_rim_0`, `whl_*_tire_0`) | Good polycount; texture compression + material merge needed. |
| **Midnight Club LA** (`midnight-club-los-angeles`) | 65 | 253.3 MB | **9,298 – 96,332** | 4,102 KB · 131 mats · 48 imgs | **10/10** (`steer_whl0_lod_0`, `whld_stk_*`) | **High-poly (Xbox 360/PS3)**; requires Blender decimation to ~10k tris + texture resize. |
| **Ford Racing 2** (`ford-racing-2`) | 35 | 56.9 MB | 8,778 – 14,456 | 1,665 KB · 23 mats · 21 imgs | **10/10** (`WHEEL_BACK_RIGHT_*`, `HUB_*`) | Good polycount; hide `WHEEL_MOVING_*` blur discs, keep static rims, merge materials. |
| **Total** | **1,266** non-traffic (1,307 incl. 41 MCLA traffic; 1,262 in catalog) | **~1.32 GB** | 500 – 96,332 | Median ~655 KB | **50/50 sampled (100%)** | **Requires offline `bake_cars_3d.py` runtime-optimization pass.** |

#### E.2 Vehicle Asset Pipeline (`tools/carmodels/bake_cars_3d.py`)

Because `tools/carmodels/bake_cars.py` *already* runs Blender 5.2 headless with every per-game geometry/material/paint/centering repair implemented (`bake_cars.py:1-1386`), exporting runtime 3D GLBs is a natural sibling script (`bake_cars_3d.py`) using a **3-tier rollout**:

- **Tier 0 (Day 1 — 0 MB extra):** Procedural `rx7-drift`-style archetypes for all 1,262 cars + bikes.
- **Tier 1 (Hero Pack — ~2–4 MB):** Re-bake the 4 default grid cars + 12–20 flagship cars (e.g., RX-7 FD3S, 350Z, R8, Aston Vantage, GT-R, NSX, Mustang, 1 motorcycle) into standardized runtime GLBs to validate visual parity against `rx7-drift`.
- **Tier 2 (Full 1,262-Car Catalog — ~120–180 MB total, lazy-loaded per selected car):**
  For each GLB in Blender:
  1. Apply existing `bake_cars.py` orientation, centering, paint, and glass/emissive material repairs.
  2. Split hierarchy cleanly into **5 nodes**: `body_shell`, `wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr` (re-centering each wheel's mesh vertices around its own bounding-box pivot so `frankenrace-render3d` can apply `steer_rad`, `camber_rad`, and `omega_rad_s` uniformly across all 5 donor games!).
  3. Collapse raw materials into **≤ 6 standardized draw buckets** (`paint_clearcoat`, `glass`, `trim_rubber`, `chrome_metal`, `emissive_headlamp`, `emissive_taillamp`, plus optional `livery_albedo` baked to a single `512×512` WebP/PNG atlas).
  4. Decimate meshes exceeding `12,000` tris (primarily MCLA) and quantize attributes (`KHR_mesh_quantization` / `u16` normals & UVs).
  5. **Resulting footprint:** ~80–150 KB per car GLB (~120–180 MB total on disk/CDN), fetched lazily on demand in Wasm via `fetch()` exactly like `assets/cars/` WebPs today (`wasm.rs:498-500`) — keeping initial Wasm load tiny (only 4 cars on the grid = ~450 KB!).

#### E.3 Track & City Environment Strategy (Dijon + 4 MC3 Cities)

Audited from `tools/mc3maps/bake_maps.py` and `.afk/map_bake_cache/`:

| Environment | Existing 3D Source | Cached Texture Count & Size | Recommended 3D Strategy |
|---|---|---|---|
| **Dijon-Prenois GP** (`dijon-prenois`) | 2D centerline (`tools/track-study/circuit.json`) + `venue-{day,dusk,night}.webp` (3.0 MB total) | 3 venue plates + `surface-map.png` | **Procedural 3D circuit:** Extruded asphalt ribbon + red/white kerbs + Armco barriers + pit lane/garages/grandstand + 3D gantry + surrounding grass/gravel terrain skirt (can drape `venue-*.webp` outside the track or use procedural grass/trees). Optionally author real Dijon elevation curve later. |
| **San Diego** (`san-diego`) | Full PS2 3D city decoded by `bake_maps.py:997-1174` (`234` active 160m tiles, `1,277` lamps) | 1,356 PNGs (13.0 MB) | **Phase 1:** Extruded 3D route ribbon with real `elevation_m` + streetlamps + draped overview/tile skirt. **Phase 2:** Extend `bake_maps.py` to export chunked 3D city meshes (`assets/maps/<city>/chunks/c_<gx>_<gz>.glb`) matching the existing 160m tile grid! |
| **Atlanta** (`atlanta`) | Same (`231` tiles, `763` lamps, `8.6 m` max relief) | 1,182 PNGs (12.7 MB) | Same 2-phase strategy. |
| **Detroit** (`detroit`) | Same (`252` tiles, `1,256` lamps) | 1,036 PNGs (12.1 MB) | Same 2-phase strategy. |
| **Tokyo** (`tokyo`) | Same (`327` tiles, `869` lamps, `12.4 m` max relief) | 1,130 PNGs (11.4 MB) | Same 2-phase strategy; Tokyo's night neon + bridges are the ultimate visual showcase matching `rx7-drift`! |

**Critical Engineering Constraint for Full 3D MC3 Cities:**
Raw PS2 cities contain `1,036–1,356` small textures per city (`64×64` to `256×256` each). Rendering them naively would require >1,000 bind groups/draw calls per frame. In the offline chunk exporter, **pack each 160m cell's textures into 1–2 `1024×1024` or `2048×2048` texture atlases** (or a `texture_2d_array` with UV atlas remapping in Blender/Python) and merge static geometry per chunk into 2 draw calls (opaque + alpha-cutout) — bringing an entire 9–25 chunk visible city horizon down to **~20–50 draw calls** and **~15–25 MB** per city!

---

## 4. Honest Difficulty & Effort Breakdown by Subsystem

Assuming a single strong Rust/graphics engineer (or agent-assisted sprint cadence), with zero shortcuts on Wasm/Desktop parity or the zero-JS/TS constraint:

| Subsystem | Difficulty | Estimated Effort | Core Technical Work | Main Gotchas |
|---|---|---|---|---|
| **1. Sim-to-3D Data Bridge** | **Low** | **1–3 days** | Expose `elevation_and_grade_at(s)` publicly; compute per-car world `(x, y_elev, z)` + road slope pitch + accumulated 4-wheel spin angles; pass `RenderSnapshot3d` into renderer; map existing `CameraView` + add `Chase`/`Bonnet`/`Bumper`/`Orbit`. | Sign conventions! Sim uses 2D `(x, y)` with `WORLD_UNITS_PER_METER = 10.11`, right-handed `BodyAttitude` (+x fwd, +y left, +z up), while `wgpu` 3D typically uses +Y up (`x_m`, `elev_m`, `z_m`). Lock one canonical coordinate transform helper with unit tests. |
| **2. Rendering Pipeline & Xilem/Masonry/Wasm Integration** | **Medium** | **1–2 weeks** | Create `crates/frankenrace-render3d` on `wgpu 30.0.2`; implement `FrankenraceRenderer` (`imaging_wgpu::TextureRenderer`) wrapping `VelloRenderer` + `Renderer3d` on Desktop; wire 3D-under-Vello composite into `wasm.rs`; move `languages/glsl/wet.frag` to the shared `wgpu` device (zero CPU readback). | Retina DPR resize synchronization between Xilem `canvas` logical size and physical pixel targets; `Rgba8Unorm` manual sRGB encoding when compositing via `VelloRenderer::bind_image` vs direct blend pass; WebGPU `maxTextureDimension2D` / `SampleCount` limits across Chrome/Safari/Firefox. |
| **3. 3D Vehicle Assets**<br>• *Tier 0: Procedural (all 1,262)*<br>• *Tier 1: 1–20 Hero GLBs*<br>• *Tier 2: All 1,262 GLBs* | **Low–Med**<br>**Low–Med**<br>**Med–High** | **4–5 days**<br>**3–4 days**<br>**1–2 weeks** | Tier 0: Port `rx7.ts` lofting + 6 class templates to Rust mesh builder (~600 LOC).<br>Tier 1–2: Write `gltf` runtime loader in `frankenrace-render3d` + `tools/carmodels/bake_cars_3d.py` (wheel pivot separation, 6-bucket material merge, texture atlas, MCLA decimation, automated visual QA). | Wheel-node naming inconsistencies across 1,262 edge-case vehicles (3-wheelers, open-wheelers, motorcycles with fork-steering vs front wheel, FR2 moving-blur discs, GT4 asymmetric exhaust/doors). Needs automated QA script checking all 4 wheel pivots sit inside wheel arches. |
| **4. 3D Track & City Environments**<br>• *Phase 1: Extruded 23 routes + Dijon*<br>• *Phase 2: Full 4 MC3 3D cities* | **Medium**<br>**High** | **1 week**<br>**2–4 weeks** | Phase 1: Smooth 320-station 3D ribbon + kerbs + barriers + gantry + pit boxes + streetlamps + draped ground skirt.<br>Phase 2: Extend `bake_maps.py` to export 160m spatial chunks with packed texture atlases, alpha-cutout trees/fences, water plane, async chunk streaming on Wasm, and 3D camera-vs-building occlusion/collision. | MC3 bridges/overpasses (e.g., Tokyo Wangan, Atlanta) can clip the chase camera or mismatch slight AIB centerline smoothing vs raw PS2 road mesh height (`±0.2–0.5 m` vertical offset — requires snapping car visual height to road mesh or smoothly biasing road chunk height near the route). |
| **5. Visual Polish Matching `rx7-drift`** | **Medium** | **1–2 weeks** | Cook-Torrance PBR + Clearcoat WGSL shader; procedural PMREM IBL generator (`Day`/`Dusk`/`Night`); 2048² texel-snapped directional shadow map + PCF; dynamic streetlamp point lights; sloped 3D skid ribbons + instanced billboard tire smoke/sparks/3D rain; dynamic emissive brake lights + projected headlamp pools + contact shadow; Chase/Wide/Bonnet/Orbit camera with spring damping + speed FOV + collision; ACES Filmic tone mapping. | Replacing `rx7-drift`'s flat planar mirror pass on hilly MC3 routes: must tune wet-asphalt roughness + IBL reflection + `wet.frag` puddle mask so wet dusk/night streets look equally glossy without planar-reflection artifacts. Also replay film (`replay_render.rs`) and garage preview need clean 3D or hybrid support. |

### Total End-to-End Realistic Effort

- **Playable 3D Vertical Slice (1 hero car + Dijon + 1 MC3 route, both Desktop & Wasm):** ~2–3 weeks.
- **Full 3D Parity (All 1,262 procedural + top 20 hero GLBs, all 23 extruded routes, `rx7-drift`-level lighting/clearcoat/IBL/shadows/smoke/skids/wet asphalt/cameras):** ~4–6 weeks.
- **Complete 3D Masterpiece (All 1,262 re-baked donor GLBs + all 4 chunked 3D MC3 open-world cities):** ~8–12 weeks total.

---

## 5. Opinionated Recommendation, Phased Milestones & Risks

### Comparative Decision Matrix

| Criterion | **A + D + E: Custom `wgpu 30` + Staged Hybrid + Re-Baked Assets** | **B: Bevy 0.18 App Shell** | **C: `three-d` / `rend3` / `Fyrox`** |
|---|---|---|---|
| **Zero JS/TS (`check-docs.py`)** | Pass | Pass | Pass |
| **Preserves 30 Native Languages** | Pass (upgrades `wet.frag` to zero-readback GPU) | Pass (with FFI bridge) | Pass |
| **Preserves Xilem 0.5 + Masonry 0.5 Pit Wall** | **Yes (100% preserved)** | **No (full UI rewrite)** | **No** |
| **`wgpu 30.0.2` Compatibility** | **Native (exact match)** | **Conflict (`wgpu 27`)** | **Broken (`0.12` / OpenGL / mismatched)** |
| **Dual Desktop + Wasm WebGPU** | **Yes (shared WGSL crate)** | Yes (heavier Wasm; adds WebGL2 fallback) | Poor (`three-d` is OpenGL/WebGL2 only) |
| **Matches `rx7-drift` Visual Quality** | **Yes (purpose-built clearcoat + IBL + shadows)** | Yes (built-in PBR/clearcoat/glTF) | Mixed |
| **Time to First Shippable 3D Milestone** | **Fastest (~2 weeks)** | Slow (UI + host rewrite first) | Slow / blocked |

### Phased Execution Roadmap

1. **Milestone 0 — Shared `wgpu 30` Seam & 3D Viewport Proof (Days 1–5):**
   - Add `crates/frankenrace-render3d` (`wgpu 30.0.2`, `glam`, `bytemuck`).
   - Swap `MasonryState::new::<VelloRenderer>` (`crates/frankenrace-app/src/lib.rs:235`) to `FrankenraceRenderer` and wire 3D-under-Vello compositing on both Desktop and `wasm.rs`.
   - Render a lit, shadowed 3D test plane + rotating cube behind the live Vello HUD & Xilem Pit Wall at 60 FPS on macOS and in Chrome WebGPU, with a **2D / 3D toggle** so nothing regresses.
   - **Exit gate:** `cargo test --workspace`, `trunk build --release`, and `python3 scripts/check-docs.py` all pass.

2. **Milestone 1 — Staged Procedural 3D Across All 1,262 Vehicles & 23 Routes (Weeks 2–3):**
   - Expose `elevation_and_grade_at` publicly; build the 320-station extruded 3D track ribbon + kerbs + barriers + gantry + streetlamps + terrain skirt.
   - Port `rx7-drift`'s visual core to WGSL: Cook-Torrance PBR + Clearcoat, procedural `Day`/`Dusk`/`Night` PMREM IBL cubemaps, 2048² texel-snapped PCF directional shadow, exponential fog, ACES Filmic tone mapping.
   - Build the 6 procedural vehicle archetypes driven by `RunningGear` + live `BodyAttitude` / 4-wheel `steer_rad`/`camber_rad`/`omega_rad_s` / `lean_rad`, plus sloped skid ribbons, instanced billboard smoke/sparks, dynamic brake lights, headlamp pools, and Chase/Wide/Bonnet/Orbit cameras.
   - Fold `languages/glsl/wet.frag` onto the shared `wgpu` device to modulate 3D wet-asphalt roughness/specular puddles.
   - **Exit gate:** Every route and every vehicle is drivable in 3D on both Desktop and Wasm with clear visual parity to `rx7-drift` on lighting/paint/shadows/smoke.

3. **Milestone 2 — Real 3D Donor Car GLBs (`bake_cars_3d.py`) (Weeks 4–6):**
   - Add `gltf` loading + async Wasm GLB fetch cache (mirroring `CarSpriteCache`) to `frankenrace-render3d`.
   - Build `tools/carmodels/bake_cars_3d.py` reusing `bake_cars.py`'s per-game repairs to emit standardized 5-node (`body` + 4 re-centered wheel pivots), ≤6-material, atlased, quantized GLBs (~80–150 KB each).
   - Roll out Tier 1 (20 flagship cars across all 5 games) first, validate wheel alignment and lighting visually, then batch-bake all 1,262 vehicles with automated bounding-box & wheel-arch QA.

4. **Milestone 3 — Chunked 3D MC3 Cities & Dijon Circuit Scenery (Weeks 7–10):**
   - Extend `tools/mc3maps/bake_maps.py` to export 160m spatial chunks with packed texture atlases, opaque + alpha-cutout batches, and distance LODs for Tokyo, San Diego, Atlanta, and Detroit.
   - Add raycast/BVH camera collision against city chunks, height-alignment tolerance between AIB route elevation and PS2 road meshes, and authored 3D pit garages/grandstand/trees for Dijon-Prenois.

### Key Risks & Mitigations

| Risk | Severity | Mitigation |
|---|---|---|
| **WebGPU browser coverage on Wasm** (older Safari / mobile / software GPUs lacking WebGPU) | Medium | Frankenrace's Wasm target (`wasm.rs`) is *already* WebGPU-only via Vello compute shaders; keep WGSL shaders within core WebGPU baseline limits (no `TEXTURE_BINDING_ARRAY`, `maxBindGroups <= 4`, `1` MSAA fallback if 4× unsupported, keep 2D Vello toggle available). |
| **Vello `ExternalImage` atlas copy overhead at Retina 4K** | Medium | Start with `VelloRenderer::bind_image` (Option A1) for Milestone 0 speed; if profiling shows >1.5 ms copy cost at 2× Retina, switch `FrankenraceRenderer` to Option A2 (direct WGSL blend into `target.view`, zero atlas copy). |
| **Edge cases across 1,262 donor GLB wheel pivots & materials** | High | Never block rendering on GLB failures — keep procedural Tier-0 vehicles as automatic fallback; write an automated Blender QA gate checking wheel count, pivot symmetry, triangle budget, and non-zero normals before publishing a GLB. |
| **Vertical mismatch between smoothed AIB `elevation_m` and raw PS2 MC3 city road triangles** | High (Phase 3) | Sample city road-mesh height directly under the 320 stations during chunk export (`bake_maps.py` already builds a `BVHTree` of city geometry at line 1174!) or smoothly skirt/blend the extruded road ribbon `2–4 cm` above the PS2 asphalt with `polygonOffset`/depth bias. |
| **Asset repo bloat on GitHub / GitHub Pages** | Medium | Do NOT commit 150 MB of GLBs + 80 MB of city chunks into Git directly without a release/LFS/static-bucket plan; keep Tier-0 procedural + Tier-1 hero pack small (<10 MB) in-repo and stream full Tier-2/city chunks from static hosting or optional local cache. |

---

## 6. Primary Sources & Citations

### Local Codebase & Benchmark Sources
- **Visual Benchmark (`rx7-drift`):**
  - `/Users/nicolas/Documents/github/rx7-drift/package.json` (`three` `0.160.1`, standalone build tooling)
  - `/Users/nicolas/Documents/github/rx7-drift/src/scene.ts:37-58, 181-692, 543-597, 748-818` (WebGLRenderer, ACESFilmic, PCFSoftShadowMap, procedural concrete/props, PMREM IBL, contact shadow, headlamp pool)
  - `/Users/nicolas/Documents/github/rx7-drift/src/rx7.ts:17-761` (procedural lofted FD3S RX-7, clearcoat `MeshPhysicalMaterial`, wheel pivots, material batching)
  - `/Users/nicolas/Documents/github/rx7-drift/src/parked-car.ts:7-302` & `src/mesh-merge.ts:10-50` (procedural sedan & geometry merger)
  - `/Users/nicolas/Documents/github/rx7-drift/src/render.ts:6-111` (mirrored-camera planar reflection pass & Fresnel blur shader)
  - `/Users/nicolas/Documents/github/rx7-drift/src/tire-effects.ts:15-243` (1,800-quad skid ring buffer & 112-particle smoke shader)
  - `/Users/nicolas/Documents/github/rx7-drift/src/game.ts:436-448, 792-916` (3 camera modes, orbit, speed FOV, ray-AABB camera collision, texel-snapped shadow following)
- **Frankenrace Core & Asset Pipelines:**
  - `Cargo.toml:1-35` & `Cargo.lock` (exact crate versions: `wgpu 30.0.2`, `vello 0.12.1`, `xilem 0.5.0`, `masonry 0.5.0`, `imaging 0.0.2`, `imaging_vello 0.0.3`)
  - `crates/frankenrace-app/src/lib.rs:221-252` (desktop `MasonryState::new::<VelloRenderer>`)
  - `crates/frankenrace-app/src/wasm.rs:27-50, 243-570` (pure-Rust Wasm WebGPU host, `vello_tex`, `BLIT_WGSL`)
  - `crates/frankenrace-ui/src/lib.rs:27-75` (Xilem `zstack` + `canvas` + Pit Wall layout)
  - `crates/frankenrace-render/src/world.rs:482-683` & `wet_surface.rs:11-691` (2D Vello canvas & `languages/glsl/wet.frag` GPU/CPU pipeline)
  - `crates/frankenrace-sim/src/chassis_suspension.rs:102-109`, `dynamics.rs:42-108`, `vehicle.rs:273-360`, `car_catalog.rs:86-170`, `track_catalog.rs:105-234, 431-469` (3D-ready sim channels & catalog stats)
  - `scripts/check-docs.py:172-181` & `languages/manifest.json:1-32` (zero JS/TS gate & 30-language manifest)
  - `tools/carmodels/bake_cars.py:1-160` & `/Users/nicolas/Documents/github/carmodels/dealership/public/` (1,266 non-traffic 3D donor GLBs with named wheel nodes)
  - `tools/mc3maps/bake_maps.py:1-180, 997-1260` & `.afk/map_bake_cache/` (PS2 3D city decoder & cached textures)
- **Installed Registry Sources (`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`):**
  - `masonry_winit-0.5.0/src/event_loop_runner.rs:267-373, 427-442, 659-685` (`MasonryState::new::<Renderer>`, `set_wgpu_device_options`, `init_device`, `render_source_into_texture`)
  - `masonry_winit-0.5.0/src/app_driver.rs:26-40, 111` (`WgpuContext`, `AppDriver::on_wgpu_ready`)
  - `masonry_winit-0.5.0/src/vello_util.rs:319-339` (`target_texture` usage flags)
  - `imaging_wgpu-0.0.3/src/lib.rs:56-66, 206-245` (`TextureImageRenderer`, `TextureRenderer`)
  - `imaging_vello-0.0.3/src/lib.rs:312-358, 656-696` (`VelloRenderer::bind_image` -> `override_image`)
  - `vello-0.12.1/src/lib.rs:538-605` & `vello_encoding-0.12.1/src/image_cache.rs:10` (`override_image`, `MAX_ATLAS_SIZE = 8192`)

### External Primary References
- **Bevy Engine & `wgpu` versions (0.16 / 0.17 / 0.18):** https://github.com/bevyengine/bevy · https://crates.io/crates/bevy
- **`bevy_vello` (0.13 for Bevy 0.18):** https://github.com/linebender/bevy_vello · https://crates.io/crates/bevy_vello
- **`bevy_egui` (0.39 for Bevy 0.18):** https://github.com/vladbat00/bevy_egui · https://crates.io/crates/bevy_egui
- **`three-d` (`0.19.0`, OpenGL/WebGL2 `glow`):** https://github.com/asny/three-d · https://crates.io/crates/three-d · https://docs.rs/three-d/
- **`rend3` (`0.3.0`, Maintenance Mode, `wgpu 0.12`):** https://crates.io/crates/rend3 · https://docs.rs/rend3/
- **`Fyrox` (`1.0.0`, OpenGL default + opt-in `backend_wgpu`):** https://fyrox.rs/ · https://github.com/FyroxEngine/Fyrox
- **`wgpu` (WebGPU/Metal/Vulkan in Rust):** https://crates.io/crates/wgpu
