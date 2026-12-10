# Storing and retrieving Frankenrace recordings on Hugging Face

Use a **private Hugging Face Storage Bucket** for the lab's working archive. Store each finished session at `recordings/<original-folder-name>/` in the bucket. Open files individually when reviewing a run, or restore that prefix to get the directory back with its relative links intact. Use a **versioned Dataset repository** for benchmark sets that need a permanent citation to a specific revision. [Storage Buckets and repository comparison](https://huggingface.co/docs/hub/storage-buckets#buckets-vs-repositories) · [Revision-pinned downloads](https://huggingface.co/docs/huggingface_hub/guides/download#from-specific-version)

## What the recorder produces

At 9:53 p.m. Eastern on December 9, 2026, the 132 run folders through the UTC folder timestamp `2026-12-10_02-53-36` contained **10,199 non-hidden files totaling 4,592,251,563 bytes (4.59 GB)**. This fixed group excludes newer runs and root-level files such as `LATEST.md`. Raw `telemetry.jsonl` accounted for 3.53 GB (77%), compared with 127 MB for `session.mp4`. Keeping the files individually addressable lets a reviewer fetch one video or summary without moving the raw telemetry. Summaries link to relative paths under `frames/` and `events/`. [Local recordings](../recordings/) · [Report generator](../scripts/lab_report.py)

The recorder creates the session directory at startup. On finish it flushes telemetry and can launch the report in a background thread. The report writes `summary.md` and then updates the shared `recordings/LATEST.md`. The local storage cap is **50 GiB**. At the cap, cleanup prunes older videos, then frame folders, then raw JSONL, then entire sessions. Archive after the capture and any requested report finish, before the next cleanup can remove artifacts. Keep deletion propagation off. Check `recordings/_pruned.log` if it exists when backfilling older sessions. [Recorder lifecycle and pruning](../crates/frankenrace-sim/src/lab_recorder.rs) · [Report writer](../scripts/lab_report.py) · [Git exclusions](../.gitignore)

## Store and retrieve one run

