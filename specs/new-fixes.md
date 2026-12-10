# New Fixes

## 1. Particles, Wet-Weather VFX & Post-Processing Glitches

- **Broken textured/gridded spray plume** (`video_1.mp4`, `00:00.000–00:02.667`): The tire spray/smoke erupting behind the player car renders as a dense, opaque stack of hard-edged gray-beige quads showing a repeating brick/window-grid pattern (most obvious at `00:00.333`, `00:01.000`, and `00:02.667`). It looks like the particle emitter is likely sampling the wrong texture atlas slot or missing soft alpha falloff.
- **Giant screen-center haze quad with visible straight borders** (`m0_dijon_dusk_wet_brake.png`): A massive translucent circular mist/spray effect engulfs the player car and AI pack, and its hard straight polygon edges cut sharply across the asphalt just below the rear diffuser and off to the right. Faint concentric rings are also visible around the outer edge of the haze.
- **Floating "cotton-ball" radial sprites** (`m0_dijon_night_orbit.png`): Five to six identical soft radial-gradient white circles hover in a loose arc right above the player car's rear deck and spoiler, reading as floating bokeh discs rather than volumetric exhaust or spray.
- **Popping exhaust/tire puffs** (`video_2.mp4`, `00:00.667–00:01.333`): Two symmetrical round gray-white puffs appear at the rear corners of the orange car at `00:00.667` and abruptly vanish by `00:01.333` instead of dissipating into a continuous trail.
- **Stray green glow smudge** (`video_2.mp4`, `00:00.000–00:00.667`): A bright mint-green translucent halo/smudge floats along the right flank of the green coupe (between it and the orange car) before disappearing.
- **Blotchy wet-asphalt noise** (`m0_dijon_dusk_wet_brake.png`): The wet track surface uses low-frequency orange-brown and dark-blue Perlin-like blotches that look like camo or rust stains rather than wet pavement sheen.
- **Binary puddle reflections & specular fireflies** (`video_1.mp4`, `video_2.mp4`):
  - In `video_1.mp4` (`00:00.000–00:02.667`), puddles on the right side of the road reflect bright building lights with razor-sharp, jagged edges against pitch-black dry asphalt and crawl/shimmer heavily as the camera moves.
  - In `video_2.mp4` (`00:02.333–00:02.667`), a harsh cluster of jagged bright-white specular blotches/fireflies suddenly erupts on the wet curb/road just left of the telemetry widget.
- **Oversized, sparse rain streaks** (`m0_dijon_dusk_wet_brake.png`, `m0_dijon_night_orbit.png`, `video_1.mp4`, `video_2.mp4`):
  - A lone thick, blurry diagonal streak cuts down the left side of the road in `m0_dijon_dusk_wet_brake.png`.
  - In `m0_dijon_night_orbit.png`, a vertical white rain streak lines up right on top of the left spoiler endplate, making it look like a giant RC antenna.
  - Isolated bright white streaks flash inconsistently in `video_1.mp4` (`00:01.333`, slicing down the sky) and `video_2.mp4` (`00:00.667`, vertical dash near the blue car).

## 2. Environment Geometry, City Assets & Track Defects

- **Floating disconnected black beams in mid-air** (`m1_detroit_dusk.png`): Three thick, flat dark polygonal bars form a sharp V/Y shape suspended in the upper-center sky with open endpoints attached to nothing (likely oversized/misplaced overhead utility or traffic-light support wires).
- **Swiss-cheese skyscraper corruption** (`m1_sandiego_day.png`): The tall buildings on the right side (below the lap-timer card and left of the `FAT JOE` sign) and the adjacent crane are riddled with jagged holes, noisy black-and-white stippling, and transparent patches showing sky straight through solid walls—likely broken alpha-clipping masks or LOD z-fighting.
- **Over-exposed glowing tower caps** (`m1_tokyo_dusk.png`, `video_1.mp4`): The two large brick cylindrical towers in the center-right background are topped with blinding white translucent faceted/wireframe domes that look like broken glass/emissive shaders. In `m1_tokyo_dusk.png`, the closer cap bleeds directly behind the top-right HUD timer.
- **Garbled, washed-out bridge banner** (`video_3.mp4`, `00:00.333–00:02.667`): The overhead Laguna Seca / Mazda bridge fascia displays stretched, repeating garbled lettering (`mmmmmmm`) in the center section and looks oddly hazy/low-contrast against the dark underside of the span.
- **Mangled background shards & misaligned building shadow** (`m1_atlanta_dusk.png`):
  - Below the top-left track badge (`ATLANTA · UPTOWN ATLANTA SPRINT`), the far-left background dissolves into jagged, exploded-looking diagonal triangles.
  - The giant center skyscraper uses a coarse, pixelated vertical-stripe texture with a dark rectangular smudge/shadow floating across its lower-middle facade, misaligned with the building edges.
  - On the far right, a distant skyline spire has bright white edge-bleed against the dusk haze.
