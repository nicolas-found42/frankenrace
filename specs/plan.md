Visual Bug Fix Specification

Execute in strict priority order (P0 → P1 → P2). After each milestone batch, regenerate the relevant captures in the Verification Matrix, inspect every frame/screenshot against the ticket's Verify gate, and commit only when all gates in that batch pass without regressions.

Verification Capture Matrix

Regenerate these captures to prove fixes:

⚬ Stills: dijon_day_hud, dijon_dusk_wet_brake, dijon_night_orbit, atlanta_dusk, detroit_dusk, sandiego_day, tokyo_dusk.
⚬ 3s Clips (≥30 fps, inspected at 0.0s / 0.3s / 1.0s / 2.0s / 2.7s): tokyo_midnight_drive, final_tokyo_drive, final_laguna_drive.

1. Shaders & VFX (SHD-01 – SHD-07)

SHD-01 [P0] Brick/Grid-Textured Spray Plume

⚬ Ref: m2_tokyo_midnight_drive.mp4 (00:00.0–00:02.7)
⚬ Fix: Audit tire-spray particle material/bind group so it samples a soft procedural or radial-noise smoke texture (never a city/building atlas slot) with standard alpha blending and radial alpha falloff to 0.0 at quad borders.
⚬ Verify: Across all frames of tokyo_midnight_drive, tire spray shows zero hard polygon edges, zero repeating brick/window patterns, and smooth alpha dissipation behind the car.

SHD-02 [P0] Hard-Edged Wet-Haze Quad & Floating Bokeh Discs

⚬ Ref: m0_dijon_dusk_wet_brake.png, m0_dijon_night_orbit.png
⚬ Fix: Add depth-buffer soft-particle fade (smoothstep(0, fadeDist, sceneDepth - particleDepth)) to spray/mist billboards, cap maximum billboard radius, and replace uniform stationary circles with velocity-stretched, varied-size, alpha-faded particles.
⚬ Verify: In dijon_dusk_wet_brake, no straight quad borders or concentric rings cut across the asphalt or diffuser; in dijon_night_orbit, no floating uniform circular discs hover above the rear deck.

SHD-03 [P0] Missing Directional Car Shadows & Weak Contact AO

⚬ Ref: m4_final_laguna_drive.mp4, m4_final_tokyo_drive.mp4, m0_dijon_day_hud.png, m1_atlanta_dusk.png, m1_sandiego_day.png
⚬ Fix: Include all vehicle chassis/wheel meshes in the directional shadow-caster pass, ensure vehicles receive environment shadows (e.g., overhead bridges), and darken/tighten grounded contact AO directly under tires and bumpers.
⚬ Verify: Every car in daytime (dijon_day_hud, sandiego_day, final_laguna_drive) casts a directional shadow matching scene sun angle (matching the Laguna bridge shadow) and visibly darkens when passing under the bridge; night/dusk turning cars (final_tokyo_drive) appear firmly grounded on wet asphalt.

SHD-04 [P1] Unclamped Bloom, Dead Headlights & Specular Strips

⚬ Ref: m1_tokyo_dusk.png, m0_dijon_dusk_wet_brake.png, m0_dijon_night_orbit.png, m1_atlanta_dusk.png, m1_detroit_dusk.png, m2/m4 clips
⚬ Fix: Clamp HDR emissive intensity on Tokyo tower caps and brake/headlight flares, enforce a minimum roughness floor on painted car decks to eliminate blown-out white horizontal specular bands, attach forward light-emitting volumes/projectors to headlights, and cull/attenuate headlight glare sprites occluded by car bodies.
⚬ Verify: Tokyo tower domes do not clip to pure white behind the top-right HUD; dijon_night_orbit headlights cast visible forward light onto asphalt and adjacent surfaces; dijon_dusk_wet_brake has no stray center-plate hotspot or full-bumper red bleed; no harsh white glare pokes between packed AI cars or above the player hood.

