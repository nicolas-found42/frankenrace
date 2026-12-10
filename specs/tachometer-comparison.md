# Donor ISO Tachometer Audit & Comparison Specification

This comparison documents raw UI/HUD and gauge assets extracted directly (read-only) from all five donor disc images and identifies how `frankenrace-render`'s unified instrument cluster (`draw_unified_cluster` in `crates/frankenrace-render/src/hud.rs`) must be redesigned to surpass every donor gauge in visual craft, legibility, formatting, and telemetry density.

---

## 1. Direct Donor ISO Extraction Inventory
Extracted via read-only disc decoders (`scratch/extract_all_donor_ui.py` -> `scratch/ui_references/iso_all/`):

| Donor Game | Disc Source | Extracted UI Assets | Key Tachometer & HUD Specimens |
| --- | --- | --- | --- |
| **Gran Turismo 4** (`GT4`) | `reference/gt4.iso` (`GT4.VOL`) | **271** `Tex1` textures (`72/72` `race_display/gt4/US/display.gpb`) | Open-bottom radial tach rings (`0..4` through `0..16`, `#53–#61`), twin-pod brushed aluminum bezel (`#38`), ABS/TCS/ASM stencil warning lamps (`#33`, `#34`, `#63`), glowing red/blue LEDs (`#41`, `#42`), curved segmented arcs (`#20`, `#21`, `#37`) |
| **Midnight Club 3: DUB Edition Remix** (`MC3`) | `reference/mc3.iso` (`ASSETS.DAT`) | **85** `.tex` HUD/gauge/font textures | Chromed radial bezels + knurled hubs (`hud_tac_1..4`), high-contrast speed dials (`hud_speed_1..3`), curved neon turbo/nitro arcs (`hud_turbo_nitrobars`), vertical gear ladder with sliding arrow (`R N 1..6`) |
| **Midnight Club: Los Angeles Complete Edition** (`MCLA`) | `Midnight Club - Los Angeles - Complete Edition (USA, Europe).iso` (`xarchive_cache.rpf`) | **510** `.xsf`/`.xtd` UI textures (`46` in `hud.xsf`) | Sharp stepped radial gauge ticks (`hud_0159`, `hud_0162`), swept luminous glow rim paths (`hud_0946`, `hud_1124`), crimson curved redline overlay (`hud_0065`), sculpted bar gauges (`hud_1081`, `hud_1084`) |
| **Gran Turismo 1** (`GT1`) | `Gran Turismo (USA) (Rev 1).bin` | **130** PS1 `TIM` textures (`ARCADE`, `ARCADE2`, `GAMEMENU`, `PITMENU`) | Race HUD atlas (`arcade/073_256x240`, `072_256x240`), sharp monospace tabular numerals (`pitmenu/017_176x24`), compact adjustment slider track & high-contrast micro tags |
| **Ford Racing 2** (`FR2`) | `ford-racing-2.bin` (`FILES.HDR`/`FILES.DAT`) | **240** PS2 `.ptg` UI textures (`26` in `/GRAPHICS/SPEEDO/`) | Clean radial dial dish with bottom-right cutout isolating Gear/Speed LCD boxes (`_rvout6..16`), radial engraved `x1000`, tapered red needle (`needle.ptg`), skewed gear sprites (`gear0..7`) |

---

## 2. Side-by-Side Comparison vs. Current Frankenrace Tachometer (`media_1796912502298_d6771430.png`)

### Specific Defects Exposed in Current Cluster
1. **Numeral & Tick Collision (`CRITICAL`)**: In `media_1796912502298_d6771430.png`, the amber Gear/Speed LCD rectangle overlaps the lower arc of the tachometer dial, cutting straight across **`0`** (hidden) and **`9`** (half-occluded by the redline tick and top border). Every single donor (`GT4 #53–61`, `FR2 _rvout8`, `MCLA hud_0159`) avoids this by leaving an open lower/bottom-right cutout window outside the dial arc.
2. **Dead Shift-Light Circle (`HIGH`)**: A single small circle (`0..1`) sits isolated near the top center of the frame, unlabelled and completely dim at low RPM, offering none of the progressive buildup of MCLA/GT4/modern motorsport shift strips.
3. **Flat Two-Line Sweep & Unsculpted Needle (`MEDIUM`)**: Current ticks use uniform lines inside a flat ring; the orange needle is a single constant-width stroke without taper, drop shadow, or multi-ring metallic center cap, and lacks the luminous swept trail seen in MCLA (`hud_1124`) and MC3 (`hud_tac_1`).
4. **Weak Pedal Label Contrast & Plain Assist Pills (`MEDIUM`)**: `"B"` under the brake meter sits at low-contrast `TEXT_DIM` (`#5C6270`) when off; `"ABS"`/`"TCS"`/`"ASM"` sit cramped beneath the yellow box with flat borders instead of crisp GT4/Enthusia backlit dashboard lenses.
5. **Under-detailed VGS Bay (`LOW`)**: Right-bay tire blocks are solid rectangles without bevel/tread detail, and the G-circle lacks concentric `0.5G`/`1.0G` ring hierarchy and peak-hold visibility.

