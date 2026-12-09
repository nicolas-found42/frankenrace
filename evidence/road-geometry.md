# MC3 city road grades

The city baker now retains source-game elevation for all 22 catalog routes across San Diego, Atlanta, Detroit and Tokyo. Midnight Club 3’s `city/*/*_city.aib` node coordinates provide height. The baker follows the selected route through that road graph and resamples elevation together with the horizontal centerline. Recovering the previously omitted heights reproduced all 7,040 shipped X/Z station pairs after existing 0.01 m rounding. Elevations are stored in meters rounded to 0.001 m for serialization. That output precision does not establish pavement accuracy. [City baker](../tools/mc3maps/bake_maps.py) · [Map catalog](../assets/maps/catalog.json)

Eight routes vary by more than 6 m vertically. Their steepest climbs and descents below are average grades over 50 m of horizontal path, with the windows beginning at existing stations. The other fourteen vary by at most 0.15 m. Across all routes, 181 single-station edges exceed 5% and 22 exceed 10% in either direction.

| Route | Height range (m) | Steepest 50 m descent | Steepest 50 m climb |
| --- | ---: | ---: | ---: |
| San Diego Bay | 7.00 | −9.13% | +9.12% |
| San Diego Oceans Eleven | 6.37 | −8.11% | +8.27% |
| San Diego Beach Cross | 7.00 | −9.55% | +8.78% |
| Atlanta Parketary | 7.02 | −7.71% | +7.71% |
| Atlanta Uptown | 8.62 | −8.14% | +8.08% |
| Atlanta Grid Circuit | 7.03 | −11.52% | +9.81% |
| Tokyo Tower Circuit | 8.05 | −6.88% | +7.07% |
| Tokyo Kinkoman | 12.43 | −5.94% | +5.88% |

The shared chassis projects gravity onto the local slope, reduces the static normal weight by `cos(grade angle)`, and converts between horizontal world velocity and road-plane velocity when evaluating tire forces. Grade is the signed rise per horizontal meter along the same segment chord used by the track station query. The interpolated height and grade wrap across the start line. The AI accounts for signed gravity along its forward braking preview and uses the horizontal projection of the reduced tire force. For scale, an idealized level stop from 25 m/s with a friction coefficient of 0.85 takes 37.5 horizontal meters. The same calculation on constant −10% and +10% grades gives 42.9 m and 33.9 m. Those are analytic illustrations, independent of drivetrain, aero, brake control and the city's varying slope. [FHWA engineering guide on grade and braking](https://highways.dot.gov/safety/speed-management/speed-concepts-informational-guide/chapter-4-engineering-and-technical) · [Chassis](../crates/frankenrace-sim/src/dynamics.rs) · [Route interpolation](../crates/frankenrace-sim/src/track_catalog.rs)

The AIB profile is an estimate of the game route's longitudinal grade. AIB carries centerline coordinates, with no measured crossfall, curb height or surveyed position on real streets. The two-dimensional simulation uses a local plane over each physics step and retains planar vehicle heading and steering geometry. Vertical-curvature loads, suspension movement, banking and per-wheel terrain contact are outside this model. Dijon uses its original flat course because there are no verified corresponding stations on the real circuit. Routes without an elevation profile also use flat ground. MC3's surface-map textures are rendered from strokes of the road graph for wet reflections, and 5,829 of the 7,040 route stations use the baker's 7.2 m minimum half-width. These sources establish the render mask and the simulated barrier widths. Recovering material, road edges and bank would require separately identified game road or collision faces, verified across the lane and at the correct deck on bridges and tunnels. [ASAM OpenDRIVE on elevation, superelevation and shape](https://simulation.pages.asam.net/opendrive-group/opendrive-antora-gen/ASAM_OpenDRIVE_Specification/v1.8.1/specification/10_roads/10_05_elevation.html)

## Reproduce a route trace

```sh
cargo run --release -p frankenrace-sim --example route_telemetry -- \
  san-diego/sd_circuit_med_bay_race01 /tmp/san-diego-road.jsonl 14000
cargo test --release -p frankenrace-sim grade --lib
```

Substitute any ID from the catalog and use an output path that does not exist. Each active frame records the station used before chassis integration, centerline elevation in meters, signed grade as rise per horizontal meter, and gravity along the horizontal vehicle-forward axis in m/s². Chassis `ax_mps2` includes this gravity term. Position and world velocity are horizontal. Elevation and grade are null for routes without a source profile, and grade gravity is zero. [Headless recorder](../crates/frankenrace-sim/examples/route_telemetry.rs)

A native San Diego Bay capture completed Practice at frame 9,197 with all four drivers. Their traces recorded maximum gravity contributions of about −1.01 m/s² on the climb near station 138.5 and +1.00 m/s² on the descent near station 223.6. NOVA applied powered reverse while recovering from wall contacts for 234 frames and went on to finish. [Shared driver and recovery logic](../crates/frankenrace-sim/src/weekend.rs)
