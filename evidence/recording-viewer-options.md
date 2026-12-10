# Recording viewer options

> **Evidence legend:** `[V]` = verified directly by fetching a primary source (GitHub repo/API/releases, official docs/pricing pages, `formulae.brew.sh`, `crates.io`, or local `Cargo.toml`). `[S]` = from search result summaries/snippets.

## Recommendation

**Start with [PlotJuggler 4](https://github.com/PlotJuggler/PlotJuggler)** as the single off-the-shelf viewer, or pair shared visual+text reports (`summary.md` + `overview.png` + `storyboard.png` + `events/*.png`) with an in-app Quick Inspector for daily review.

- **Why PlotJuggler 4 stands out externally:** Widely used (6,247 GitHub stars `[V]`), fully open-source (`MPL-2.0` `[V]`), requires **no account or cloud login** `[V]`, runs natively on Apple Silicon, and already supports **CSV, MCAP, Parquet, MP4, images, time-series plots, and 2D XY plots** (track maps) out of the box `[V]`.
- **Why an integrated report + in-app Quick Inspector wins for FrankenRace:** Both the human developer and AI agent read the exact same `overview.png`, `storyboard.png`, `events/*.png`, and `summary.md` files with zero external tool setup, while an in-app frame+event scrubber lets the developer inspect runs directly inside FrankenRace.

---

## Comparison Summary

| Option | Popularity | macOS Apple Silicon CLI Install | Input Formats | Video / Frame Sync | 2D X/Y Map | License / Cost | Rust Export Effort |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **1. PlotJuggler 4** | 6,247 GitHub stars `[V]` | `brew install pixi && pixi global install -c conda-forge -c https://prefix.dev/plotjuggler plotjuggler4` `[V]` | CSV, MCAP, Parquet, MP4, images, ULog `[V]` | Native multimodal MP4/image playback; CSV+MP4 synced via reference dataset `[V][S]` | Built-in drag-and-drop XY plots `[V]` | Free, **MPL-2.0** `[V]` | **None** (reads CSV + MP4; optional `mcap` crate) |
| **2a. Foxglove** | Industry standard (archived OSS repo; commercial app) `[V]` | `brew install --cask foxglove` `[V]` | MCAP, ROS bags, ULog `[S]` | Image panel: JPEG/PNG/H.264/H.265/AV1 inside MCAP `[V]` | Plot panel Expression XY mode `[V]` | Proprietary; Free tier limits comparison mode `[V]` | **Low–Medium** (`mcap` / `foxglove` crates) |
| **2b. Lichtblick** (Foxglove fork) | 1,168 GitHub stars `[V]` | GitHub Releases `mac-universal.dmg` or `docker run` `[V][S]` | MCAP, ROS bags `[S]` | Image panel inside MCAP `[S]` | XY Plot panel `[S]` | Free, **MPL-2.0** `[V]`, no account | **Low–Medium** (`mcap` crate) |
| **3. MoTeC i2** | Motorsport gold standard | **None** — Windows-only `[S]` | Proprietary `.ld`/`.ldx`; CSV requires paid license `[S]` | Hardware/audio sync or manual `[S]` | Yes (track map) | Free (i2 Standard); CSV import ~$160–$240/30d `[S]` | **High / blocked** |
| **4. Racing Telemetry Tools** | Popular in real/sim racing | Telemetry Overlay DMG `[V][S]` | Custom CSV `[V][S]` | Video overlay renderer, not 120 Hz debugger `[V]` | Yes | $199 perpetual `[V]` | **Low**, wrong workflow |
| **5. Python (Matplotlib / Dash / Streamlit)** | Massive (`matplotlib` 23.5k stars `[V]`) | `uv run` / `pip` | CSV, JSONL, MP4 directly | Awkward interactive scrub (`[S]`), ideal for static sheets | Easy | Free, OSS `[V]` | **None** |
| **6. Custom Rust (`eframe` / Xilem Quick Inspector)** | `egui` 31.8k stars `[V]` | Native workspace binary | Direct read of session folder | Instant tick-exact JPG scrubbing | Easy | MIT / Apache-2.0 `[V]` | **None** |
