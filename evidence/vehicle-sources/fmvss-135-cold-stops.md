# Laden FMVSS 135 cold-stop comparison

The simulator's instantaneous full service pedal stopped both cars about 11–12 m short of the contractor's published distances. The independent check uses 12 original stops, the observed entry speed for each run, the scale-measured loaded total and the recorded static axle split. It gives a full-pedal sensitivity with the known load and speed. The contractor's time-varying pedal force and speed history are unavailable.

| Contractor test and comparison role | Catalog base mass | Actual loaded mass | Front and rear scale readings | Applied front fraction | Actual-distance MAE |
| --- | ---: | ---: | ---: | ---: | ---: |
| C55100, 2005 U.S. Scion tC 5MT, same production configuration | 1,317.69 kg | 1,789 kg | 961 / 829 kg | 53.687% | 11.402 m |
| C45107, 2004 U.S. Prius HSD, generation and powertrain proxy for the Japanese 2003 Prius G Touring Selection | 1,290 kg | 1,721 kg | 889 / 832 kg | 51.656% | 11.726 m |

The Scion contractor sheet gives the actual loaded total as 1,789 kg and the two rounded axle weights sum to 1,790 kg. The replay uses the measured total and the ratio of front to summed axle readings. The contractor also measured the unloaded Scion at 1,315 kg and the unloaded U.S. Prius at 1,344 kg. The original replay used the Scion's 1,120 kg game-derived base mass. Toyota's published manual-transmission curb mass now supplies the 1,317.69 kg catalog input. The replay applies the contractor's loaded condition directly, and all 12 neutral stopping distances were identical in the 120 Hz and 240 Hz before/after runs at each respective timestep. The Prius proxy still has market and tire differences. [Scion production evidence](scion-2005-tc.md) · [Scion scale sheet, PDF p. 9](https://archive.org/download/SafetyComplianceTestingForFmvss1352005ScionTc/4627.pdf#page=9) · [Prius scale sheet, PDF p. 9](https://www.carsandracingstuff.com/library/reports/4598.pdf#page=9)

## Per-run results at 120 Hz

The simulated distance at **each recorded entry speed** is compared with the corresponding measured distance. A separate simulation at **100 km/h** gives 38.410 m for the Scion and 38.377 m for the Prius. The corrected column preserves the contractor's SAE J299 values. Comparing those corrections with the nominal-speed run gives MAEs of 11.356 m for the Scion and 11.756 m for the Prius. The replay applies no correction formula to the observations or the simulated distances.

| Test | Stop | Entry (km/h) | Measured (m) | Simulated at entry (m) | Simulated minus measured (m) | Published J299-corrected (m) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scion | 1 | 100.25 | 53.2 | 38.601 | -14.599 | 52.9 |
|  | 2 | 100.46 | 49.8 | 38.761 | -11.039 | 49.4 |
|  | 3 | 100.02 | 48.5 | 38.426 | -10.074 | 48.5 |
|  | 4 | 99.97 | 49.9 | 38.387 | -11.513 | 50.0 |
|  | 5 | 100.46 | 48.9 | 38.761 | -10.139 | 48.4 |
|  | 6 | 100.05 | 49.5 | 38.448 | -11.052 | 49.4 |
| Prius proxy | 1 | 99.35 | 49.7 | 37.884 | -11.816 | 50.3 |
|  | 2 | 99.88 | 50.3 | 38.286 | -12.014 | 50.4 |
|  | 3 | 99.12 | 50.8 | 37.711 | -13.089 | 51.7 |
|  | 4 | 99.57 | 50.4 | 38.051 | -12.349 | 50.8 |
|  | 5 | 100.25 | 49.4 | 38.568 | -10.832 | 49.2 |
|  | 6 | 100.74 | 49.2 | 38.942 | -10.258 | 48.4 |

The original sheets specify neutral, a nominal 100 km/h entry, brake temperature and pedal force bounds. Scion run 5 has a crossed-out maximum pedal force. Prius run 3 lists 523.34 N. All twelve rows are retained as distance comparisons. The period regulation specifies a reference-tire road-surface friction measurement. The simulation uses its usual flat dry-road grip setting of 1.0 and the existing vehicle tire parameters. Brake temperature, force buildup, wheel-lock criteria, wind, and individual tire pressures remain outside this replay. [Scion cold-stop sheet, PDF p. 13](https://archive.org/download/SafetyComplianceTestingForFmvss1352005ScionTc/4627.pdf#page=13) · [Prius cold-stop sheet, PDF p. 13](https://www.carsandracingstuff.com/library/reports/4598.pdf#page=13) · [Period FMVSS 135](https://www.govinfo.gov/content/pkg/CFR-2004-title49-vol5/pdf/CFR-2004-title49-vol5-sec571-135.pdf#page=14)

The example advances the production chassis solver from a straight, zero-yaw initial state with an instantaneous 100% service-brake command and zero throttle. It interpolates the stop at 0.1 m/s. A local copy of the catalog profile disconnects conventional and hybrid driveline force for these runs. It preserves the service-brake and road-resistance inputs. Every neutral replay reported zero driveline force. At 120 Hz the coupled control requests up to 0.696 kN at zero throttle in the Scion with the production profile, compared with 1.399 kN with the earlier game-derived profile. The modeled Prius requests zero. At this pedal demand the coupled and disconnected runs produce the same stopping distances. The largest actual-speed distance difference between 120 Hz and 240 Hz is 0.0000761 m. These results are a separate source-specific check. They do not change the canonical road-test enrollment or establish compliance.

## Reproduce

```sh
cargo run --release -p frankenrace-sim --example cold_stop_replay
cargo test -p frankenrace-sim --example cold_stop_replay
```

The transcription records the original PDF URL, report identifier, SHA-256, individual observations and scan-page locators. These are factual data from PDF pp. 6, 9 and 13 rather than copies of the source reports. [Source receipt](fmvss-135-cold-stops.json) · [Replay example](../../crates/frankenrace-sim/examples/cold_stop_replay.rs)