- **Floating storefront billboard & jagged rubble** (`m1_detroit_dusk.png`): Behind the left brick building, a dark gridded billboard/wall with a small tower nub appears detached above the pitched house roofs with noisy aliased edges. Across the street in front of `STINCHCOMB AUTO`, the dark sidewalk debris piles read as spiky, unshaded polygon clumps.
- **Catch-fence moiré & bare hillsides** (`video_3.mp4`, `00:00.000–00:02.667`): Both left and right chain-link catch fences suffer from heavy moiré and shimmering during motion, while the hills behind them look like flat brown slopes dotted with abrupt dark blob trees under a cloudless gradient sky.
- **Road markings, curbs & seam artifacts**:
  - **Diagonal street-grid spawn** (`m1_atlanta_dusk.png`, `m1_sandiego_day.png`): In Atlanta, the starting grid crosses a white intersection line diagonally toward the curb. In San Diego, the player and front-left AI car spawn straddling a raised concrete sidewalk curb at the bottom of the frame, with a weirdly stretched dark ribbed/grate texture patch just ahead of the player's nose.
  - **Sloppy crosswalks & smeared lines** (`m1_tokyo_dusk.png`): The perpendicular crosswalks in front of the pack meet awkwardly with misaligned stripes, and the white dashed centerline directly behind the player car is heavily smeared/low-res.
  - **Sharp road/curb seams** (`m0_dijon_night_orbit.png`, `m1_detroit_dusk.png`): A bright jagged white crack/seam cuts across the asphalt behind the right-hand car in `m0_dijon_night_orbit.png`. In `m1_detroit_dusk.png`, an abrupt dark trench/seam separates the foreground asphalt from the tan tiled intersection slab on the right.
  - **Primitive trackside architecture** (`m0_dijon_day_hud.png`, `m1_sandiego_day.png`): Dijon's gantry pillars sit directly on the shoulder with no footings next to flat untextured box walls, and its checkered start/finish line looks unevenly stretched. Petco Park's concrete overhang and black-and-yellow hazard wall in San Diego show flat untextured shading and stretched stripes, and the center parking garage shows noisy vertical banding.

## 3. Lighting, Shadows & Skybox

- **Square streetlamp glow billboards & detached heads** (`m0_dijon_day_hud.png`, `m0_dijon_dusk_wet_brake.png`, `m0_dijon_night_orbit.png`): In all three Dijon shots, the glowing lamp heads float beside the pole tips with no mounting arms. In `m0_dijon_night_orbit.png`, the glow sprites clearly expose hard square borders and blocky pixel dithering around every lamp.
- **Dead-pixel stars in bright dusk skies** (`m0_dijon_dusk_wet_brake.png`, `m0_dijon_night_orbit.png`, `m1_detroit_dusk.png`, `m1_tokyo_dusk.png`, `video_1.mp4`, `video_2.mp4`): Uniform, single-pixel white dots cover the sky even during bright peach/pink dusk, reading more like sensor salt noise than varied-magnitude stars.
- **Missing directional car shadows & weak ground contact**:
  - On the placeholder sedan builds (`m0_dijon_day_hud.png`, `m1_atlanta_dusk.png`, `m1_sandiego_day.png`), cars lack tight ambient-occlusion contact shadows under their rear bumpers and wheels, making them feel pasted onto the road.
  - In `video_3.mp4` (`00:00.000–00:02.667`), the bridge casts a strong dark shadow band across the daytime asphalt, yet none of the four cars cast directional shadows—only faint centered under-chassis blobs—and the lead cars barely darken as they reach the bridge shadow (`00:02.667`).
  - In `video_2.mp4` (`00:01.667–00:02.667`), the blue and yellow coupes turning right onto the cross-street look like they are hovering over the wet road due to weak underside shadowing.
- **Headlights & brake lights not interacting with surroundings**:
  - In `m0_dijon_night_orbit.png`, the player car's bright white protruding headlight boxes cast virtually no light onto the asphalt or onto the adjacent gray car inches away from the right lamp.
  - In `m0_dijon_dusk_wet_brake.png`, a tiny hot orange-white flare floats above the center license plate while intense red light bleeds unnaturally across the entire lower bumper/diffuser.
  - In `m1_tokyo_dusk.png`, two fuzzy white headlight/reflection blobs bleed upward above the player car's front hood silhouette.
  - In `m1_atlanta_dusk.png` and `m1_detroit_dusk.png`, harsh white glare sprites poke out between tightly packed AI cars.

## 4. Vehicle Models, Shading & Collisions