SHD-05 [P1] Blotchy Wet Asphalt, Binary Puddles & Specular Fireflies

⚬ Ref: m0_dijon_dusk_wet_brake.png, m2_tokyo_midnight_drive.mp4, m4_final_tokyo_drive.mp4
⚬ Fix: Replace hard-threshold puddle masks and low-frequency orange/blue noise with multi-octave noise + smoothstep roughness blending, and add GGX/grazing-angle specular clamping or roughness-based anti-aliasing on wet curbs.
⚬ Verify: Wet Dijon asphalt reads as cohesive damp tarmac rather than rust/camo blotches; Tokyo puddles blend smoothly into damp road without jagged binary reflection edges; final_tokyo_drive (00:02.3–00:02.7) produces no white specular firefly bursts along the curb.

SHD-06 [P1] Square Streetlamp Glows, Popping Puffs & Stray Green Smudge

⚬ Ref: m0_dijon_night_orbit.png, m4_final_tokyo_drive.mp4 (00:00.0–00:01.3)
⚬ Fix: Force radial light-halo shaders to evaluate to 0.0 before length(uv - 0.5) >= 0.48, apply smooth alpha-in/alpha-out lifetime curves to exhaust/tire puffs, and remove or fix the mis-tinted mint-green emitter/halo beside the green coupe.
⚬ Verify: All Dijon night streetlamp halos fade smoothly with zero visible square edges or blocky dithering; final_tokyo_drive shows no sudden pop-out puffs at 00:01.3 and no stray mint-green smudge along the green coupe's right flank.

SHD-07 [P2] Dusk Starfield Noise & Near-Camera Rain Streaks

⚬ Ref: m0_dijon_dusk_wet_brake.png, m0_dijon_night_orbit.png, m1_detroit_dusk.png, m1_tokyo_dusk.png, m2/m4 Tokyo clips
⚬ Fix: Scale starfield opacity by night factor (zero/near-zero during bright dusk) with varied star sizes/intensities, and enforce a minimum camera-distance spawn shell plus finer, denser rain streaks.
⚬ Verify: No single-pixel salt-noise dots appear in bright peach dusk skies (dijon_dusk, detroit_dusk, tokyo_dusk), and no thick lone rain streaks slice across the foreground or align like an antenna over the spoiler.

1. Assets, Tracks & Collisions (AST-01 – AST-07)

AST-01 [P0] Grid Spawn Curb Overlap & Car-to-Car Clipping

⚬ Ref: m0_dijon_day_hud.png, m1_atlanta_dusk.png, m1_sandiego_day.png, m2_tokyo_midnight_drive.mp4, m4_final_laguna_drive.mp4
⚬ Fix: Clamp starting grid slots strictly inside drivable lane bounds (aligned to road heading, with margin from curbs), expand vehicle physics colliders to match full visual width including mirrors/spoilers, and widen AI lateral separation/avoidance margins.
⚬ Verify: Zero cars spawn on sidewalks, straddling curbs, or angled diagonally across intersections (atlanta_dusk, sandiego_day); zero mesh intersections occur at grid launch (dijon_day, atlanta_dusk, sandiego_day) or during pack driving (tokyo_midnight_drive, final_laguna_drive 00:02.0–00:02.7).

AST-02 [P0] Swiss-Cheese Skyscrapers & Exploded Background Geometry

⚬ Ref: m1_sandiego_day.png, m1_atlanta_dusk.png
⚬ Fix: Fix corrupt/inverted alpha-cutout masks or coplanar Z-fighting on San Diego's right-side skyscrapers/crane, repair the broken far-left LOD/index buffer in Atlanta, remove the floating misaligned rectangular shadow decal on Atlanta's center skyscraper, and fix bright edge-bleed on Atlanta's distant right spire.
⚬ Verify: In sandiego_day, right-hand towers and crane render solid without transparent sky holes or stippled noise; in atlanta_dusk, far-left background silhouettes have intact geometry, the center facade has no floating misaligned shadow box, and the far-right spire has clean fog-blended edges.

