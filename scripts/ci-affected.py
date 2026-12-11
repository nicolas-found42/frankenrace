#!/usr/bin/env python3
"""Plan CI from tracked changes between a merge base and the current checkout."""

import argparse
import difflib
import json
import os
import subprocess
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]
# The workspace predates its rustfmt gate. Full runs without a PR baseline
# enforce formatting on lines changed since this revision.
FORMAT_BASELINE = "06823bb66e2b96fd461c76cbc77eb536859fb94b"
SHARED_CRATES = {"frankenrace-runtimes", "frankenrace-sim"}
ROOT_DOCS = {"README.md", "index.html"}
DOC_FILE_TYPES = {
    "manual": {".html", ".md", ".txt"},
    "media": {".avif", ".gif", ".jpeg", ".jpg", ".png", ".webp"},
    "specs": {".md"},
    "styles": {".css", ".otf", ".ttf", ".txt", ".woff", ".woff2"},
}
CARGO_TASKS = {
    "typecheck": ["check", "--all-targets"],
    "lint": ["clippy", "--all-targets"],
    "build": ["build", "--release"],
    "test": ["nextest", "run", "--release", "--no-fail-fast"],
}


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, stderr=subprocess.PIPE)


def merge_base(base):
    bases = git("merge-base", "--all", base, "HEAD").decode().splitlines()
    if len(bases) != 1:
        raise ValueError("expected a unique merge base")
    return bases[0]


def changed_paths(base):
    # Treat renames as a removal plus an addition so both owners are selected.
    diff = git("diff", "--name-only", "-z", "--no-renames", base, "HEAD", "--")
    return [os.fsdecode(path) for path in diff.split(b"\0") if path]


def is_docs(path):
    extensions = DOC_FILE_TYPES.get(path.parts[0], ())
    return path.as_posix() in ROOT_DOCS or path.suffix in extensions


def source_owner(path):
    # Manifests, new layouts and non-source inputs need a full run. In
    # particular the languages directory is built by the common runtimes crate.
    parts = path.parts
    if (
        len(parts) >= 4
        and parts[0] == "crates"
        and parts[2] in {"src", "examples", "tests", "benches"}
        and path.suffix in {".rs", ".wgsl"}
    ):
        return Path(*parts[:2])


def workspace_graph():
    data = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
            cwd=ROOT,
        )
    )
    members = set(data["workspace_members"])
    packages = [pkg for pkg in data["packages"] if pkg["id"] in members]
    names = {Path(pkg["manifest_path"]).parent: pkg["name"] for pkg in packages}
    owners = {folder.relative_to(ROOT): name for folder, name in names.items()}
    # Include normal, dev, build, optional and target-specific dependencies.
    dependents = {name: set() for name in names.values()}
    for package in packages:
        for dep in package["dependencies"]:
            if dep.get("path"):
                dependents[names[Path(dep["path"])]].add(package["name"])
    return owners, dependents


def plan(base, full):
    if full:
        return "full", [], "full-suite event or explicit request"
    try:
        paths = [PurePosixPath(path) for path in changed_paths(merge_base(base))]
        sources = [path for path in paths if not is_docs(path)]
        if not sources:
            return "docs", [], "no native or shared inputs changed"

        folders = set()
        for path in sources:
            owner = source_owner(path)
            if owner is None or owner.name in SHARED_CRATES:
                return "full", [], f"shared or unclassified input {path}"
            folders.add(owner)

        owners, dependents = workspace_graph()
        packages = {owners[folder] for folder in folders}
        pending = list(packages)
        while pending:
            for dependent in dependents[pending.pop()] - packages:
                packages.add(dependent)
                pending.append(dependent)
        return "affected", sorted(packages), "changed packages and reverse dependencies"
    except (OSError, subprocess.CalledProcessError, ValueError, KeyError) as error:
        return "full", [], f"could not establish scope ({error})"


def changed_lines(before, after):
    for tag, _, _, start, end in difflib.SequenceMatcher(
        None, before, after, autojunk=False
    ).get_opcodes():
        if tag != "equal":
            # Keep an anchor for a pure deletion, such as a required blank line.
            yield range(start, max(end, start + 1))


def check_format(base):
    passed = True
    for path in changed_paths(base):
        source = ROOT / path
        if source.suffix != ".rs" or not source.is_file():
            continue
        content = source.read_text()
        result = subprocess.check_output(
            ["rustfmt", "--edition", "2024", "--config", "skip_children=true"],
            input=content,
            text=True,
            cwd=source.parent,
        )
        if content == result:
            continue

        try:
            before = git("show", f"{base}:{path}").decode()
        except subprocess.CalledProcessError:
            # A new file has no baseline; enforce formatting throughout it.
            before = ""
        touched = set()
        for lines in changed_lines(before.splitlines(), content.splitlines()):
            touched.update(lines)
        needs_format = sorted(
            line + 1
            for lines in changed_lines(result.splitlines(), content.splitlines())
            for line in lines
            if line in touched
        )
        if needs_format:
            print(f"{path}:{needs_format[0]}: rustfmt changes edited lines")
            passed = False
        elif not content.endswith("\n"):
            print(f"{path}: rustfmt requires a trailing newline")
            passed = False
    return int(not passed)


def run_cargo(task, packages):
    selection = [arg for name in packages for arg in ("-p", name)]
    if not selection:
        selection = ["--workspace"]
    commands = [CARGO_TASKS[task]]
    if task == "test":
        commands += [
            ["test", "--release", "--examples"],
            ["test", "--release", "--doc"],
        ]
    for command in commands:
        args = ["cargo", *command, "--locked", *selection]
        if task == "lint":
            args += ["--", "-D", "warnings"]
        subprocess.run(args, cwd=ROOT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--base", default="origin/main", help="base ref or commit for committed changes"
    )
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--github-output", type=Path)
    parser.add_argument("--run", choices=["format", *CARGO_TASKS, "all"])
    # CI's native runner consumes the plan from the Ubuntu detection job.
    parser.add_argument(
        "--packages", nargs="+", help="run Cargo on an explicit CI package selection"
    )
    args = parser.parse_args()
    if args.packages and (args.full or args.run in {None, "format", "all"}):
        parser.error("--packages requires a single Cargo task")
    if args.packages:
        run_cargo(args.run, args.packages)
        return 0

    mode, packages, reason = plan(args.base, args.full)
    print(
        f"{mode}: {', '.join(packages) or ('workspace' if mode == 'full' else 'docs')} ({reason})",
        flush=True,
    )
    if args.github_output:
        with args.github_output.open("a") as output:
            print(
                f"mode={mode}", f"packages={' '.join(packages)}", sep="\n", file=output
            )
    if mode == "docs":
        return 0

    if args.run in {"format", "all"}:
        try:
            base = FORMAT_BASELINE if args.full else merge_base(args.base)
        except (subprocess.CalledProcessError, ValueError):
            base = FORMAT_BASELINE
        if check_format(base):
            return 1
    if args.run == "all":
        for task in CARGO_TASKS:
            run_cargo(task, packages)
    elif args.run in CARGO_TASKS:
        run_cargo(args.run, packages)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
