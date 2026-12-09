# Frankenrace Native macOS Metal 3D Migration Plan

**Date:** 2026-12-09  
**Target Platform:** Native macOS Desktop (Apple Silicon Metal — `wgpu 30.0.2`), **zero web/Wasm, zero 2D fallback**  
**Primary Sources:** [3d-rendering-research.md](3d-rendering-research.md) · [iso-3d-assets-research.md](iso-3d-assets-research.md)

---

## 1. Locked Architecture & Design Decisions

All 8 design-tree branches resolved during `/grill-me`:

1. **Engine & UI Shell:** **Custom `wgpu 30.0.2` Native Metal renderer (`crates/frankenrace-render3d`)** wrapped inside a `FrankenraceRenderer` (`imaging_wgpu::TextureRenderer`) sharing Masonry 0.5 / Vello 0.12.1's exact `wgpu::Device`/`Queue` with zero CPU readback. Full-bleed 3D racing viewport with a **collapsible Xilem Pit Wall drawer** (preserving all `1,904 LOC` of Pit Wall UI, `macos_wheel.rs`, Vello telemetry HUD, and all 30 native languages).
2. **Worlds & Circuits:** All **4 MC3 3D open-world cities** (`San Diego`, `Atlanta`, `Detroit`, `Tokyo` — all 22 catalog circuits + expandable up to all 122 MC3 ISO circuits) + procedural 3D Dijon-Prenois first. The 3D scene loader is architected from Day 1 so **GT4 Photo Travel 3D showrooms** (`ss_shibuya`, `ss_times`, `ss_sanmarco`, `ss_gion`, etc.) and **flagship GT4 circuits** (`Tsukuba`, `Laguna Seca`, `Nürburgring`, `Special Stage Route 5`, `Tokyo R246`) plug in cleanly in Phase 2 via `MDLS` + `RNW4`.
3. **Physics-to-3D World Coupling:** **Full 3D `*_bnd.pck` collision + 29 `physicslib` surface materials & Free Roam from Day 1.** Decode MC3's `resources/city/{sd,atlanta,detroit,tokyo}_bnd.pck` (`19,475–25,395` collision polygons/city) into a fast spatial BVH in `frankenrace-sim` so each corner wheel `[FL, FR, RL, RR]` queries real 3D height, cross-slope, 15 cm sidewalk curbs, multi-level bridges/overpasses/tunnels, building wall collisions, and 29 distinct surface grip/drag/bump tables (`road`, `road_bumpy`, `fwy`, `cobblestone`, `sidewalk`, `grass`, `gravel`, `dirt`, `water`, `wall`, etc.). Keep existing Dijon and all 1,262 stock vehicle road-test benchmarks 100% regression-free.
4. **Visual Direction ("Maximum Visual Fidelity"):** **PBR-Remastered HDR.** Preserve authentic PS2 albedo artwork (zero AI-garbled signage), enhanced with:
   - Bindless Metal `TEXTURE_BINDING_ARRAY` (`1,149–1,718` city textures natively, zero UV-atlas bleeding, `16×` anisotropy).
   - World-space procedural micro-detail normal & roughness maps (asphalt aggregate, concrete grain, water ripples) + native MC3 `sb=0` specular-alpha masking.
   - Dual-lobe metallic-flake clearcoat PBR + **live dynamic `256² × 6` HDR reflection cubemap** around the player car reflecting passing Tokyo neon, bridges, and rivals.
   - **4-Cascade Shadow Maps (`2048² × 4` `Depth32Float`)** with texel-snapped frustums + PCF.
   - **Depth/Normal prepass → GTAO + Hi-Z SSR + zero-readback GPU `languages/glsl/wet.frag`** puddles on sloped asphalt & animated `0x7A1F58` harbor/bay water.
   - **Clustered Forward+ lighting** for all `763–1,277` real streetlamps, twin car volumetric headlamps, and brake-light road bounce.
   - **Dual-Kawase HDR Bloom** calibrated to MC3's `tune/hdr/*.mcfbglowparams` driving Tokyo's `34.5k`-tri `sb=3` additive neon/glow billboards, streetlamps, and brake lights → **AgX / ACES Filmic tone mapping** + 4× MSAA / TAA.
5. **Vehicle Fidelity & Customization:**
   - **Phase 1 (High-Fidelity Racing Spec):** Re-baked runtime 5-node vehicles (`body` + 4 re-centered wheel pivots driven by `steer_rad`, `camber_rad`, `omega_rad_s`, plus `BodyAttitude` roll/pitch/heave and bike `lean_rad`), extracting native GT4 `kind=2` clearcoat masks, `op==6` live head/tail/brake/reverse lamps, stationary calipers + glowing brake rotors (`race/brake.bin`), animated active rear wings, and exhaust backfire (`race/after_fire.mdl`).
   - **Phase 2 (Garage Customization):** Unlock GT4's `4,302` native `Pat0` factory paints, `1,159` swap-able 3D rims (`wheel/menu/`), `21` 3D GT wings (`wing/menu/`), and `77` open-top convertibles (`car/open/`) with `12` 3D drivers (`character/*.mdl`).
