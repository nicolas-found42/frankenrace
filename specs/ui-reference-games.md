# Reference Game UI Analysis for Frankenrace

This reference note captures primary design patterns from the four mid-2000s console simulators cited in `specs/ui-spec.md`: **Gran Turismo 4** (PS2, 2004), **Midnight Club 3: DUB Edition** (PS2/Xbox, 2005), **Forza Motorsport 2** (Xbox 360, 2007), and **Enthusia Professional Racing** (PS2, 2005).

---

## 1. Gran Turismo 4 (PS2, 2004)
- **Architectural Minimalism & Archival Clarity**: Stark whites, slate blacks, gunmetal neutrals, and crisp geometric sans-serif typography paired with strict tabular monospace for timing. Avoids glowing neon borders or floating rounded pills.
- **In-Race HUD**:
  - **Bottom-Right Tachometer**: Clean 210° swept circular dial with calibrated major/minor tick marks, crimson redline arc, crisp needle, central digital gear indicator (`1–6`, `R`, `N`), and tabular speed readout (`km/h`).
  - **Flanking Input Bars**: Direct throttle and brake vertical bars beside the gauge for immediate physics legibility.
  - **Frameless Top Corners**: Compact drop-shadowed `POS` / `LAP` plates top-left and `CURRENT` / `BEST` / `GAP` timing top-right without heavy opaque boxes.
- **Dealership / Garage**:
  - Top-of-viewport dealership banner displaying marque/origin stamp, vehicle name, and crisp inline spec strip (`Power | Weight | Drivetrain | Transmission`) over a clean architectural backdrop, keeping the 3D floor unobstructed.
  - High-density tabular vehicle browser (`Country / Series | Year | Model`) with clear active-row cursor highlighting.

## 2. Midnight Club 3: DUB Edition (PS2/Xbox, 2005)
- **Tactile Mid-2000s Materiality**: Machined gunmetal plates, brushed aluminum bevels, subtle horizontal interlace/scanlines, carbon micro-textures, and 45° corner chamfers (`clip-path` polygonal plates) rather than soft web cards.
- **Directional Speed Slant & Color**: Forward-slanted (`-8°` italic/skewed) position counters and numeric velocity readouts; sodium-vapor amber/gold (`#FFB000` / `#D99B00`) paired with smoked asphalt (`#0A0B0D`–`#14161A`).
- **HUD & Garage Integration**:
  - Bottom-left frameless radar/tarmac circuit spline with high-contrast dark casing and light gray centerline + directional player arrow.
  - Compact chamfered tachometer core with flashing shift point alert.
  - Industrial showroom staging with quick camera angle presets and location swatches.

## 3. Forza Motorsport 2 (Xbox 360, 2007)
- **Industrial Workshop Tuning Architecture**: Metallic gunmetal section bars (`#1F2229`) with sharp horizontal hairlines separating dense parameter groups (Suspension, Alignment, Tires, Gearing, Assists) instead of nested rounded cards.
- **Calibrated Setup Controls**:
  - Sliders paired with calibrated ruler tick marks, vertical cursor markers, flanking `[-]` / `[+]` micro-steppers, and direct tabular numerical readouts (`kN/m`, `°`, `%`).
  - Center-origin bipolar alignment indicators (`0.00°` Toe center tick) showing leftward negative and rightward positive deflection.
- **Diagnostic Telemetry**:
  - Real-time 4-corner suspension compression bars, 3-zone/core thermal tire status (cold blue → optimal green → warm amber → overheat red), lateral/longitudinal G circle, and tire slip/load engineering readouts.
- **Race Leaderboard**: Clean tabular starting grid and classification sheets with position blocks, origin/class badges, and power-to-weight (`kW/t`) comparisons.

## 4. Enthusia Professional Racing (PS2, 2005)
- **Visual Gravity System (VGS)**: Unifies weight transfer, tire load/grip state, and G-force vector inside one cohesive instrument cluster.
  - **G-Force Puck**: Central circular crosshair tracking real-time lateral (`Ay`) and longitudinal (`Ax`) acceleration vectors with peak/live readout.
  - **4-Corner Tire & Load Silhouettes**: Four proportional tire-tread blocks (`FL`, `FR`, `RL`, `RR`) flanking the gravity visualizer, shifting color and flank bar height to communicate load transfer, understeer/oversteer grip saturation, and thermal state at a glance.
  - **Minimalist Hardware Assist Lamps**: Subdued dashboard stencil icons (`ABS`, `TCS`, `ASM`) that stay dim when off, crisp white when armed, and flash amber on active intervention.

---