From the repo root, replace `YOUR_NAMESPACE` with the Hugging Face user or organization that should own the bucket. These examples use the released `hf` CLI 2.6.0 through `uv`, available on this checkout. The setup account needs permission to create the bucket. For subsequent automated uploads, issue a write token scoped to that existing bucket and give restore-only clients read access. [CLI guide](https://huggingface.co/docs/huggingface_hub/guides/cli) · [Bucket-scoped tokens](https://huggingface.co/docs/hub/security-tokens#prefill-the-new-token-form-with-a-link)

```sh
hf() { uvx --from 'huggingface_hub==2.6.0' hf "$@"; }
bucket='YOUR_NAMESPACE/frankenrace-recordings'
remote="hf://buckets/$bucket"
run='2026-12-10_02-06-31_san-diego-sd-circuit-med-bay_ford-racing-2-crown-victoria'

hf auth login
hf buckets create "$bucket" --private
```

Use a new prefix per run. For this first upload, choose a finished run and stop any capture or cleanup that could change it during the copy. Generate the checksum list outside the run directory. The following block publishes that list only after the download back to a fresh directory matches the source checksums. [Bucket sync and copy](https://huggingface.co/docs/huggingface_hub/guides/buckets#sync-directories)

```sh
(
  set -e
  check=$(mktemp -d)
  (cd "recordings/$run" && find . -type f ! -name .DS_Store -exec shasum -a 256 {} +) > "$check/SHA256SUMS"
  hf buckets sync "recordings/$run" "$remote/recordings/$run" --exclude '*.DS_Store' --dry-run
  hf buckets sync "recordings/$run" "$remote/recordings/$run" --exclude '*.DS_Store'
  mkdir "$check/restored"
  hf buckets sync "$remote/recordings/$run" "$check/restored"
  (cd "$check/restored" && shasum -a 256 -c "$check/SHA256SUMS")
  hf buckets cp "$check/SHA256SUMS" "$remote/manifests/$run.sha256"
)
```

To find verified runs, list the manifests. To read just the Markdown summary, stream it to the terminal. To browse the summary together with its images, restore the whole run into a fresh directory. Set `bucket`, `remote`, and `run` as above on the receiving machine. [Listing, file copy and directory restore](https://huggingface.co/docs/huggingface_hub/guides/buckets#download-files)

```sh
hf buckets list "$bucket/manifests"
hf buckets cp "$remote/recordings/$run/summary.md" -

(
  set -e
  restore=$(mktemp -d)
  mkdir -p "$restore/recordings/$run"
  hf buckets cp "$remote/manifests/$run.sha256" "$restore/SHA256SUMS"
  hf buckets sync "$remote/recordings/$run" "$restore/recordings/$run"
  (cd "$restore/recordings/$run" && shasum -a 256 -c "$restore/SHA256SUMS")
  echo "Verified recording: $restore/recordings/$run"
)
```

## Backfill and ongoing capture

- **Existing folders.** With the recorder idle, preview the full copy with `hf buckets sync ./recordings "$remote/recordings" --exclude '*.DS_Store' --dry-run`. Remove `--dry-run` to transfer the tree, including the relative `LATEST.md` pointer. Verify the runs and publish their individual manifests as above. To recover the entire tree to an empty directory, use `hf buckets sync "$remote/recordings" ./restored/recordings`. Per-run uploads can maintain `LATEST.md` separately after its referenced run is verified. [Directory sync](https://huggingface.co/docs/hub/storage-buckets#syncing-directories)
- **New runs.** A future uploader can queue the finalized path after the encoder closes and the requested report exits. Use one writer, or allocate a distinct prefix per recording machine if multiple writers can produce the same timestamp, track and car. Keep a stable local copy outside the pruned tree until verification succeeds. Treat a published manifest as the completion signal. Interrupted bucket batches can leave partial data, and normal sync compares size and modification time. Retry from the same stable source, then verify hashes. Give a revised run a fresh prefix so the published manifest keeps its meaning. [Recorder](../crates/frankenrace-sim/src/lab_recorder.rs) · [Bucket batch and sync implementation](https://github.com/huggingface/huggingface_hub/blob/v2.6.0/src/huggingface_hub/_buckets.py)
- **Capacity and cost.** Hugging Face lists 100 GB of private storage for a free user or organization, shared across its Hub storage. The measured cohort uses about 4.6% of that allowance if it is otherwise empty. Personal PRO includes 1 TB of private storage, and paid private overage starts at $18/TB/month. Check the intended namespace's usage before backfilling. Keeping the full archive private also avoids relying on best-effort free public storage. [Storage allowances and accounting](https://huggingface.co/docs/hub/storage-limits#storage-plans)
- **Packaging.** Loose files fit the current review workflow. A per-run archive would reduce object count for cold runs that are always retrieved whole, but fetching a frame or opening a report would require extracting it. The Hub's recommendation of fewer than 100,000 files per Git-backed repository specifically excludes Storage Buckets. [Repository limits and scope](https://huggingface.co/docs/hub/storage-limits#repository-limitations-and-recommendations)

## When a benchmark needs a permanent reference

Use a private Dataset repository for selected baselines. Upload the finished run, verify it, and record the **full Hugging Face commit SHA** after the upload finishes. This is separate from the game's build SHA in `session.json`. Large folder uploads can span multiple commits. A reader who pins the final revision can reproduce the selected files even after newer runs are added, provided the repository retains that history. [Folder uploads](https://huggingface.co/docs/huggingface_hub/guides/upload) · [Pinned and filtered downloads](https://huggingface.co/docs/huggingface_hub/guides/download)

```sh
dataset='YOUR_NAMESPACE/frankenrace-benchmarks'
hf repos create "$dataset" --repo-type dataset --private
hf upload "$dataset" "recordings/$run" "recordings/$run" --repo-type dataset --exclude '*.DS_Store'

revision='FULL_HUGGING_FACE_COMMIT_SHA'
hf download "$dataset" --repo-type dataset --revision "$revision" \
  --include "recordings/$run/*" --local-dir ./restored-benchmarks
```

## Verification performed

The CLI version, command names, options and local inventory were checked on this machine. An anonymous bucket dry run reported two files totaling 50,771 bytes under Hugging Face's public `funes-integrations/agy/1.0.0` prefix. A fresh download retrieved both files, and the archive passed its published SHA-256 check. Local checksum generation and verification also passed on the 44 files in the example Frankenrace folder. These checks cover the restore mechanics and the local manifest procedure. An authenticated upload and restore of a Frankenrace run remains untested. [Public verification fixture](https://huggingface.co/buckets/huggingface/funes-integrations/tree/agy/1.0.0) · [CLI release](https://github.com/huggingface/huggingface_hub/releases/tag/v2.6.0)