6. **Time-of-Day, Weather & Camera Suite:** **Continuous real-time Time-of-Day & Weather cycle** — procedural physically-based Rayleigh/Mie atmospheric sky + moon & `*.mcstarfield` anchored to MC3's dawn/dusk/midnight `global_lighting.gt` color palettes, smooth streetlamp & `sb=3` neon dusk turn-on, dynamic `wet.frag` puddle buildup & drying line, and 3D rain streaks. Full camera suite: **Tight Chase**, **Far Chase**, **Bonnet/Hood**, **Bumper**, **Free-Orbit Photo/Garage cam** (all with BVH wall/bridge collision + speed-reactive FOV), and **Trackside Broadcast/Replay cams**.
7. **Asset Pipeline & Local Cache:** **Offline Python/Blender baker → untracked local binary cache (`assets3d/`).** Reuses `bake_maps.py`, `carmodels/tools/mc3_archive.py`, `gt4_model.py`, and Blender 5.2 to export compact, memory-mappable `.fr3d` city/collision/car bundles for `< 300 ms` native Rust load times while keeping Git lean.
8. **Web & 2D Removal Policy:** **Web/Wasm completely pruned immediately** (zero `wasm.rs`, `web/`, `Trunk.toml`, `wasm32` cfgs, `wasm_fallbacks.rs`, or browser-playability docs). **No 2D fallback mode retained** — once `frankenrace-render3d` replaces the race viewport and garage preview, all remaining 2D top-down sprites (`assets/cars/*.webp`), 2D map tiles (`assets/maps/*/tiles/`), and 2D world/sprite renderers (`world.rs`, `sprites.rs`, `car_sprites.rs`, `map_tiles.rs`) are deleted cleanly.

---

## 2. Native Metal Render Graph (`crates/frankenrace-render3d`)

| Pass | Target / Resolution | Work |
|---|---|---|
| **0. Dynamic Env Cubemap** | `256² × 6` `Rgba16Float` (1–2 faces/frame) | Nearby MC3 city + sky + `sb=3` neon → compute PMREM prefilter for live car clearcoat reflections |
| **1. GPU Wetness (`wet.frag`)** | `1024²` `Rgba8Unorm` | Executes `languages/glsl/wet.frag` natively on the shared `wgpu` device (zero CPU readback; increments `rt.count("GLSL ES")`) |
| **2. 4-Cascade Shadow Maps** | `2048² × 4` `Depth32Float` | Texel-snapped directional cascades (`0–25 m`, `25–85 m`, `85–240 m`, `240–600 m`) |
| **3. Depth + Normal/Roughness Prepass** | Full res `Depth32Float` + `Rgba16Float` | Eliminates overdraw; feeds GTAO and Hi-Z SSR |
| **4. GTAO + Clustered Light Cull (Compute)** | Half-res `R8Unorm` + 3D froxel buffer | Screen-space ambient occlusion + binning of all nearby MC3 streetlamps, twin car headlamps, and brake-light bounces |
| **5. Main HDR Forward+ Pass** | Full res `Rgba16Float` (4× MSAA or TAA) | Bindless MC3/GT4 world (`sb=0,1,2,3,4` + water `0x7A1F58` + procedural micro-normals), procedural Rayleigh/Mie sky + starfield, clearcoat/caliper/glowing-rotor vehicles, sloped 3D skids, instanced billboard smoke/sparks/rain/backfire |
| **6. Hi-Z SSR + Dual-Kawase Bloom** | Half-res → 5-mip HDR chain | Wet-asphalt & water screen-space reflections + MC3 `mcfbglowparams`-calibrated bloom on neon, lamps, and taillights |
| **7. Tone Map + UI Composite** | Masonry `target.view` (`Rgba8Unorm`) | AgX / ACES Filmic tone mapping + zero-copy WGSL blend under transparent Vello HUD & collapsible Xilem Pit Wall |

---

## 3. Phased Execution Milestones

### Milestone 0 — Native-Only Cleanup & Shared `wgpu 30` Seam *(Teardown Complete Now; Seam: Days 1–4)*
- [x] Prune all Wasm/browser targets (`wasm.rs`, `web/`, `Trunk.toml`, `wasm_fallbacks.rs`, `wasm32` cfgs, browser-playability docs/CI).
- [ ] Add `crates/frankenrace-render3d` (`wgpu 30.0.2`, `glam`, `bytemuck`, `memmap2`) and `FrankenraceRenderer` (`imaging_wgpu::TextureRenderer`) in `crates/frankenrace-app/src/lib.rs`, enabling `Features::TEXTURE_BINDING_ARRAY` + `SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING` via `MasonryState::add_wgpu_features`.
- [ ] Convert Xilem desktop layout (`crates/frankenrace-ui/src/lib.rs`) to a **full-bleed 3D stage** with a **collapsible Pit Wall drawer** (`Tab` / button toggle) + live Vello HUD overlay.
- [ ] Move `languages/glsl/wet.frag` onto the shared `wgpu` device with zero CPU readback.