## Mapping to Frankenrace Implementation
| Surface | Spec Requirement | Source Inspiration |
|---|---|---|
| Plates & Modals | 0–2px corners, 45° 8px/14px chamfers, 2px CRT scanline raster, 1px top/left bevel highlight | MC3 / FM2 |
| Console Selection Bar | Solid `#FFB000` amber fill + `#0B0C0E` text + vector chevron | GT4 / MC3 |
| Viewport Race Plates | `-8°` skewed gradient strips, heavy oblique numerals, zero top stripe boxes | GT4 / MC3 |
| 5-Lamp Gantry | Compact machined light bar with 5 sequential crimson lenses → green `GO` | GT4 / Broadcast |
| Bottom-Right Cluster | 210° tach + redline + amber LCD core + 6×72 throttle/brake + VGS 4-corner + stencil lamps | GT4 + Enthusia + MC3 |
| Garage Dealership | Top-of-viewport Dealership Banner + 3-col catalog + bipolar calibrated tuning + showroom presets | GT4 + FM2 |
| Pit Wall Rail | Unified `PIT WALL [TAB]` header, single utility icon rail, `<1280px` slide-over, `LAB \| GARAGE \| RACE` | FM2 Workshop |

---

## Primary Visual Reference Captures & ISO Assets Inspected

### Web Gameplay & Menu Captures (`.../scratch/ui_references/web/`)
- **Gran Turismo 4**: `gt4_howtogeek.jpg` (1920×1080 bumper HUD: bottom-left 4-corner tire temperature/load blocks + vertical throttle/brake bars + dim assist lamps, top-left `Position` / `Lap 1/4` + frameless circuit spline, bottom-right digital speed & segmented horizontal tach), `gt4_prologue.png` (`2nd / Lap 1/3` slanted broadcast plates + dark LCD speed/gear core), `gt4_gamespot_race.jpg` (My Home / Garage), `gt4_dealer_moby.jpg` (top Dealership Banner over studio backdrop), `gt4_tuning_moby.jpg` (TRD carbon-weave Tuning Shop grid), `gt4_review_gamespot.jpg` (`Set A / Set B / Set C` metallic copper-amber active tabs + striped parts table).
- **Midnight Club 3: DUB Edition**: `mc3_hud_widescreen.png` (2560×1440 dual warm-metallic speedo + RPM sub-dial + angled gear pod bottom-right, green directional triangle in bottom-left minimap), `mc3_garage_ign.jpg` (chamfered performance shop frame + amber/gold selection bar + clean column rules).
- **Forza Motorsport 2**: `fm2_kikizo_01.jpg` (1280×720 smoky right-aligned `RACE / Best / Lap` gradient strip, top-left `LAPS 5 6` + frameless spline, bottom-right 210° tach + redline arc + central gear circle + `STM/ABS/TCS` left stencil lamps), `fm2_gamespot_11.jpg` (metallic segmented tuning bars with vertical tick marks and triangular pointer cursor + suspension caliper illustration), `fm2_gamespot_06.jpg` (U-Class dark carbon UI header + tabular scoreboard), `fm2_gamespot_01.jpg` (Engine & Power bar comparisons).
- **Enthusia Professional Racing**: `enthusia_lb_1.jpg` & `enthusia_lb_2.jpg` (`0..9 ×1000 r/min` calibrated tach + redline zone + `km/h` angled smoked plate + vertical pedal bars + amber `CURRENT LAP` / `BEST LAP` stacked readout).

### ISO-Extracted Donor Textures (`.../scratch/ui_references/iso/`)
Decoded directly read-only from `reference/gt4.iso` (`GT4.VOL` `Tex1` blocks) and `reference/mc3.iso` (`ASSETS.DAT` `.tex` shaders):
- **`gt4_race_display_sheet.png`**: 72/72 textures from `race_display/gt4/US/display.gpb` — calibrated `0..4..9..16 ×1000 RPM` dial rings, segmented amber/redline arcs, vertical curved pedal meters, ABS/TCS/oil stencil icons, and 4-corner chassis load diagram.
- **`gt4_garage_sheet.png` & `gt4_setting_sheet.png`**: 21/21 textures from `GarageRoot.gpb` and 24/24 from `SettingPopup.gpb` — alternating `#0E1013/#13161B` striped rows, brushed steel dropdowns with copper-amber triangle arrows, and ticked slider tracks.
- **`mc3_ui_sheet.png`**: 31 decoded UI textures from `ASSETS.DAT` (`hud_tac_1..4.tex`, `hud_speed_1..3.tex`, `garage_hud_speed.tex`, `hud_map_*.tex`, `bigstencil_00..07.tex`).

