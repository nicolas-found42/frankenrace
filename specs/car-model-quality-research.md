# Improving MC3, GT4, and GT1 Car Model Quality Toward MCLA Fidelity

This historical study predates the [original rim correction](original-rim-research.md). The current exporter retains each catalog car’s own rims.

Research date: December 11, 2026

## Executive Recommendation

Frankenrace can close most of the visual gap between its **1,163 non-MCLA cars** (`339` GT1, `730` GT4, `94` MC3 — plus `35` FR2) and its **64 MCLA reference cars** offline on macOS Apple Silicon using a **three-phase deterministic + selective-ML pipeline** rather than generative 3D model replacement. Bounded TypeSafe Jev (`typesafe/jev-1.14`) decisions selected:

1. **GT4 (`730` cars) & MC3 (`94` cars) — `deterministic_hybrid_pipeline` (`p = 0.99`, `escaped = false`):** Fix upstream donor extraction and atlas downsampling loss in [`export_cars_3d.py`](../tools/carmodels/export_cars_3d.py), apply offline **Blender 5.2.2 LTS (`bpy`)** crease-weighted Catmull-Clark subdivision + selective micro-bevel (`PRESERVE_CORNERS` UVs), swap faceted wheels/brakes for parametric assemblies in existing `CarNodeRange` `node_id 1..=8`, run pre-atlas texture super-resolution via **Spandrel** (`MIT`) on PyTorch MPS, and upgrade to `FR3DCAR2` + [`shaders.wgsl`](../crates/frankenrace-render3d/src/shaders.wgsl) for normal/ORM maps and dual-lobe metallic clearcoat.
2. **GT1 (`339` cars) — `tiered_twin_kitbash_bevel` (`p = 0.95`, `confidence = 0.94`, `escaped = false`):** Subdivision and texture upscaling alone **cannot** lift 282-triangle PS1 body shells to MCLA quality (`jev_noul` `p = 0.04`–`0.15`, `unlikely`, `auto`). Instead: (a) inherit GT4/MCLA geometry for the **63 compatible road-trim GT1 twins**, and (b) for the remaining ~276 GT1 cars, weld `Z=0`/CLUT splits (eliminating `3.0×` unwelded vertex bloat), reclassify window/lamp quads out of uniform `MAT_LIVERY`, apply sharp-crease (`>= 32°`) bevel + 1-level subdivision, replace the 62-triangle octagonal wheels with parametric tires/rims/brakes (`node_id 1..=8`), and upscale `256×256` CLUT sheets `2×–4×` pre-atlas.
3. **Phase 1 First Milestone — `phase1_baker_and_twins` (`p = 1.00`, `escaped = false`):** Fix upstream data loss in [`export_cars_3d.py`](../tools/carmodels/export_cars_3d.py) and [`build_canonical_twins.py`](../tools/carmodels/build_canonical_twins.py) **first** (zero Rust format changes), paired with a calibrated close-up multi-view `typesafe/jev-1.14` QA baseline, before running subdivision, super-resolution, or PBR map synthesis over broken inputs.

**What to reject for the 1,163-car corpus:** Single-image neural 3D generators (`TRELLIS.2`, `Hunyuan3D-2`, `TripoSR`, `InstantMesh`, `CraftsMan`, `UltraShape-1.0`), autoregressive mesh tokenizers (`MeshAnythingV2`, `BPT`), UV-destroying quad remeshers (`QuadriFlow`, `Instant Meshes`), and unmasked packed-UV PBR synthesis (`Ubisoft CHORD` Research-Only, blind `DeepBump`/`PBRify`). Neural image-to-3D fails identity, 5-node wheel pivots, and livery preservation (`jev_noul` `p = 0.03`, `unlikely`, `auto`), and most require Linux + NVIDIA CUDA.

---

## First-Party Baseline Measurements & Hidden Donor Bottlenecks

### 1. Measured `.fr3d` Corpus Statistics (`assets3d/cars/`)

Direct binary inspection across all 1,262 `FR3DCAR1` files in `assets3d/cars/` establishes the exact geometric and material baseline:

