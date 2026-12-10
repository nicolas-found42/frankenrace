# Wiring Frankenrace Recordings into a Private Hugging Face Storage Bucket and Web Viewer

This engineering design builds on the storage model and CLI baseline in [huggingface-recording-storage.md](./huggingface-recording-storage.md) to implement the shared library and web viewer described in [recording-bucket-concept.md](./recording-bucket-concept.md), assuming an active **Hugging Face PRO** account baseline. All Rust/Python symbols and file behaviors below were inspected directly in the repository and `huggingface_hub==2.6.0`.

> **Measurement, PRO capacity & filename notes from inspecting the workspace:**
> - [scripts/lab_report.py](../scripts/lab_report.py) writes **`storyboard.png`** and **`overview.png`** (not `storyboard.jpg` as phrased informally in [recording-bucket-concept.md](./recording-bucket-concept.md)).
> - As of December 10, 2026, the **235 run subdirectories** under [recordings/](../recordings/) contain **20,586 non-hidden files totaling 9,411,118,509 bytes (9.41 GB)** (excluding root-level [LATEST.md](../recordings/LATEST.md) at 703 bytes; **20,587 files / 9,411,119,212 bytes** including `LATEST.md`), of which `telemetry.jsonl` accounts for **7.31 GB (77.7%)** and `session.mp4` accounts for **256.1 MB (2.7%)**.
> - **PRO storage allowance & overage:** With **Hugging Face PRO**, private storage includes **1 TB** across Hub repositories and buckets ([Storage limits](https://huggingface.co/docs/hub/storage-limits#storage-plans)), so the current 9.41 GB cohort uses **~0.94% (< 1%)** of the included private allowance. Above 1 TB, pay-as-you-go private storage overage is billed in **1 TB increments at $18/TB/month** base rate ([Billing](https://huggingface.co/docs/hub/billing#pay-as-you-go-private-storage) · [Storage limits](https://huggingface.co/docs/hub/storage-limits#private-storage-pay-as-you-go)).

---

## 1. Recording Lifecycle & Exact Wiring Seams

### Current execution paths

Frankenrace has two production capture entry points and one internal sim helper, all writing to `recordings/<YYYY-MM-DD_HH-MM-SS_map_car>/`:

1. **Interactive Desktop App** ([crates/frankenrace-ui/src/state.rs](../crates/frankenrace-ui/src/state.rs), [crates/frankenrace-app/src/lib.rs](../crates/frankenrace-app/src/lib.rs), [crates/frankenrace-ui/src/lab_panel.rs](../crates/frankenrace-ui/src/lab_panel.rs)):
   - `AppState::start_lab_recording` calls `WeekendSim::start_lab_recording` → `LabRecorder::start(self, &self.lab, None)`, then starts `LabVideoEncoder::start(&dir, &dir.join("frames"))` and attaches it to `shared_stage_3d()`.
   - `AppState::stop_lab_recording(spawn_report)` detaches `bridge.capture_encoder`, calls `LabVideoEncoder::finish()` **synchronously** (closing `tx` and joining `frankenrace-lab-video`, which closes `ffmpeg` stdin and calls `child.wait()`), then calls `WeekendSim::stop_lab_recording(spawn_report)` → `LabRecorder::finish(metrics, spawn_report)`, and finally refreshes `QuickInspectorState::load_session(&dir)`.
   - Triggered by `[1] Rec` / `KeyCommand::LabRecToggle`, or automatically with `spawn_report=true` when switching from `PitTab::Lab` to `PitTab::Race` in `AppState::switch_tab`.
2. **Headless Scenario Runner** ([crates/frankenrace-render3d/examples/lab_run.rs](../crates/frankenrace-render3d/examples/lab_run.rs)):
   - Calls `LabRecorder::start(&sim, &sim.lab, cli.out_root.as_deref())`, `LabVideoEncoder::start(&session_dir, &frames_dir)`, steps 120 Hz physics with 30 fps `capture_one_frame` (`send_blocking`), then calls `encoder.finish()`, `sim.stop_lab_recording(false)?`, and synchronously `run_lab_report(&finalized_dir)` (unless `--no-report`).
3. **Internal Mode Guard** ([crates/frankenrace-sim/src/weekend.rs](../crates/frankenrace-sim/src/weekend.rs)):
   - `WeekendSim::enter_race_mode` calls `stop_lab_recording(false)`.

### Ordering hazards & pruning gaps

| Gap | Current Behavior | Impact on Bucket Wiring | Required Fix |
|---|---|---|---|
| **Detached report thread has no completion signal** | [`LabRecorder::finish`](../crates/frankenrace-sim/src/lab_recorder.rs) spawns `uv run scripts/lab_report.py <dir>` on a detached thread (`frankenrace-lab-report`). `pending_report_status` only stores errors (`Option<String>`), not success. | An uploader watching `recordings/` cannot distinguish a finished session awaiting report generation from a session with `--no-report` or a crashed `lab_report.py`. | Have [`scripts/lab_report.py`](../scripts/lab_report.py) atomically write `.report_done.json` on exit, and have `LabRecorder::finish` write `.session_closed.json` before spawning the report (recording `report_expected: bool`). |
| **App exit can cut off recording/report/upload** | [`FrankenraceApp::window_event`](../crates/frankenrace-app/src/lib.rs) delegates `WindowEvent::CloseRequested` without calling `stop_lab_recording` or waiting on report/upload threads. | Closing the window mid-recording or mid-report can leave truncated JSONL/MP4 or skip upload. | Intercept `WindowEvent::CloseRequested` to finalize active recording (with `spawn_report=false` or bounded join) and enqueue the run before exit. |
| **50 GiB pruning can delete un-uploaded runs** | [`enforce_storage_cap`](../crates/frankenrace-sim/src/lab_recorder.rs) runs at **both** `LabRecorder::start` and `LabRecorder::finish` against `RECORDINGS_CAP_BYTES` (50 GiB), excluding only `active_dir`, deleting chronologically oldest `session.mp4` → `frames/` → `telemetry.jsonl` → whole directory, and logging to `recordings/_pruned.log`. | If local storage approaches 50 GiB while offline or while uploads are queued, `enforce_storage_cap` can strip `session.mp4`, `frames/`, or `telemetry.jsonl` before upload completes. | Keep an explicit `.uploaded.json` marker inside each verified run directory. Teach `enforce_storage_cap` to prefer pruning runs that already have `.uploaded.json` first (falling back to un-uploaded oldest runs only if uploaded runs alone cannot bring usage under a hard ceiling, logging `unverified_prune` in `_pruned.log`). |
| **MP4 `moov` atom at file tail** | [`spawn_ffmpeg`](../crates/frankenrace-render3d/src/lab_capture.rs) encodes H.264 without `-movflags +faststart`. Inspecting [`session.mp4`](../recordings/2026-12-10_04-09-56_proving-ground-flat-pad_gran-turismo-4-gt4-ford0006/session.mp4) confirms `moov` sits at offset `1,780,048` after `mdat` (`40..1,780,048`). | Browsers streaming MP4 via HTTP `Range` requests must issue extra tail-seek requests before playback begins. | Add `"-movflags", "+faststart"` to `spawn_ffmpeg` args in [`lab_capture.rs`](../crates/frankenrace-render3d/src/lab_capture.rs) (and optionally remux on backfill with `ffmpeg -c copy -movflags +faststart`). |
| **UI status visibility** | [`capture_and_clock_card`](../crates/frankenrace-ui/src/lab_panel.rs) only surfaces `lab_status_msg` and `last_report_error`. | Users have no feedback on whether a run is queued, uploading, or uploaded. | Add an optional upload state field (`UploadStatus` per `last_session_dir`) polled alongside `poll_lab_report_status()`. |

Note: [`.gitignore`](../.gitignore) already excludes `recordings/`, so local state files (`.session_closed.json`, `.report_done.json`, `.uploaded.json`, `_pruned.log`, `.upload_queue/`) stay out of Git.

---

## 2. Uploader Wiring Design

### Why `HfApi.batch_bucket_files` per run beats whole-root `hf buckets sync`

Inspecting `huggingface_hub==2.6.0` ([`hf_api.py`](https://github.com/huggingface/huggingface_hub/blob/v2.6.0/src/huggingface_hub/hf_api.py) and [`_buckets.py`](https://github.com/huggingface/huggingface_hub/blob/v2.6.0/src/huggingface_hub/_buckets.py)) shows:
- [`sync_bucket`](https://huggingface.co/docs/huggingface_hub/package_reference/hf_api) (`hf buckets sync`, implemented in `_buckets.py` via `sync_bucket_internal`) walks the local directory, paginates `api.list_bucket_tree(bucket_id, prefix, recursive=True)`, compares sizes and a 1-second mtime window (`_SYNC_TIME_WINDOW_MS = 1000`), and calls `api.batch_bucket_files(...)`. Running `sync_bucket` on `./recordings` scans all **20,586** run files (20,587 including `LATEST.md`) and the full remote tree every time.
- [`batch_bucket_files`](https://huggingface.co/docs/huggingface_hub/guides/buckets#upload-with-python) (defined in `huggingface_hub/hf_api.py`) accepts `(local_path, remote_path)` and `(bytes, remote_path)` pairs directly, chunks uploads using `hf_api.py`'s **`_BUCKET_BATCH_ADD_CHUNK_SIZE = 1000`**, deduplicates chunks via `hf_xet` (`session.new_upload_commit`), and commits metadata via `POST /api/buckets/{bucket_id}/batch` (NDJSON).
- **Important atomicity caveat verified in `hf_api.py`:** `batch_bucket_files` is explicitly **non-transactional**—partial failures raise `BucketBatchError` with failed paths on `error.failures` while already-committed files remain in the bucket.

### Recommended uploader architecture (`scripts/lab_upload.py`)

Implement a standalone PEP 723 `uv` script (`scripts/lab_upload.py`, matching [scripts/lab_report.py](../scripts/lab_report.py)) requiring `huggingface_hub>=2.6.0`:

1. **Two-phase commit per run (prevents partial runs appearing in viewer):**
   - **Phase A (Artifacts):** Collect all files under `recordings/<run-id>/` (excluding hidden/state files `.*` and `.DS_Store`), compute SHA-256 checksums locally, and call `api.batch_bucket_files(bucket_id, add=artifact_pairs)` (typically 40–150 files per run, so 1 batch call). On `BucketBatchError`, retry only `error.failures` with exponential backoff.
   - **Phase B (Completion markers — uploaded ONLY after Phase A succeeds):** In a second `batch_bucket_files` call, upload two small in-memory `bytes` payloads:
     1. `manifests/<run-id>.sha256` — exact checksum list for restore verification.
     2. `indexes/runs/<run-id>.json` — lightweight per-run index shard (Section 3).
   - **Phase C (Local state):** Atomically write `recordings/<run-id>/.uploaded.json` (`bucket_id`, `run_id`, `uploaded_at_utc`, `file_count`, `total_bytes`, `manifest_sha256`).
2. **Async queue & retry semantics:**
   - **Trigger modes:**
     - `--watch` / daemon or `--enqueue <session_dir>`: writes a job JSON to `recordings/.upload_queue/<run-id>.json`; a single background worker drains the queue sequentially (avoiding concurrent Xet session contention) with exponential backoff (e.g., 5s, 15s, 60s, 300s) for offline/laptop resilience.
     - Direct one-shot: `uv run scripts/lab_upload.py recordings/<run-id>` (used by `lab_run --upload` or post-report hook in `lab_report.py --upload`).
   - **Backfill mode (`--backfill`):** Scans `recordings/*` skipping directories lacking `.session_closed.json` unless `--include-legacy` is passed (for the 235 existing runs created before marker files existed). Reads `recordings/_pruned.log` once so any run missing `session.mp4`, `frames/`, or `telemetry.jsonl` due to prior pruning is flagged `"pruned_tiers": [...]` in `indexes/runs/<run-id>.json` instead of failing validation.
   - **No deletion propagation:** Never pass `delete=True` to `sync_bucket` or `delete=` to `batch_bucket_files` during normal uploads—local `enforce_storage_cap` pruning must never delete remote bucket objects.

### Token scoping & multi-machine collision safety

- **Fine-grained tokens** ([User access tokens](https://huggingface.co/docs/hub/security-tokens#prefill-the-new-token-form-with-a-link)):
  - Uploader machines receive a fine-grained token scoped strictly to `repos=bucket:<owner>/<bucket>` with `repoPermissions=repo.write` (which implies `repo.content.read` and `repo.access.read`). Read-only viewers/clients receive `repoPermissions=repo.content.read` + `repo.access.read`.
  - Provide a prefilled token link helper in setup docs (`https://huggingface.co/settings/tokens/new?tokenType=fineGrained&displayName=frankenrace-uploader&repos=bucket:<owner>/<bucket>&repoPermissions=repo.write`).
  - Read credentials from `HF_TOKEN` or the `huggingface_hub` token cache (`hf auth login`); never write tokens into `session.json` or repo files. If using an Organization on a Team/Enterprise plan with token approval enabled, newly minted fine-grained tokens start in `Pending` state (`403`) until approved by an org admin.
- **Multi-machine prefix collisions:** [`utc_timestamp_folder`](../crates/frankenrace-sim/src/lab_recorder.rs) uses 1-second UTC resolution plus local-only deduplication (`_1`, `_2`). Two machines starting the same car/track in the same UTC second would produce identical folder names and overwrite each other in a shared bucket.
  - **Fix:** Append a short deterministic machine/random tag (`_<4-hex-host-or-rand>`) to new `LabRecorder::start` folder names (e.g. `2026-12-10_04-09-56_proving-ground-flat-pad_gt4-ford0006_a3f9`), keeping existing legacy folder names intact during backfill.

---

## 3. Bucket Layout & Scalable Run Index

### Bucket object layout

Keep every run self-contained under `recordings/<run-id>/` while isolating mutable index/manifest metadata outside the run prefix:

```text
hf://buckets/<owner>/frankenrace-recordings/
├── indexes/
│   ├── catalog.json                  # Optional compacted snapshot (single-writer / Space-built)
│   └── runs/
│       └── <run-id>.json             # Immutable per-run metadata shard (~1.5 KB, uploaded last)
├── manifests/
│   └── <run-id>.sha256               # Per-run SHA-256 verification manifest
└── recordings/
    └── <run-id>/                     # Exact mirror of local LabRecorder folder
        ├── session.json              # Car, route, scenario, git_sha, setup, OS/arch
        ├── channels.json
        ├── metrics.json              # Optional (present when scenario_runner active)
        ├── events.jsonl
        ├── inputs.jsonl
        ├── timing.jsonl
        ├── telemetry.csv             # 20 Hz lightweight CSV
        ├── telemetry.jsonl           # 120 Hz + substeps (avg ~31 MB; fetched only on demand)
        ├── session.mp4               # 30 fps 1280px H.264
        ├── summary.md                # Relative links: frames/..., events/..., overview.png, storyboard.png, session.mp4
        ├── overview.png
        ├── storyboard.png
        ├── frames/                   # f*.jpg (5 fps) + m*.jpg (marker frames)
        └── events/                   # ev_XXX_<kind>.png
```

Why this layout works cleanly:
1. **Relative links stay intact:** [`scripts/lab_report.py`](../scripts/lab_report.py) emits relative Markdown links (`frames/f0000144.jpg`, `events/ev_000_tire_saturation.png`, `overview.png`, `storyboard.png`, `session.mp4`). Restoring `recordings/<run-id>/` with `hf buckets sync` produces a 100% self-contained local folder whose links work offline.
2. **Zero write-race conditions across machines:** Because [Storage Buckets](https://huggingface.co/docs/hub/storage-buckets) are mutable without conditional compare-and-swap (ETag `If-Match`) in `huggingface_hub`'s `batch_bucket_files`, having multiple machines read-modify-write a single `index.json` would drop concurrent runs. Writing one shard per run at `indexes/runs/<run-id>.json` makes every upload completely independent and idempotent.
3. **Optional compaction without writer coupling:** Once runs reach thousands of shards, the viewer (or a periodic job) can maintain `indexes/catalog.json` as an optimization, merging `catalog.json` with any `indexes/runs/<run-id>.json` keys discovered via `list_bucket_tree(bucket_id, prefix="indexes/runs/")` or the bucket SSE live-follow stream (`GET /api/buckets/{bucket_id}/events`).
4. **Stable viewer URLs decoupled from transport:** `<run-id>` equals the folder name (`2026-12-10_04-09-56_proving-ground-flat-pad_gran-turismo-4-gt4-ford0006`). Viewer routes like `/runs/<run-id>` resolve `recordings/<run-id>/` regardless of whether the run arrived via `lab_upload.py`, manual `hf buckets sync`, or S3 tooling.

### Per-run index shard schema (`indexes/runs/<run-id>.json`)

Built directly from `session.json`, `metrics.json`, `events.jsonl`, `summary.md` / `telemetry.csv` peaks, and directory stats (so listing/filtering never opens `telemetry.jsonl`):

```json
{
  "schema_version": 1,
  "run_id": "2026-12-10_04-09-56_proving-ground-flat-pad_gran-turismo-4-gt4-ford0006",
  "created_at_utc": "2026-12-10T04:09:56Z",
  "route_id": "proving-ground/flat_pad",
  "car_id": "gran-turismo-4/gt4_ford0006",
  "car_name": "Ford GT '05",
  "scenario_id": "cal_launch_402m",
  "spot_id": null,
  "mode": "Lab",
  "git_sha": "97dc051",
  "git_dirty": true,
  "os": "macos",
  "arch": "aarch64",
  "duration_s": 12.625,
  "peak_speed_kmh": 215.95,
  "quarter_mile_s": 12.408,
  "time_0_100_s": 5.0,
  "max_residual_n": 1.82e-12,
  "event_count": 5,
  "event_kinds": {"tire_saturation": 3, "wheelspin": 2},
  "artifacts": {
    "summary_md": true,
    "overview_png": true,
    "storyboard_png": true,
    "session_mp4": true,
    "telemetry_csv": true,
    "telemetry_jsonl": true,
    "frames_count": 64,
    "events_plot_count": 5,
    "total_bytes": 30450000
  },
  "pruned_tiers": [],
  "uploaded_at_utc": "2026-12-10T04:10:14Z"
}
```

---

## 4. Private Web Viewer Architecture

### Hosted Space design (HF PRO baseline) & local companion

With **Hugging Face PRO** ([HF PRO subscription](https://huggingface.co/docs/hub/pro)), Docker Spaces, `Protected` visibility, and Spaces Dev Mode are directly available out of the box, making a **Docker Space (FastAPI + SPA)** the primary hosted viewer architecture:

| Option | Auth & Secret Safety | Private Bucket Access | Hardware & Operational Profile (PRO) | Verdict |
|---|---|---|---|---|
| **Private Docker Space (FastAPI + SPA)** | Private visibility returns `404` to non-collaborators; backend reads `HF_TOKEN` from Space Secrets or mounts bucket `:ro` ([Spaces Overview](https://huggingface.co/docs/hub/spaces-overview#space-visibility)). | Full server-side `HfApi` / `HfFileSystem` / Range-proxy / POSIX access. | Included `cpu-basic` (2 vCPU, 16 GB RAM, 50 GB ephemeral disk, $0/hr; sleeps after **48h** idle, auto-wakes on visit) or `cpu-upgrade` (8 vCPU, 32 GB RAM, $0.03/hr via PRO monthly compute credits, configurable `set_space_sleep_time` / always-on) ([GPU/CPU Spaces](https://huggingface.co/docs/hub/spaces-gpus#set-a-custom-sleep-time)). | **Recommended** primary hosted viewer |
| **Protected Docker Space + HF OAuth** | `Protected` visibility (included in PRO) hides Space source code while serving `https://<space-subdomain>.hf.space`; gate app access with `hf_oauth: true` + `hf_oauth_authorized_org` + `SPACE_SIGNING_SECRET` cookies ([Spaces OAuth](https://huggingface.co/docs/hub/spaces-oauth)). | Backend uses Space `HF_TOKEN` secret (or `:ro` volume) after verifying org membership. | Same `cpu-basic` / `cpu-upgrade` hardware and sleep controls as above. | **Best** for org-wide sharing without adding per-user repo collaborators |
| **Localhost FastAPI (`scripts/lab_viewer.py`)** | Local machine's `HF_TOKEN` / `hf auth login` cache (`127.0.0.1` only). | Identical FastAPI backend reading bucket via `HfApi` or `--local-dir recordings/`. | Local workstation; instant startup, works offline against local runs. | **Recommended** local dev & offline companion |
| **Static HTML Space** | `window.huggingface.variables` is client-visible; cannot hold a private `HF_TOKEN` secret. | Browser cannot attach `Authorization: Bearer` to `<video>`/`<img>` tags cleanly. | Free ([Spaces Overview](https://huggingface.co/docs/hub/spaces-overview)). | **Rejected** for private buckets |

> **PRO operational notes for Spaces:**
> - **OAuth scopes vs Space Secret:** [Spaces OAuth](https://huggingface.co/docs/hub/spaces-oauth) documents `openid`, `profile`, `read-memberships`, `read-repos`, etc., without a bucket-specific OAuth scope. Even when enabling `hf_oauth` on a `Protected` Space to gate viewer logins, the backend should read the private bucket using its own fine-grained read-only `HF_TOKEN` Space Secret (or a mounted `:ro` volume).
> - **Sleep & wake behavior:** On `cpu-basic` ($0/hr), the Space sleeps after **48 hours** of inactivity and wakes automatically on the next browser hit (brief cold-start delay). If you want zero cold-start or a custom idle timeout (`HfApi.set_space_sleep_time`), select `cpu-upgrade` ($0.03/hr, covered by PRO monthly compute credits).
> - **Fast iteration with Dev Mode:** PRO enables [Spaces Dev Mode](https://huggingface.co/docs/hub/spaces-dev-mode) (`hf spaces ssh`), allowing live edits inside `/app` (owned by uid `1000` on a Debian-based Docker image) without rebuilding the container on every tweak.

### Backend data access: `HfApi` + Live-Follow vs `:ro` Volume Mount

1. **Portable API mode (default — identical on Docker Space and `scripts/lab_viewer.py`):**
   - Index discovery lists `indexes/runs/` via `list_bucket_tree(bucket_id, prefix="indexes/runs/")`, downloads unseen shards with `download_bucket_files(...)` into an in-memory/SQLite cache, and subscribes to `GET https://huggingface.co/api/buckets/{bucket_id}/events` (`Accept: text/event-stream`, or `HfFileSystem(live_follow=True)`) to ingest new runs within seconds—handling the 20-minute `reconnect` and 15-minute `reset` replay window documented in [Storage Buckets Live Follow](https://huggingface.co/docs/hub/storage-buckets#live-follow).
2. **Space Volume Mount option (`hf spaces volumes set` / `HfApi.set_space_volumes`):**
   - [`HfApi.set_space_volumes`](https://huggingface.co/docs/hub/spaces-storage) (verified in `huggingface_hub==2.6.0` [`hf_api.py`](https://github.com/huggingface/huggingface_hub/blob/v2.6.0/src/huggingface_hub/hf_api.py) and `hf spaces volumes set <space> -v hf://buckets/<owner>/<bucket>:/data:ro`) mounts the private bucket read-only as POSIX files inside the Docker Space container (not available during `Dockerfile` build time, and unavailable on Static Spaces).
   - Reading `/data/recordings/<run-id>/...` lets FastAPI serve `session.mp4`, images, and `indexes/runs/*.json` with `FileResponse` native byte-range support and zero HTTP proxy overhead.
   - *Unverified runtime behavior:* Volume mount cache/refresh latency when an external machine uploads a new `indexes/runs/<run-id>.json` while the Space container is running was not tested live; keep `HfApi` + SSE live-follow as the default adapter and support `--data-root /data` as a drop-in switch once tested.

### On-demand artifact loading & `<video>` Range streaming

- **Run list page (`/`):** Queries cached `indexes/runs/*.json` metadata only (filterable by `car_id`, `route_id`, `scenario_id`, `event_kinds`, date, peak speed, residual). Zero `recordings/` artifacts fetched.
- **Run detail page (`/runs/<run-id>`):**
  - Fetches `summary.md`, `events.jsonl`, `session.json`, `metrics.json`, and displays `overview.png` + `storyboard.png` immediately (~700 KB total).
  - Rewrites relative links inside rendered `summary.md` (`frames/...`, `events/...`, `overview.png`, `storyboard.png`, `session.mp4`) to `/api/runs/<run-id>/files/<relpath>`.
  - Loads `events/*.png` and `frames/*.jpg` only when clicked or expanded in the event timeline.
  - Offers `telemetry.csv` (~50–100 KB) for quick in-browser inspection/charting, while `telemetry.jsonl` (~13–30+ MB) is strictly download-on-click.
  - **Whole-run restore:** Displays a copyable CLI command (`hf buckets sync hf://buckets/<owner>/<bucket>/recordings/<run-id> ./recordings/<run-id>`) plus a `Download .tar` endpoint (`GET /api/runs/<run-id>/archive.tar`) that streams files sequentially without buffering `telemetry.jsonl` in memory.
- **MP4 `<video>` streaming & HTTP Range behavior:**
  - *Verified on public bucket:* Issuing `GET https://huggingface.co/buckets/huggingface/funes-integrations/resolve/agy/1.0.0/agy.tar.gz` with `Range: bytes=0-1023` returned `302` → `https://us.aws.cdn.hf.co/xet-bridge-us/...`, which responded `206 Partial Content`, `accept-ranges: bytes`, `content-range: bytes 0-1023/50694`, and `access-control-allow-origin: *`.
  - *Unverified on private bucket:* Whether `/buckets/<owner>/<bucket>/resolve/<path>` for a **private** bucket redirects to a signed CDN URL playable directly by browser `<video>` without `Authorization` headers (or CORS blocks on redirects) was **not** tested live without a private bucket token.
  - **Guaranteed-working design:** Stream `/api/runs/<run-id>/files/{path:path}` through the Space/local FastAPI backend, forwarding the client's `Range` header to `GET https://huggingface.co/buckets/{bucket_id}/resolve/{path}` with `Authorization: Bearer {HF_TOKEN}` (matching [`HfFileSystemStreamFile._open_connection`](https://github.com/huggingface/huggingface_hub/blob/v2.6.0/src/huggingface_hub/hf_file_system.py)) and returning `206 Partial Content`, `Content-Range`, `Accept-Ranges: bytes`, and `Content-Type` (`video/mp4`, `image/png`, `image/jpeg`). Combined with `-movflags +faststart`, browser scrubbing works without downloading the full MP4 first.

---

## 5. Concrete Phased Implementation Blueprint

### Phase 1 — Recording lifecycle hardening & faststart MP4 (Rust + `lab_report.py`)
1. **[`crates/frankenrace-render3d/src/lab_capture.rs`](../crates/frankenrace-render3d/src/lab_capture.rs):**
   - Add `"-movflags", "+faststart"` to `spawn_ffmpeg` so `moov` precedes `mdat`.
2. **[`crates/frankenrace-sim/src/lab_recorder.rs`](../crates/frankenrace-sim/src/lab_recorder.rs):**
   - Add a 4-hex random/host disambiguator to `LabRecorder::start` session folder names so multi-machine uploads never collide on 1-second UTC timestamps.
   - Write `.session_closed.json` inside `LabRecorder::finish` (with `report_expected: spawn_report`) after `metrics.json` flushes.
   - Update `enforce_storage_cap` to prioritize pruning sessions that contain `.uploaded.json` before touching un-uploaded sessions (logging `unverified_` prefix in `_pruned.log` only if uploaded runs aren't enough to meet `max_bytes`).
3. **[`scripts/lab_report.py`](../scripts/lab_report.py):**
   - Write `.report_done.json` atomically at the end of `main()` (temp file + `os.replace`) so uploaders know `summary.md`, `overview.png`, `storyboard.png`, and `events/*.png` are finalized.
   - Add optional `--upload` flag (or post-report hook) that invokes `scripts/lab_upload.py --enqueue <session_dir>` when `FRANKENRACE_HF_BUCKET` is configured.
4. **[`crates/frankenrace-app/src/lib.rs`](../crates/frankenrace-app/src/lib.rs) & [`crates/frankenrace-ui/src/state.rs`](../crates/frankenrace-ui/src/state.rs):**
   - Ensure `WindowEvent::CloseRequested` finalizes an active `lab_recorder` + `capture_encoder` cleanly before exit.
   - Add optional `"Upload Latest"` button / upload status indicator in [`crates/frankenrace-ui/src/lab_panel.rs`](../crates/frankenrace-ui/src/lab_panel.rs) reading `.uploaded.json`.

### Phase 2 — Uploader, index shard builder, and safe backfill (`scripts/lab_upload.py`)
1. Create `scripts/lab_upload.py` (PEP 723 `uv` script, `huggingface_hub>=2.6.0`):
   - CLI subcommands/flags:
     - `upload <session_dir> --bucket <owner/bucket>` (one-shot upload)
     - `--enqueue <session_dir>` / `--drain` / `--watch` (single-worker background queue in `recordings/.upload_queue/` with exponential backoff)
     - `--backfill <recordings_root>` (uploads completed legacy runs lacking `.uploaded.json`, cross-referencing `_pruned.log` to populate `pruned_tiers`)
     - `--dry-run` (prints planned files, shard JSON, and byte counts without calling `batch_bucket_files`)
   - Enforces Phase A (`recordings/<run-id>/...`) → Phase B (`manifests/<run-id>.sha256` + `indexes/runs/<run-id>.json`) → Phase C (local `.uploaded.json`).
2. Add `--upload` CLI flag to [`crates/frankenrace-render3d/examples/lab_run.rs`](../crates/frankenrace-render3d/examples/lab_run.rs) to run `scripts/lab_upload.py` right after `run_lab_report(&finalized_dir)`.

### Phase 3 — Private Web Viewer (`viewer/`)
1. Create `viewer/` (FastAPI + lightweight vanilla HTML/JS + Markdown/SVG/video frontend):
   - `viewer/app.py`:
     - Config via `FRANKENRACE_HF_BUCKET`, `HF_TOKEN` (optional when `--local-dir` or `--data-root /data` volume mount is used), `FRANKENRACE_VIEWER_CACHE_DIR`.
     - Endpoints:
       - `GET /api/runs` (filterable by `car_id`, `route_id`, `scenario_id`, `event_kind`, `q`)
       - `GET /api/runs/{run_id}` (shard + `session.json` + `metrics.json` + `events.jsonl` + rewritten `summary.md`)
       - `GET /api/runs/{run_id}/files/{path:path}` (streaming proxy with HTTP `Range`/`206` passthrough for `session.mp4` and on-demand images/CSVs/JSONL)
       - `GET /api/runs/{run_id}/archive.tar` (streaming tar download for local restore)
     - Background index sync using `list_bucket_tree(..., prefix="indexes/runs/")` + `/api/buckets/{bucket_id}/events` SSE live-follow.
   - `viewer/Dockerfile` & `viewer/README.md` (`sdk: docker`, `app_port: 7860`; `hf_oauth: true` optional if using Protected visibility instead of Private visibility).
2. Add `scripts/lab_viewer.py` thin wrapper (or `uv run viewer/app.py --local-dir recordings/`) as a fast local dev and offline companion to browse local or bucket runs on `http://127.0.0.1:7860` with the same UI.

### Phase 4 — Verification gates before rollout
1. Run `cargo test` for `frankenrace-sim` (`storage_cap_prunes_oldest_tiers_in_order_and_preserves_active_session` updated/extended to test `.uploaded.json` preservation) and `frankenrace-app` (`lab_recording_e2e_captures_mp4_jpgs_telemetry_and_report`).
2. Inspect generated `session.mp4` atom order to confirm `moov` precedes `mdat`.
3. Run `uv run scripts/lab_upload.py --dry-run` on a sample recording, then authenticated upload of 1 run to the private bucket, verifying `indexes/runs/<run-id>.json`, `manifests/<run-id>.sha256`, and `hf buckets sync` restore SHA-256 verification.
4. Test `GET /api/runs/<run-id>/files/session.mp4` with `Range: bytes=0-65535` against the private bucket in `lab_viewer.py` and in a Private Space (`206 Partial Content`, browser scrubbing works without full download).