AST-03 [P0] Floating Mid-Air Black Beams & Detached Billboard

⚬ Ref: m1_detroit_dusk.png
⚬ Fix: Remove or properly anchor the orphaned overhead V/Y black beams to trackside poles, and ground/re-pivot the detached dark billboard/tower nub above the left-side houses.
⚬ Verify: In detroit_dusk, no unsupported dark bars float across the upper-center sky and all billboards/signs connect cleanly to supporting structures without aliased floating silhouettes.

AST-04 [P1] Garbled Laguna Banner UVs, Fence Moiré & Bare Hills

⚬ Ref: m4_final_laguna_drive.mp4 (00:00.0–00:02.7)
⚬ Fix: Fix UV clamp/tiling and contrast on the overhead Laguna bridge banner to remove repeating mmmmmmm stretching, enable mipmaps + anisotropic filtering + alpha-to-coverage on catch fences, and add basic ground texture variation/sky clouds to break up flat brown hills.
⚬ Verify: In final_laguna_drive, the bridge banner reads cleanly without repeating garbled glyphs, catch fences do not shimmer heavily with moiré across frames, and hillsides show cohesive terrain detail.

AST-05 [P1] Unwelded Road Seams & Stretched Markings/Decals

⚬ Ref: m0_dijon_night_orbit.png, m1_detroit_dusk.png, m1_sandiego_day.png, m1_tokyo_dusk.png, m0_dijon_day_hud.png
⚬ Fix: Weld or skirt adjacent road/intersection mesh edges to eliminate bright cracks and dark trenches, normalize UV aspect ratios on San Diego grate patches, Tokyo crosswalks/centerlines, and Dijon's start/finish checker strip, and increase decal texture filtering/resolution.
⚬ Verify: No white crack seam in dijon_night_orbit, no dark intersection trench in detroit_dusk, no stretched ribbed patch ahead of the player in sandiego_day, and crisp, properly aligned crosswalks/centerlines in tokyo_dusk and checkered line in dijon_day_hud.

AST-06 [P2] Placeholder Sedan Geometry/Materials & Hero Car Trim Polish

⚬ Ref: m0_dijon_night_orbit.png, m0/m1 shots, m4_final_laguna_drive.mp4
⚬ Fix: Assign a unified dark reflective glass material across all sedan windows, recess wheel wells, fix the reddish tire-sidewall material and stray under-tire plate, add mirror stalks, assign distinct per-car livery colors, and tune the Laguna orange prototype canopy + green coupe bright white rear wheel-well trim.
⚬ Verify: In dijon_night_orbit, all windows match in material/reflection, wheels sit inside recessed arches with uniform dark rubber, and no plate protrudes under the rear tire; grids show distinct car colors instead of four silver clones; final_laguna_drive canopies and wheel-well trim shade naturally.

AST-07 [P2] Unanchored Streetlamps, Gantries & Primitive Trackside Props

⚬ Ref: m0_dijon_day_hud.png, m0_dijon_dusk_wet_brake.png, m0_dijon_night_orbit.png, m1_detroit_dusk.png, m1_sandiego_day.png
⚬ Fix: Add mounting arms connecting Dijon streetlamp heads to poles, add base footings/textures to Dijon gantry pillars and walls, refine Petco Park hazard stripes and parking-garage vertical banding, and replace spiky unshaded sidewalk debris clumps in Detroit.
⚬ Verify: Every lamp head attaches physically to its pole, gantry pillars meet the ground cleanly, and trackside structures/debris in Dijon, San Diego, and Detroit show clean UVs and shading.

1. HUD & Telemetry (HUD-01 – HUD-06)

HUD-01 [P0] RPM Arc Overlaps km/h Label & Disappears at Idle