| Game | Cars | Total Tris (Med / Mean / Min–Max) | Body Tris (Med) | Per-Wheel Tris (Med) | Mean Verts (Ratio) | Dominant `material_kind` Mix | `node_id >= 5` | Atlas Size (`512` / `1024`) |
| --- | ---: | --- | ---: | ---: | ---: | --- | ---: | --- |
| `midnight-club-los-angeles` | 64 | `105,525.5` / `102,489.2` (`31,753–124,318`) | 80,675 | 7,180 | 102,002 (`1.00×`) | 48.8% `livery`, 25.0% `alloy`, 11.0% `paint`, 6.2% `chrome`, 4.2% `trim`, 2.5% `rubber`, 0.9% `glass`, 0.9% `taillamp` | 0 | 6 / 58 |
| `midnight-club-3-remix` | 94 | `7,980.5` / `7,876.1` (`5,477–10,190`) | 4,366 | 931 | 11,138 (`1.41×`) | **43.2% `chrome`**, 21.8% `paint`, 20.1% `livery`, 10.2% `trim`, 2.1% `glass`, 1.0% `alloy`, 0.9% `taillamp`, 0.5% `headlamp` | 0 | **93 / 1** |
| `gran-turismo-4` | 730 | `7,359.5` / `7,485.6` (`5,016–15,613`) | 3,471 | 947 | 7,177 (`0.96×`) | **99.2% `livery`**, 0.6% `alloy`, 0.2% `paint` | 0 | 269 / 461 |
| `gran-turismo` (GT1) | 339 | `530` / `539.8` (`480–662`) | 282 | **62** | 1,619 (`3.00×`) | **94.8% `livery`**, 5.2% `paint` | 0 | 0 / 339 |
| `ford-racing-2` | 35 | `4,292` / `4,404.6` (`3,291–5,686`) | 2,802 | 372 | 7,430 (`1.69×`) | — | 0 | — |

### 2. Six Concrete Bottlenecks Already Present in Local Pipelines

Auditing [`export_cars_3d.py`](../tools/carmodels/export_cars_3d.py), [`asset_format.rs`](../crates/frankenrace-render3d/src/asset_format.rs), [`renderer.rs`](../crates/frankenrace-render3d/src/renderer.rs), [`shaders.wgsl`](../crates/frankenrace-render3d/src/shaders.wgsl), [`build_canonical_twins.py`](../tools/carmodels/build_canonical_twins.py), and the upstream `/Users/nicolas/Documents/github/carmodels` GLBs uncovered six high-leverage data losses:

1. **GT4 severe atlas pre-downsampling (`export_cars_3d.py:393-446`):** Source GT4 GLBs contain `26` to `634` embedded images per car (median `111`), with individual tiles up to `512×256`. Because `pack_texture_atlas(..., max_dim=1024)` sets `cap = 88` whenever `n > 48` (affecting **665 of 730 GT4 cars, 91.1%**) and shrinks tiles further to fit `1024×1024`, high-res GT4 badges, headlights, grilles, and livery decals are crushed down to `<= 88 px` before baking.
2. **MC3 native shader tags ignored (`export_cars_3d.py:251-334`):** All 94 MC3 GLBs embed rich `extras.shader_category` metadata (`2,568` `unmapped`, `717` `default_shiny`, `425` `black_matte`, `348` `lit_textured`, `281` `chrome`, `211` `masked_chrome`, `202` `emissive_brakelight`, `179` `emissive_reverselight`, `169` `colored_glass`, `155` `carpaint`, `153` `emissive_taillight`, `137` `emissive_headlight`, `130` `aa_trim`, `108` `rubber`, `103` `car_window`, `35` `carbon_fiber`), plus `_MC3_NATIVE_*` attributes. `export_cars_3d.py` reads `extras.sourceShader` only for MCLA, causing **43.2%** of MC3 vertices to classify as `MAT_CHROME` and miscoloring front turn signals (`mc3_vp_skyline_02`).
3. **GT4 & GT1 material collapse (`99.2%` / `94.8%` `MAT_LIVERY`):** GT4 and GT1 pack painted windows, tires, grilles, and lights onto textured body atlases (`MAT_LIVERY=11`), so `shaders.wgsl:787-800` shades opaque cyan/painted windows (`gt4_niss0046`), rubber, and lights through one coarse vertex `clearcoat` threshold rather than `MAT_GLASS`, `MAT_RUBBER`, `MAT_HEADLAMP`, or `MAT_TAILLAMP`.
4. **Zero normal smoothing for GT4/MC3/FR2 & de-indexed GT1 soup (`export_cars_3d.py:500-558, 802-804`):** `_recompute_welded_body_normals()` runs **only** for `gran-turismo` (emitting `3.0×` unwelded triangle soup). GT4, MC3, and FR2 inherit raw per-primitive GLB normals with zero boundary welding across split material primitives.
5. **Unused `CarNodeRange` `node_id 5..=9` & unextracted donor parts (`asset_format.rs:107-114`, `renderer.rs:2129-2235`):** `frankenrace-render3d` already implements non-spinning steering for stationary calipers (`5..=8`), dynamic rear wing deployment (`9`), and brake rotor heat glow (`MAT_ROTOR=6`). Yet **0 of 1,262 `.fr3d` files** populate `node_id >= 5`: `gt4_glb.py` merges body callbacks `11–14` (rotors/calipers) into `node 0`, omits `Tex1` alpha reflection masks (`<= 0x40`) and `kind=2` overlays, and leaves `car/open/` (`57`), `wing/menu/` (`21`), and `wheel/menu/` (`880`) unexported; MC3 `splr_bone` merges into `node 0`.
6. **Conflated twin authority (`build_canonical_twins.py:20-26`, `canonical_twins.json`):** `AUTHORITY_RANK` ranks `GT4 > GT1 > MCLA > FR2 > MC3` to protect GT4 `SpecDB` physics, causing **11 shared GT4 cars** (`gt4_asmt0005`, `gt4_buic0001`, `gt4_chev0003`, `gt4_chev0014`, `gt4_fdeu0007`, `gt4_ford0006`, `gt4_mbnz0014`, `gt4_mits0069`, `gt4_mits0071`, `gt4_niss0032`, `gt4_niss0046`), **2 MC3 cars**, and **2 FR2 cars** to discard ~105k-tri MCLA geometry, while **63 GT1 cars** map to GT4 families.