---

## 3. Target Design: Surpassing Every Donor Gauge

To decisively outperform `GT1`, `GT4`, `MC3`, `MCLA`, and `FR2` on quality, creativity, and formatting while preserving the mid-2000s obsidian-amber identity (`specs/ui-spec.md`):

1. **Non-Overlapping Asymmetric Architecture (`308×134` px; compact `286×124` px `<760px`)**:
   - **Left Bay (`0..186px`)**: Outer chamfered machined housing with double brushed-metal bevel, subtly recessed dark slate dial well, and diagonal glass top-left specular sheen.
   - **Open-Cutout 225° Analog Tachometer (`138°` -> `363°`)**: Positioned cleanly in the upper-left bay (`cx = +78, cy = +62, r = 46`), leaving the bottom-right quadrant **100% open** for the sunken digital LCD well—guaranteeing every numeral `0..redline` and every 500-RPM tick has **zero overlap**.
   - **Rich Dial Craft**:
     - Calibrated 2-ring outer scale arc + crimson redline band (`80%` to `100%`) with inner warning glow.
     - **Progressive luminous RPM sweep ribbon** trailing from `0` up to the needle (deep amber -> halogen gold -> crimson redline).
     - Major 1000-RPM radial ticks (heavy crisp xenon strokes) + crisp 500-RPM minor ticks + engraved `×1000 r/min` dial micro-label.
     - **Sculpted Tapered Racing Needle**: Dark cast shadow underneath + tapered halogen-amber polygon tapering to a razor-bright xenon tip (`1.0px`) + 3-layer machined aluminum center cap (`outer rim`, `dark chamfer`, `specular pin`).
   - **Curved 7-LED Progressive Shift Array**: Positioned along the upper-right dial shoulder (`G G A A A R R`) illuminating progressively above `72%` RPM and pulsing bright crimson+xenon above `93%`.
   - **Sunken Dual-Cell VFD Digital Core** (bottom-right of Left Bay, completely clear of all dial numerals): Recessed dark smoked-glass LCD pocket with subtle ghost `888` segments, bold `-8°` skewed halogen-amber gear badge (`1`–`6`, `N`, `R`; turns urgent crimson at redline), crisp tabular `km/h` speed digits (`1px` spacing, zero decimal wobble), and `"GEAR"` / `"KM/H"` micro-engraving.
   - **Sculpted Flanking Brake (`B`) & Throttle (`T`) Bars**: Crisp 12-segment vertical meters with 50% calibration ticks, glowing red/green caps, and high-legibility labels (`TEXT_SECONDARY` idle / full red or green active).
2. **Enthusia-Grade VGS & Assist Right Bay (`186..308px`)**:
   - **4-Corner Dynamic Chassis Diagram**: Beveled tire blocks with subtle tread ribs, thermal color fill + inner rim highlight, and adjacent vertical suspension/load bars (`#FFB000` / cyan-free xenon white) showing compression & weight transfer cleanly, plus front-wheel average temperature & per-axle slip hint.
   - **Calibrated G-Force Bullseye**: Concentric `0.5G` and `1.0G` rings with tick crosshairs, live radial force tether vector from origin to puck, and crisp `G` numeric readout.
   - **Backlit Dashboard Assist Lenses (`ABS | TCS | ASM`)**: Sunken stencil indicators modeled after GT4 `#33`/`#34`/`#63`—dim smoked glass when OFF, crisp backlit xenon border/label when ARMED, and bright amber alert illumination during active `ABS` / `TCS` / `ASM` intervention.