### Milestone 1 — Offline MC3 3D City + `*_bnd.pck` Collision Baker & 3D Physics Core *(Weeks 1–2)*
- [ ] Build `tools/mc3maps/export_mc3_3d.py` reading `reference/mc3.iso` read-only and writing `assets3d/cities/{sd,atlanta,detroit,tokyo}.fr3d`:
  - Full `sb=0,1,2,3,4` geometry (restoring `sb=3` neon billboards!), `0x7A1F58` water meshes, native `sb=0` specular-alpha textures (`1,149–1,718` textures/city), `global_lighting.gt` dawn/dusk/midnight color anchors, `mcfbglowparams`, streetlamp/race prop transforms, and decoded `*_bnd.pck` collision polygons tagged with all 29 `physicslib` surface IDs.
- [ ] Add `WorldCollider3d` (spatial BVH + 29-surface table) in `frankenrace-sim` so each wheel `[FL, FR, RL, RR]` queries true 3D height, slope/camber, 15 cm curbs, multi-level bridges/overpasses, and building walls — unlocking **Free Roam** alongside all 22+ MC3 circuit races while keeping Dijon & existing road-test benchmarks 100% intact.

### Milestone 2 — PBR-Remastered HDR Metal Renderer & Full Camera Suite *(Weeks 2–4)*
- [ ] Implement the full 7-pass Metal render graph in `crates/frankenrace-render3d`: bindless city rendering, procedural Rayleigh/Mie continuous ToD sky + starfield, 4-cascade CSM, clustered streetlamp lighting, procedural asphalt/concrete micro-detail normals, Hi-Z SSR + GPU `wet.frag` puddles, animated water, GTAO, Dual-Kawase HDR bloom, and AgX/ACES Filmic tone mapping.
- [ ] Implement the complete 3D camera suite (Tight Chase, Far Chase, Bonnet, Bumper, Free-Orbit Photo/Garage cam with BVH collision + speed FOV, and Trackside Broadcast/Replay cams) + sloped 3D tire skids and instanced billboard tire smoke, turf, sparks, exhaust backfire, and 3D rain.
- [ ] Build the procedural 3D Dijon-Prenois circuit (ribbon, kerbs, barriers, pit lane/garages, gantry, terrain).

### Milestone 3 — High-Fidelity 3D Vehicles (`export_cars_3d.py`) & 2D Retirement *(Weeks 4–6)*
- [ ] Build `tools/carmodels/export_cars_3d.py` outputting standardized `assets3d/cars/<game>/<id>.fr3d` bundles for all 1,262 vehicles:
  - 5-node hierarchy (`body` + 4 re-centered wheel pivots),
  - GT4 `kind=2` clearcoat/reflection masks, `op==6` live head/tail/brake/reverse lights, stationary brake calipers + glowing brake rotors (`race/brake.bin`), active rear wings, and `after_fire.mdl` exhaust flames.
- [ ] Replace the 2D Garage preview canvas with a live interactive 3D orbit showroom (later upgradable to GT4 Photo Travel `ss_shibuya`/`ss_times` dioramas).
- [ ] **Retire all 2D rendering completely:** delete `crates/frankenrace-render/src/{world.rs, sprites.rs, car_sprites.rs, map_tiles.rs}`, `assets/cars/*.webp`, `assets/maps/*/tiles/`, `assets/venue-*.webp`, and every remaining "top-down" / 2D reference across UI and docs.

### Milestone 4 — Phase 2 Expansion: GT4 Tracks, Photo Travel Showrooms & Deep Customization *(Weeks 7–9)*
- [ ] Build `tools/gt4courses/export_gt4_3d.py` (`MDLS` + `Tex1` + `RNW4` + `Env0` + `GTCM`) to bring in **GT4 Photo Travel 3D garages** (`ss_shibuya`, `ss_times`, `ss_sanmarco`, `ss_gion`) and **flagship GT4 circuits** (`Tsukuba` Dry+Wet, `Laguna Seca`, `Nürburgring Nordschleife`, `Special Stage Route 5`, `Tokyo R246`, `Monaco`).
- [ ] Add GT4 Garage visual customization: `4,302` native `Pat0` factory paints, `1,159` swap-able 3D rims (`wheel/menu/`), `21` 3D GT wings (`wing/menu/`), and `77` open-top convertibles (`car/open/`) with `12` 3D drivers (`character/*.mdl`).