### 3. Live `typesafe/jev-1.14` Visual Quality Probe & Calibration Finding

Running a live visual probe (`model: typesafe/jev-1.14`, returned revision `typesafe/jev-1.14-20261014`, `37,666` input / `1,090` output tokens, `$0.001582`) on 10 matched `960×540` front + side renders from `evidence/matched-cars-inspection/raw/` yielded:

| Game | Cars Probed | `geometric_detail` (0–3) | `material_and_texture_fidelity` (0–3) | `faceted_wheel_arches` (`noul`) | `flat_lights_or_grille` (`noul`) | `material_or_window_artifact` (`noul`) |
| --- | ---: | --- | --- | --- | --- | --- |
| **MCLA (Positive Control)** | 3 | `1.51 – 1.67` | `1.27 – 1.31` | `0.84 – 0.88` | `0.61 – 0.72` | `0.46 – 0.80` |
| **MC3** | 3 | `1.22 – 1.48` | `1.10 – 1.23` | `0.91 – 0.93` | `0.66 – 0.78` | `0.38 – 0.73` |
| **GT4** | 3 | `1.24 – 1.83` | `0.84 – 1.47` | `0.84 – 0.92` | `0.57 – 0.73` | `0.43 – 0.98` (`gt4_niss0046`) |
| **GT1 (`gt_simulation_nr32n`)** | 1 | **`0.81`** | **`0.79`** | `0.93` | `0.86` | `0.47` |

**Calibration finding (`/typesafe-ai` positive-control rule):** Even MCLA positive controls scored only `1.51–1.67` / `1.27–1.31` (and triggered `faceted_wheel_arches = 0.84–0.88`) on the distant `960×540` calibration-grid shots where the car occupies ~20–25% of frame width against busy grid lines. While Jev cleanly separated GT1 (`0.81`/`0.79`) and flagged `gt4_niss0046`'s cyan painted window (`0.98`), **an automated visual QA gate must use tight, uncrowded close-up studio framing (neutral grey backdrop, dedicated wheel-arch crop) that passes MCLA positive controls cleanly before gating upgraded cars.**

---

## Awesome Lists & Primary Repositories Surveyed

Three parallel research agents searched **16 canonical GitHub awesome lists** (screened via `jev_screen`) and audited **50+ primary repositories** using `jev_find`, `jev_rerank`, `jev_classify`, `jev_extract`, `jev_audit`, and `jev_noul`. Full per-track inventories and screening logs are preserved in `.afk/car-model-quality-research/agent{1_geometry,2_textures_pbr,3_pipelines_qa}.md`.

