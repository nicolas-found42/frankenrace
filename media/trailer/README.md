# Frankenrace gameplay trailer

[Download the 35-second trailer](frankenrace.mp4) · 1080p · 60 fps · stereo

The race footage comes from headless runs of Frankenrace at revision `8279666` with the local 3D assets. A temporary variant of [capture_3d](../../crates/frankenrace-render3d/examples/capture_3d.rs) ran `WeekendSim` at 60 steps per second, recorded the player car’s dynamics after each step and used the game’s Metal renderer. The races use AI drivers. The Ford GT slide switches to steering, handbrake and throttle inputs. The camera follows the car while holding a near-fixed world heading so you can see it rotate.

| Time | Footage |
| --- | --- |
| 0–6.4 s | Special Stage Route 5, Tsukuba and San Diego. Watch the Ford GT pass the Skyline, then switch to the bonnet view as it passes the Supra. |
| 6.4–14.4 s | Times Square and San Marco showroom cameras. The 1969 Ford GT40, 1977 Lancia Stratos Rally and 1991 Mazda 787B lead the montage. The count comes from the [vehicle catalog](../../assets/cars/catalog.json). |
| 14.4–19.2 s | Nürburgring Nordschleife. The BMW M3 accelerates, turns and brakes. Front axle load is the sum of the two front wheel loads divided by all four wheel loads. |
| 19.2–21.6 s | Wet Route 5. The rear slip angle is the magnitude of the Ford GT’s `rear_slip_rad` converted to degrees. |
| 21.6–32 s | A bumper view at the Nürburgring, traffic in Ginza, rally cars at Tsukuba and a pass for the lead on Route 5. |
| 32–35.2 s | The Ford GT and the project address. |

The two telemetry shots play at real speed. Their graphics were added in the edit using the values logged with each frame. Other shots use speed changes, crops, colour grading and cuts between runs. The original electronic score, engine sounds driven by recorded RPM and tyre effects were mixed separately from the muted captures.
