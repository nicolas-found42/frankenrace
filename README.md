# Frankenrace

[Watch the gameplay trailer](media/trailer/frankenrace.mp4) · [Shot list and telemetry](media/trailer/README.md)

A rain front is crossing the circuit. You have three laps, four cars and a decision to make on slicks. Stay out for one more lap, or take the long way through the pits?

Frankenrace is a **native Rust + Metal 3D + Vello desktop motorsport simulator** powered by **30 programming languages** with **zero JavaScript and zero TypeScript**. A custom `wgpu` Native Metal HDR PBR 3D renderer (`frankenrace-render3d`) renders all 4 *Midnight Club 3* 3D open-world cities (San Diego, Atlanta, Detroit, Tokyo) with 3D collision & Free Roam, 6 flagship *Gran Turismo 4* 3D circuits (Tsukuba, Laguna Seca, Nürburgring Nordschleife, Special Stage Route 5, Tokyo R246, Côte d'Azur), 4 GT4 Photo Travel 3D showrooms, and 1,262 articulated 3D vehicles — sharing the GPU device directly with Vello for a crisp HUD and collapsible Xilem/Masonry Pit Wall drawer (`Tab`). Zig synthesizes real-time engine and race audio, Python brings the rain, Java drives the field, C# runs the pit crew, and COBOL signs the official results sheet.

[Build the native desktop app](https://nicolas-found42.github.io/frankenrace/manual/start.html#offline) · [Open the pit manual](https://nicolas-found42.github.io/frankenrace/manual/start.html) · [Meet all 30 languages](https://nicolas-found42.github.io/frankenrace/manual/languages.html)

[![Four cars accelerate off the grid](media/field.gif)](https://nicolas-found42.github.io/frankenrace/manual/start.html#offline)

## Run natively on desktop

Install Rust (`1.100+`) and the polyglot toolchains, then launch the native desktop app:

```sh
cargo run --release --bin frankenrace
```

Run the full 30-language verification suite (including the live `wgpu`/`naga` GLSL ES wet-surface GPU test and full Practice → Qualifying → Grand Prix → Replay simulation):

```sh
cargo test --workspace
```

## Check affected code before opening a PR

Run `python3 scripts/ci-affected.py --base origin/main` to see which
packages CI will check for your committed changes. Add
`--run format`, `--run typecheck`, `--run lint`, `--run build`, or
`--run test` to run an individual check, or `--run all` for all five. The test command uses
[cargo-nextest](https://nexte.st/) and Cargo's example and doctest runners.
Use rustfmt from Rust 1.100.1 to match CI's changed-line format check.

The required handbook check runs on every PR. Changes to contained native
source select its Cargo packages and their downstream dependents. Shared
runtime or simulation code, language sources, assets, vehicle evidence,
manifests, tooling, and unclassified paths trigger the full suite, including
the Python receipt checks and the 120 Hz fleet sweep. Pushes to `main`,
merge-queue checks, published releases, and manual workflow runs also run
the full suite.

## Your first weekend

Choose **Run Full Weekend**. Leave **AI drives my car** checked for a first look from the pit wall. Practice gives you a lap to learn the course. Qualifying sets the grid. Then the Grand Prix brings a moving shower over six sectors.

Ready to drive? Clear **AI drives my car** in the Pit Wall. The other cars keep their shared compiled Java driver.

| At the wheel | Controls |
| --- | --- |
| Accelerate and brake | W / S, ↑ / ↓, gamepad triggers, or supported macOS wheel pedals |
| Reverse | Hold B |
| Steer | A / D, ← / →, gamepad left stick, or supported macOS steering wheel |
| Handbrake | Space |
| Call for your selected tyres | P while driving manually |
| Mute Zig DSP synthesizer | M |
| Toggle the driving HUD in a live session | H |
| Cycle 3D camera (Chase / Far / Bonnet / Bumper / Orbit / TV) | C |
| Toggle collapsible Pit Wall & Garage Showroom drawer | Tab |
| Restart session | R |

## Watch the pit wall work

[![Cars peel off the straight into their service boxes as rain falls at dusk](media/pitlane.gif)](https://nicolas-found42.github.io/frankenrace/manual/guides.html#pit-stop)

Pick **Pit grandstand** to watch the cars leave the fast lane and turn into their boxes. After the finish, open **Watch Replay** and search the Perl race diary for **NOVA pit lap:1**. You can jump from the call to the tyre change and see where the other cars were at that instant.

[Call a pit stop](https://nicolas-found42.github.io/frankenrace/manual/guides.html#pit-stop) · [Find an incident in the replay](https://nicolas-found42.github.io/frankenrace/manual/guides.html#replay) · [Compare two laps](https://nicolas-found42.github.io/frankenrace/manual/guides.html#compare)

## Open the engine cover

Each car uses a physical profile for acceleration, braking, cornering and contact. The garage shows the source used for that car. The catalog audit lists the available manufacturer, road-test and donor-game inputs by vehicle ID. [Vehicle physics and reproducible driving tests](evidence/vehicle-physics.md)

The starter lights run on a Yosys-synthesized Verilog netlist. A Piet painting warns each car about nearby traffic. A Prolog steward rules on checkpoint crossings before SQLite records the split. Zig synthesizes real-time DSP audio into `cpal`. Go archives the replay film, and Rockstar plays the winner out.

Open **Programme (30)** in the Xilem Pit Wall to see live execution counters and inspect every native language source file.

[Language-by-language reference](https://nicolas-found42.github.io/frankenrace/manual/languages.html) · [Architecture and verification](https://nicolas-found42.github.io/frankenrace/manual/engineering.html) · [Control reference](https://nicolas-found42.github.io/frankenrace/manual/controls.html)

The offline verification weekend takes all four cars through practice, qualifying and a wet Grand Prix. All four stop for wets, the Go replay reaches their recorded finishing positions, and the workspace test suite executes all 30 languages natively. [Read the test evidence](https://nicolas-found42.github.io/frankenrace/manual/engineering.html#verified-weekend)

Scenery adapts IGN aerial imagery of Dijon-Prenois to an original circuit. [Scenery and software credits](https://nicolas-found42.github.io/frankenrace/manual/engineering.html#credits)