- **Car-to-car clipping across grids and races**:
  - **San Diego** (`m1_sandiego_day.png`): The player's left spoiler endplate and rear bumper directly intersect the right side of the white AI car.
  - **Atlanta & Dijon** (`m0_dijon_day_hud.png`, `m1_atlanta_dusk.png`): The player's left wing endplate visually overlaps the front-left AI car's rear right corner.
  - **Tokyo night** (`video_1.mp4`, `00:00.000–00:02.667`): The player car stays locked against the left AI car's rear fender for the entire clip with overlapping corners and red noisy spray spilling under the AI car's wheel (`00:00.000–00:01.000`).
  - **Laguna Seca** (`video_3.mp4`, `00:02.000–00:02.667`): The orange prototype steers into and visibly overlaps the green coupe's rear-right corner with no collision response, sparks, or shadow contact.
- **Placeholder sedan geometry & material issues** (`m0_dijon_night_orbit.png` & `m0_*`/`m1_*`):
  - **Mismatched flat-shaded glass**: Up close in `m0_dijon_night_orbit.png`, the windshield is opaque dusty pink, the front side glass triangle is bright pale blue, and the rear side window is steel-blue because of harsh flat face normals with zero transparency or reflection.
  - **No wheel-well cutouts & odd wheel artifacts**: Tires intersect flat body slabs with no arch recess, the adjacent gray car's rear tire sidewall renders strangely reddish-brown, and a dark flat plate pokes out under the player's left rear tire.
  - **Floating stalkless mirrors & snowplow splitter**: Side mirrors are untextured boxes stuck straight onto the window frame without stalks, and the front splitter juts out as a plain dark slab.
  - **Clone grid**: All four cars share the exact same white/silver boxy body, differing only in tiny wing-endplate and mirror tints.
- **Higher-detail car shading quirks** (`video_1.mp4`, `video_2.mp4`, `video_3.mp4`):
  - In `video_1.mp4` (`00:00.000–00:02.667`), a solid blown-out white horizontal specular strip runs continuously across the player car's rear deck/wing.
  - In `video_3.mp4` (`00:00.000–00:02.667`), the orange car's teal cockpit canopy looks flat and toy-like, a static bright white highlight line sits across the rear engine deck, and the green coupe ahead has overly bright white rear wheel wells/bumper trim (`00:00.000–00:01.000`).

## 5. HUD & UI Nitpicks

- **RPM arc collides with `km/h` label** (every HUD screenshot and video): Whenever RPM climbs above idle, the cyan arc on the bottom-right speedometer slices straight across the `k` in `km/h · 1 · XXXX rpm` (`m0_dijon_day_hud.png`, `m1_atlanta_dusk.png`, `m1_detroit_dusk.png`, `m1_sandiego_day.png`, `m1_tokyo_dusk.png`, and `video_1.mp4`–`video_3.mp4`). At idle (`0 km/h`, `850 rpm` in `m0_dijon_dusk_wet_brake.png`), the arc disappears completely.
- **Missing backdrop on bottom control bar in videos** (`video_1.mp4`, `video_2.mp4`, `video_3.mp4`): All HUD screenshots render `WASD / Arrows Drive ...` inside a clean dark rounded pill, but the dark pill container vanishes in all three videos—leaving low-contrast gray text directly over the asphalt and colliding unreadably with the bright smoke plume in `video_1.mp4` (`00:00.000–00:02.667`).
- **Minimap dot bugs**:
  - **Completely empty minimap** (`video_3.mp4`, `00:00.000–00:02.667`): Neither the player dot nor any AI dots appear on the Laguna Seca track outline.
  - **Total dot occlusion** (`m1_atlanta_dusk.png`, `m1_detroit_dusk.png`, `m1_sandiego_day.png`, `m1_tokyo_dusk.png`, `video_1.mp4`): The red player marker completely covers all three AI markers, while in Dijon they pile into a tight overlapping blob.
- **Muddy `GO!` fade-out overlap** (`video_3.mp4`, `00:00.000–00:00.333`): At `00:00.000`, `CURRENT LAP` already reads `00:00.42` while `GO!` is still fully opaque, and at `00:00.333` the semi-transparent fading modal creates a murky gray box right over the track bridge.
- **Minor panel layout & typography roughness** (all HUD views):
  - **Dead pill row**: Six unlit dark-gray dashes sit permanently under `POSITION / LAP` with no clear active meaning during the race.
  - **Mixed font styling**: `4th` / `3rd` is italicized while `/ 4` and `1/3` are upright, creating uneven spacing and baseline rhythm.
  - **Mismatched badge width**: The track name pill under the top-left card extends noticeably past the right edge of the `POSITION / LAP` card on longer track names like Atlanta and San Diego.
  - **Static telemetry values**: Tire temps sit around 82°C–84°C across every track, weather state, and race start (including `00:00.42` in `video_3.mp4` and soaking wet night starts in `video_1.mp4`/`video_2.mp4`), with flat neon-green tire rectangles.


