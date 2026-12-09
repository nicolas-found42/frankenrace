# Frankenrace

A rain front is crossing the circuit. You have three laps, four cars and a decision to make on slicks. Stay out for one more lap, or take the long way through the pits?

Frankenrace is a **native Rust + Vello desktop motorsport simulator** powered by **30 programming languages** with **zero JavaScript and zero TypeScript**. Rust drives the Vello vector renderer and experimental Xilem/Masonry pit wall UI, Zig synthesizes real-time engine and race audio, Python brings the rain, Java drives the field, C# runs the pit crew, and COBOL signs the official results sheet.

[![Play WebAssembly Vello preview](media/play-in-browser.png)](https://nicolas-found42.github.io/frankenrace/web/index.html)

[Build the native desktop app](https://nicolas-found42.github.io/frankenrace/manual/start.html#offline) · [Open the pit manual](https://nicolas-found42.github.io/frankenrace/manual/start.html) · [Meet all 30 languages](https://nicolas-found42.github.io/frankenrace/manual/languages.html)

[![Four cars accelerate off the grid in the rotating pursuit camera](media/field.gif)](https://nicolas-found42.github.io/frankenrace/web/index.html)

## Run natively on desktop

Install Rust (`1.100+`) and the polyglot toolchains, then launch the native Vello desktop app:

```sh
cargo run --release --bin frankenrace
```

Run the full 30-language verification suite (including the live `wgpu`/`naga` GLSL ES wet-surface GPU test and full Practice → Qualifying → Grand Prix → Replay simulation):

```sh
cargo test --workspace
```

Build the secondary GitHub Pages WebAssembly (`wasm32-unknown-unknown`) Vello WebGPU bundle with Trunk:

```sh
trunk build --release
```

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