⚬ Ref: All HUD screenshots & all three videos
⚬ Fix: Shorten the speedometer arc sweep (or shift the km/h · gear · rpm label inward/upward) to guarantee clear padding, and compute arc fill from rpm / redline_rpm (with a small non-zero minimum at idle) instead of (rpm - idle_rpm).
⚬ Verify: At idle (0 km/h, ~850 rpm in dijon_dusk_wet_brake), a small cyan idle segment is visible; across all speeds and gears in every still and video, zero pixels of the RPM arc intersect the km/h text.

HUD-02 [P0] Missing Laguna Minimap Dots & Total AI Dot Occlusion

⚬ Ref: m4_final_laguna_drive.mp4, m0/m1 shots, m2_tokyo_midnight_drive.mp4
⚬ Fix: Fix Laguna Seca world-to-minimap bounds/projection so all vehicle coordinates map inside the minimap viewport, and differentiate player vs. AI markers (e.g., distinct sizes, directional arrow/ring for player, contrasting outlines, or slight overlap offset).
⚬ Verify: All 4 vehicle markers render on the Laguna Seca minimap throughout final_laguna_drive, and AI markers remain distinguishable near the player marker at race starts across all tracks.

HUD-03 [P0] Missing Control-Hint Pill Backdrop in Video Builds

⚬ Ref: m2_tokyo_midnight_drive.mp4, m4_final_tokyo_drive.mp4, m4_final_laguna_drive.mp4
⚬ Fix: Restore the dark translucent rounded pill container (matching m0/m1 HUD styling) behind WASD / Arrows Drive ... with consistent z-order and contrast.
⚬ Verify: In all three video captures, the bottom control bar renders inside the same dark rounded pill as the still builds and remains legible over bright tire spray and wet reflections.

HUD-04 [P1] Murky GO! Modal Box & Lap-Timer Desync

⚬ Ref: m4_final_laguna_drive.mp4 (00:00.0–00:00.33)
⚬ Fix: Remove the translucent gray modal box behind GO! in favor of high-contrast outlined/drop-shadowed text, synchronize countdown release cleanly with CURRENT LAP = 00:00.00, and tighten the fade-out curve.
⚬ Verify: At race start in final_laguna_drive, no murky gray rectangle dims the center track/bridge during fade-out and GO! triggers right as the lap timer starts from zero.

HUD-05 [P1] Hardcoded Cold-Start Tire Temps & Dead 6-Dash Row

⚬ Ref: All HUD screenshots & all three videos
⚬ Fix: Seed initial tire temperatures from track/weather ambient baselines (e.g., cooler on wet/night starts than dry race temp) so temps visibly climb during driving, and either wire the 6 dashes beneath POSITION / LAP to real live state (sectors/start lights/splits) or remove them when inactive.
⚬ Verify: Cold wet night starts (tokyo_midnight_drive) initialize well below 82°C and shift dynamically with driving; the 6-dash bar either displays meaningful active state or is hidden during normal racing.

HUD-06 [P2] Mixed Card Typography & Track-Badge Width Overflow

⚬ Ref: m0/m1 HUD screenshots
⚬ Fix: Unify font style/baseline alignment across POSITION (4th / 4) and LAP (1/3) in the top-left card, and constrain the track-name pill width (or enable clean padding/ellipsis) so it aligns cleanly with the parent card's right edge on long track names (ATLANTA, SAN DIEGO).
⚬ Verify: Top-left card numerals share consistent slant and baseline rhythm, and the track badge right edge stays aligned within or flush with the POSITION / LAP card across all tracks.

Definition of Done

1. Every P0, P1, and P2 Verify criterion passes on freshly generated captures from the Verification Matrix.
2. Zero new clipping, shader compilation warnings, or HUD regressions introduced across any track or weather preset.
3. Build and automated test suite pass cleanly after the final commit.