- **Awesome Lists Screened:**
  - *Track 1 (Geometry):* [`zishun/awesome-geometry-processing`](https://github.com/zishun/awesome-geometry-processing), [`BunnySoCrazy/Awesome-3D-Generation`](https://github.com/BunnySoCrazy/Awesome-3D-Generation), [`hitcslj/Awesome-AIGC-3D`](https://github.com/hitcslj/Awesome-AIGC-3D), [`agmmnn/awesome-blender`](https://github.com/agmmnn/awesome-blender), [`gmberton/awesome-3D-vision`](https://github.com/gmberton/awesome-3D-vision).
  - *Track 2 (Textures/PBR/Shaders):* [`ChaofWang/Awesome-Super-Resolution`](https://github.com/ChaofWang/Awesome-Super-Resolution), [`TaoWangzj/Awesome-Image-Restoration`](https://github.com/TaoWangzj/Awesome-Image-Restoration), [`wendashi/awesome-3D-Generative-Models`](https://github.com/wendashi/awesome-3D-Generative-Models), [`neil3d/awesome-pbr`](https://github.com/neil3d/awesome-pbr), [`rofrol/awesome-wgpu`](https://github.com/rofrol/awesome-wgpu), [`luisdnsantos/awesome-computer-graphics`](https://github.com/luisdnsantos/awesome-computer-graphics).
  - *Track 3 (Retro Remastering/Pipelines):* [`radek-sprta/awesome-game-remakes`](https://github.com/radek-sprta/awesome-game-remakes), [`morluto/awesome-reverse-engineering`](https://github.com/morluto/awesome-reverse-engineering), [`terremoth/awesome-ps2`](https://github.com/terremoth/awesome-ps2), [`agmmnn/awesome-blender`](https://github.com/agmmnn/awesome-blender), [`NightsWatchGames/awesome-rust-gamedev`](https://github.com/NightsWatchGames/awesome-rust-gamedev), [`Calinou/awesome-gamedev`](https://github.com/Calinou/awesome-gamedev).

### Consolidated Primary Repository Shortlist

| Repository / Resource | URL | License (Observed) | Stack / Apple Silicon | Track Role & Verdict (`jev_classify` / `jev_rerank`) |
| --- | --- | --- | --- | --- |
| **Blender 5.2.2 LTS (`bpy`)** | [blender.org](https://www.blender.org) (local `/opt/homebrew/bin/blender`) | `GPL-3.0` (CLI subprocess) | Native ARM64 + Metal | **Adopt (Phase 2):** Topology welding, crease tagging, bevel + Catmull-Clark (`PRESERVE_CORNERS` UVs), arch-clearance raycasts, cycles AOVs (`auto` `0.99`, #1 Geometry). |
| **Pixar OpenSubdiv** | [PixarAnimationStudios/OpenSubdiv](https://github.com/PixarAnimationStudios/OpenSubdiv) | `Tomorrow Open Source Tech 1.0` | C++17, Metal 3+ | **Adopt (Optional fast C++ path):** Semi-sharp creases + face-varying UV subdivision (`auto` `0.99`). |
| **OllieBoyne/BlenderSynth** | [OllieBoyne/BlenderSynth](https://github.com/OllieBoyne/BlenderSynth) | `MIT` | Python (`bpy` 3/4+) | **Adopt (QA / Baking):** Multithreaded multi-view rendering & Shader AOV passes (`auto` `1.00`, #2 Track 3). |
| **DLR-RM/BlenderProc** | [DLR-RM/BlenderProc](https://github.com/DLR-RM/BlenderProc) | `GPL-3.0` | Python (`bpy`) | **Adopt pattern (QA):** Headless `blenderproc run` procedural multi-view RGB/normal/depth rendering (`auto` `1.00`, #1 Track 3). |
| **chaiNNer-org/spandrel** | [chaiNNer-org/spandrel](https://github.com/chaiNNer-org/spandrel) | `MIT` | PyTorch MPS (ARM64) | **Adopt (Phase 2 SR):** Universal loader for `SPAN`, `DAT`, `RGT`, `SwinIR`, `HAT`, `RealPLKSR`, `RRDBNet`; use `.safetensors` (`auto` `0.99`). |
| **OpenModelDB + DAT** | [OpenModelDB](https://github.com/OpenModelDB/open-model-database) / [DAT](https://github.com/zhengchen1999/DAT) | `GPL-3.0` repo / `CC-BY-4.0` weights / `Apache-2.0` | PyTorch MPS / ONNX | **Adopt (Phase 2 SR):** In-domain game-texture checkpoints (`2x-NomosUni_span_multijpg`, `4xTextureDAT2_otf`, `4xTextures_GTAV_rgt-s`) (`auto` `0.98`). |
| **Kim2091/PBRify_Remix** | [Kim2091/PBRify_Remix](https://github.com/Kim2091/PBRify_Remix) | `CC0-1.0` | ~8.9 MB `SPAN` via Spandrel MPS | **Adopt (Masked PBR):** Fast normal/roughness/height generation gated strictly to tires, grilles, and trim (`auto`, #1 PBR). |
| **xinntao/Real-ESRGAN** | [xinntao/Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) | `BSD-3-Clause` | PyTorch MPS / `ncnn-vulkan` | **Selective SR:** Native alpha split + `-dn` denoise (`x4v3`), though `x4plus` blurs/warps small racing decals (`auto` `0.97`). |
| **Nenkai/PDTools & GTPS2ModelTool** | [PDTools](https://github.com/Nenkai/PDTools) / [GTPS2ModelTool](https://github.com/Nenkai/GTPS2ModelTool) | `MIT` | C# (`.NET 8.0`) | **Format Reference:** Canonical `CAR4`/`MDLS`/`Tex1`/`GTTR`/`GTTW`/`SpecDB` docs; `carmodels` already covers Python read paths (`auto` `1.00`). |
| **JeevesGB/GTExplorer** | [JeevesGB/GTExplorer](https://github.com/JeevesGB/GTExplorer) | `MIT` | Python | **Format Reference (GT1):** `CAR.DAT`/`CTEX` parser; README notes 3D viewer *"lack wheels (using placeholders)"* (`auto` `1.00`). |
| **wrong-nebula/potemkin3D** | [wrong-nebula/potemkin3D](https://github.com/wrong-nebula/potemkin3D) | `Apache-2.0` | TypeScript | **Pattern Reference:** `xatlas` UV repacking, `Fast-SDF-AO`, PBR map derivation & KTX2 GLB export (`auto` `1.00`). |
| **Marigold IID / MaterialAnything / HAT** | [Marigold](https://github.com/prs-eth/Marigold) / [MaterialAnything](https://github.com/3DTopia/MaterialAnything) / [HAT](https://github.com/XPixelGroup/HAT) | `Apache-2.0` / `MIT` / `Apache-2.0` | PyTorch Diffusers / Blender | **Phase 3 Hero Cars Only:** Too slow (and view-space reprojection creates mirrored-UV seams) for 1,163-car batch (`auto` `1.00` hero tier). |
| **TRELLIS.2 / Hunyuan3D-2 / InstantMesh / MeshAnythingV2 / BPT** | [TRELLIS.2](https://github.com/microsoft/TRELLIS.2) / [Hunyuan3D-2](https://github.com/Tencent-Hunyuan/Hunyuan3D-2) / [MeshAnythingV2](https://github.com/buaacyw/MeshAnythingV2) | Various (`MIT` / Tencent EU-UK-SK excl. / S-Lab Non-Commercial) | Linux + NVIDIA CUDA (mostly) | **Reject:** Destroys car identity, 5-node wheel pivots, and UV liveries (`jev_noul` `p = 0.03`, `classify` `reject_for_corpus` `0.87`). |
| **QuadriFlow / Instant Meshes / QRemeshify** | [QuadriFlow](https://github.com/hjwdzh/QuadriFlow) / [Instant Meshes](https://github.com/wjakob/instant-meshes) | `MIT` / `BSD-3-Clause` | C++ CPU | **Reject:** Replaces topology wholesale, destroying multi-island GT4/MC3 UVs (`jev_noul` `p = 0.10`, `classify` `0.95`). |
| **Ubisoft CHORD / DeepBump** | [CHORD](https://github.com/ubisoft/ubisoft-laforge-chord) / [DeepBump](https://github.com/HugoTini/DeepBump) | `Research-Only` / `GPL-3.0` | PyTorch / ONNX | **Reject for blind UV PBR:** CHORD is Research-Only; DeepBump lacks roughness/metallic and hardcodes `mode='wrap'` (`classify` `0.99`). |

---

## Deep Dive 1: Geometry & Mesh Refinement (`7.4k–8.0k` & `530` Tris -> Smooth Silhouettes)

### Reconciling Subdivision vs. Kitbashing
`jev_compare` between Track 1 (crease-weighted subdivision) and Track 3 (kitbash + twin substitution) confirmed `same_fact (0.99)` on zero runtime engine changes and highlighted a crucial distinction (`contradicts 0.61` on `gt1_visual_lift`): **subdivision smooths curvature and chamfers existing edges, whereas kitbashing and twin substitution restore missing 3D hardware (spoked rims, tires, calipers, grilles).** Both are needed together, tuned per game tier:

- **Stage A — Topology-Safe Pre-Processing (All 1,163 Non-MCLA Cars):**
  - Process each `CarNodeRange` independently (`0=body`, `1..=4=wheels`) so wheel pivots never shift.
  - Weld coincident vertices (`dist = 5e-4 m`) per node via `bmesh.ops.remove_doubles`, explicitly tagging boundaries between differing `material_kind`, `tex_idx`, or UV islands as **Sharp + Crease (`1.0`) + UV Seam**. On GT1, welding `Z=0` centerline and CLUT splits eliminates the `3.0×` triangle-soup bloat (`1,619` -> ~`300` verts).
- **Stage B — GT4 (`730` cars) & MC3 (`94` cars) & FR2 (`35` cars) Refinement (~7.4k–8.0k -> ~30k–65k tris):**
  1. Mark edges with dihedral angle `>= 38°`, open boundaries, and material/UV transitions as `crease = 1.0` (or `0.85` for subtle panel lines).
  2. Optionally convert coplanar triangle pairs (`tris_convert_to_quads`, `face_threshold = 35°`) and apply a 1-segment micro-bevel (`0.004–0.006 m`, `40°`) on sharp painted edges for crisp clearcoat rim highlights.
  3. Apply 1-level crease-weighted Catmull-Clark subdivision (`uv_smooth = 'PRESERVE_CORNERS'`, `boundary_smooth = 'PRESERVE_CORNERS'`), smoothing octagonal wheel arches, roofs, and hoods without shifting UV decals.
  4. Apply area-weighted smooth normals (`WeightedNormal` / `EdgeSplit` at `>= 42°`) — fixing the current `export_cars_3d.py` omission where GT4/MC3/FR2 get zero normal smoothing.
- **Stage C — GT1 (`339` cars, ~530 tris) Hard Ceiling:**
  - Never run uncreased Catmull-Clark on GT1 (`jev_noul` `p = 0.91` silhouette collapse).
  - Instead: weld `Z=0`/CLUT splits -> tag edges `>= 32°` and material/UV boundaries as `crease = 1.0` -> apply a **2-segment bevel** (`width = 0.012 m`, `35°`) + **1-level crease-weighted Catmull-Clark** (`uv_smooth = 'PRESERVE_CORNERS'`). This chamfers 1990s polygon edges cleanly while preserving boxy silhouettes, paired with parametric wheel/brake replacement (Track 3).

---

## Deep Dive 2: Texture Super-Resolution, Hybrid PBR & `FR3DCAR2` Upgrades

### 1. Pre-Atlas Super-Resolution & Mipmap Bleed Fixes
Running SR on a baked `1024×1024` atlas blurs across `pad = 4` gutters (`renderer.rs:1105` generates full mipmaps; at mip 3, a 4 px gutter shrinks to 0.5 texel under `8×` anisotropy). Fix the pipeline order in `export_cars_3d.py`:
- **Run SR on `decoded_imgs` *before* `pack_texture_atlas`:** Replicate-pad each sub-tile by `16–32 px` (`BORDER_REPLICATE`, never `DeepBump`'s `mode='wrap'`), upscale alpha cutouts cleanly via RGB+Alpha split, crop padding back, and pack into **`max_dim = 2048` with `pad = 8+` px** (skipping SR on MCLA tiles already `>= 1024 px`).
- **Model selection via `chaiNNer-org/spandrel` (`MIT`) on PyTorch MPS:** Test `2x-NomosUni_span_multijpg` (`CC-BY-4.0`, ~8.9 MB `SPAN`, fast/clean on decals) and `4xTextureDAT2_otf` / `4xTextures_GTAV_rgt-s` (`CC-BY-4.0`, trained on 30,122 `GTAV_512_Dataset` game textures) in a 20-car A/B benchmark (`jev_noul` `p = 0.74` reflects decal-safety validation needed vs `RealESRGAN_x4plus`, which can warp small sponsor text).

### 2. Hybrid Material-Bucket + Selective-ML PBR Synthesis
Unmasked single-image PBR models hallucinate 3D bevels and roughness jumps over painted racing stripes and sponsor decals (`jev_noul` `p = 0.84`). Gate PBR synthesis by material bucket:
- **Painted Body Panels (`MAT_PAINT=0` & glossy `MAT_LIVERY=11`):** Keep free of ML normal hallucination. Derive subtle seam AO/normals only from continuous dark panel-line valleys or 3D mesh curvature AO, and render metallic flake in WGSL (`fs_car`).
- **Tires, Grilles, Carbon & Trim (`MAT_RUBBER=2`, `MAT_TRIM=3`, `node 1..=4` treads/rims):** Run **`PBRify_Remix`** (`CC0-1.0`, `1x-PBRify_NormalV3` + `1x-PBRify_RoughnessV2` via Spandrel MPS) on pre-packed wheel/tire/grille sub-textures.
- **Window & Lamp Reclassification (GT1 & GT4):** Split opaque window and headlight/taillight UV regions out of `MAT_LIVERY` into `MAT_GLASS (1)`, `MAT_HEADLAMP (8)`, and `MAT_TAILLAMP (9)`.

### 3. `FR3DCAR2` Binary Format & `shaders.wgsl` / `renderer.rs` Extensions
Keep `FR3DCAR1` readable for backward compatibility and introduce `CAR_MAGIC_V2 = b"FR3DCAR2"`:
- **`CarVertexV2` (`64` bytes, `asset_format.rs`):** Append `pub tangent: [f32; 4]` (MikkTSpace tangent `xyz` + bitangent sign `w = ±1.0`) — avoids screen-space `dpdx`/`dpdy` faceting across `Z=0` mirrored GT1/GT4 UV halves (`jev_noul` `p = 0.76`).
- **Texture Slots (`t_count <= 3`, `renderer.rs:538-566, 1470`):**
  - `textures[0]`: Albedo Atlas uploaded as `Rgba8UnormSrgb` (eliminating manual `pow(..., 2.2)` in `shaders.wgsl:694` and sRGB-space CPU mip averaging in `renderer.rs:1164-1185`).
  - `textures[1]`: Tangent-Space Normal Atlas (`Rgba8Unorm`, fallback `[128, 128, 255, 255]`).
  - `textures[2]`: Packed `ORM` + Clearcoat Mask (`R` = Mesh/Crevice AO, `G` = Roughness, `B` = Metallic, `A` = Per-texel Clearcoat/Flake Mask).
- **Dual-Lobe WGSL Clearcoat & Mip-Mapped IBL (`shaders.wgsl:162-184, 297-303, 669-829`):**
  - Account for `cull_mode: None` normal flipping (`dot(n_geom, v) < 0.0`) on the tangent frame (`b * select(1.0, -1.0, flipped)`).
  - Keep `n_coat = n_geom` smooth while perturbing `n_base` with `normal_tex` + local-space procedural metallic flake (`hash21` faded beyond ~8 m), with energy-conserving base attenuation and Kelemen clearcoat normalization.
  - Add `mip_level_count: 6` to `env_cube_tex` (`renderer.rs:375`) so `sample_env_ibl` uses hardware trilinear cubemap mips instead of 5-tap mip-0 jitter.

---

## Deep Dive 3: Donor Recovery, Parametric Kitbash, Canonical Twins & Visual QA

### 1. Donor Asset Recovery & Visual-Authority Twin Substitution
- **GT4 (`gt4.iso` / `carmodels`):** Route body callbacks `11–14` into rotating rotors (`node 1..=4`) and stationary calipers (`node 5..=8`); restore `Tex1` alpha (`0..0x40`) into `CarVertex.clearcoat`; expose `wing/menu/` (21 wings) into `node 9`; evaluate `car/open/` (57 variants) and `wheel/menu/` (880 wheels).
- **MC3 (`mc3.iso` / `carmodels`):** Apply `extras.shader_category` directly in `export_cars_3d.py`; route `splr_bone` into `node 9`.
- **Visual-Only Canonical Twin Substitution (`build_canonical_twins.py`):** Decouple `physics_canonical_id` (`GT4 > GT1 > MCLA > FR2 > MC3`) from `visual_canonical_id` (`MCLA > GT4 > MC3 > FR2 > GT1`) gated by `livery_compatible == true` and open-top/fixed-roof matching. This upgrades **11 GT4 + 2 MC3 + 2 FR2 cars** to ~105k-tri MCLA geometry and **63 road-trim GT1 cars** to ~7.4k-tri GT4 geometry.

### 2. Parametric Wheel, Tire, Brake & Wing Kitbash (`node_id 1..=9`)
Populating `node_id 5..=8` (stationary calipers) and upgrading `node_id 1..=4` (tires + multi-spoke rims + glowing rotors) leverages **existing** `renderer.rs:2129-2235` logic with zero Rust changes:
- Build 6 era-matched parametric rim assemblies (`~1,200–2,000` tris/wheel) + 32–40-segment profiled tires (`MAT_RUBBER`) + vented rotors (`MAT_ROTOR`) + 4-piston calipers (`MAT_CALIPER`) in headless Blender `bpy`.
- **Mandatory Arch-Clearance Guard (`jev_noul` `p = 0.26` for blind snapping):** Raycast / BVH-probe `node 0` wheel wells in Blender from each wheel `pivot` (`assets/cars/mesh_geometry.json`) to clamp `tire_radius` (`<= 0.96 * R_arch`) and `tire_width`, preventing fender penetration and suppressing calipers inside occluded PS1 wheel skirts.

### 3. Automated 1,163-Car `typesafe/jev-1.14` Visual QA Gate
1. **Stage 1 — Deterministic Pre-Gate (`$0.00`):** Check finite vertices/normals, zero degenerate tris, wheel-arch BVH penetration (`<= 2 mm`), tire `min_y` within `±2 mm` of `Y = 0`, wheelbase within `±2%` of `canonical_twins.json`/`gt_stock.json`, and green-marker pixel absence (`bake_cars.py:334`).
2. **Stage 2 — Close-Up Multi-View Render + Calibrated `typesafe/jev-1.14` Gate:** Render `1280×720` 2×2 diagnostic sheets (`FRONT_3Q`, `SIDE` facing right, `REAR_3Q`, tight `WHEEL_CLOSEUP`) on neutral asphalt grey `(118, 122, 126)`. Calibrate first against **MCLA positive controls** and synthetic defect controls (`audit_jev.py`); halt if MCLA controls fail the target (`typesafe-ai` positive-control rule). Projected cost across all 1,163 cars at ~`2,500–3,200` input tokens/sheet (`$0.042/Mtok`): **~$0.12–$0.16** single-pass (or **~$0.25–$0.35** if wheel close-ups are split into a second request).

---

## Reconciliation Notes, Disagreements & Risks

- **Reconciled Claims & Corrections:**
  - *GT4 median tris & twin counts:* Agent 1 & Agent 3 rounded GT4's 730-car median `7,359.5` to `7,360` and MCLA's 64-car median `105,525.5` to `105,526` (exact float medians verified in `assets3d/cars/`). Agent 3 wrote `"17 MC3 cars map to GT4/MCLA"` — verified exact counts are `16` in GT4 families, `2` in MCLA families, and `17` unique MC3 cars across either.
  - *GT1 `3.0×` vertex soup & `carmodels` unused attributes:* Verified directly in `assets3d/cars/` (`1,619` mean verts / `539.8` mean tris = `3.00×`) and `carmodels` GLBs (`COLOR_0` in GT4, `extras.shader_category` in MC3, `LOD0` already selected for GT1).
- **Key Residual Uncertainties (`jev_noul` band `0.30–0.75`):**
  - *Pre-atlas SR decal safety (`p = 0.74`):* Run a 20-car visual A/B benchmark comparing `2x-NomosUni_span_multijpg`, `4xTextureDAT2_otf`, and `RealESRGAN` on sponsor logos/plates before running all 1,163 cars.
  - *GT4/MC3 multi-primitive welding (`p = 0.72–0.75`):* Non-manifold trim strips and UV-seam splits in PS2 GLBs require per-game weld tolerances + Stage 1/Stage 2 QA fallbacks to retain unmodified donor meshes on any regression.

---

## Exhaustive Jev Usage & Audit Ledger

Every Jev capability (`jg` jevgrep, all 12 `jev` MCP tools, and direct `typesafe/jev-1.14` Decisions API image probing) was exercised across the 3 research tracks and coordinator synthesis (`model: typesafe/jev-1.14-20261014`, `provider: openrouter`):

| Scope / Agent | Tools Exercised | Calls | Key Outcomes / Verdicts | Input / Output Tokens | Artifacts / Receipts |
| --- | --- | ---: | --- | ---: | --- |
| **Track 1 (Geometry)** | `jev_screen`, `jev_find`, `jev_rerank`, `jev_extract`, `jev_audit`, `jev_classify`, `jev_noul` | 37 | All awesome lists `pass`; `Blender bpy` & `OpenSubdiv` `production_ready_batch (0.99)`; neural 3D `p=0.03`; quad remesh UV-intact `p=0.10`; 0 flagged audits | 51,352 / 6,375 | `.afk/car-model-quality-research/agent1_geometry.md` |
| **Track 2 (Textures/PBR)** | `jev_screen`, `jev_find`, `jev_rerank`, `jev_extract`, `jev_audit`, `jev_classify`, `jev_noul`, `jev_verify` | 24 | `Spandrel` (`0.99`) & `DAT` (`0.98`) Tier 1; `PBRify_Remix` #1 PBR (`0.87`); packed-UV decal hallucination `p=0.84`; 6/6 claims `verified` | 32,866 / 3,786 | `.afk/car-model-quality-research/agent2_textures_pbr.md` |
| **Track 3 (Pipelines/QA)** | `jev_screen`, `jev_find`, `jev_rerank`, `jev_extract`, `jev_audit`, `jev_classify`, `jev_noul` | 20 | 6 awesome lists `pass`; `BlenderProc`/`BlenderSynth` #1–#2; GT1 subdiv-alone `p=0.04`; blind kitbash `p=0.26`; 0 flagged audits | 24,310 / 2,703 | `.afk/car-model-quality-research/agent3_pipelines_qa.md` |
| **Coordinator Visual Probe** | Direct OpenRouter `typesafe/jev-1.14` image Decisions API | 10 | 3 MCLA controls (`geom 1.51–1.67`), 3 MC3, 3 GT4 (`gt4_niss0046` cyan window `0.98`), 1 GT1 (`0.81`/`0.79`); revealed framing calibration requirement | 37,666 / 1,090 (`$0.001582`) | `.afk/car-model-quality-research/jev_visual_probe.json` |
| **Coordinator Discovery** | `jg` (Jevgrep CLI) | 2 | Located `export_cars_3d.py`, `renderer.rs`, `asset_format.rs` shading/packing flows | — | Steps 51–52 logs |
| **Coordinator Synthesis** | `jev_compare`, `jev_classify`, `jev_rerank`, `jev_noul`, `jev_decide` (×3) | 7 | `compare` (`engine_changes_needed same_fact 0.99`, `gt1_visual_lift contradicts 0.61`); `decide` A (`0.99`), B (`0.95`), C (`1.00`) | 15,487 / 2,899 | Synthesis judgments reconciled above |
| **Coordinator Verification** | `jev_verify` (×2), `jev_review`, `jev_gate` | 4 | `10/10` claims `verified` (`0` contradicted, `0` unsupported); patch reviewed & gated on final spec diff | 7,269 / 1,379 (`jev_verify`) + final gate | See session output |
