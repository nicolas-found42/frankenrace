"""Validate the published handbook against the 30-language Rust/Metal/Vello codebase, CLI flags, cross-links, and retained routes."""

from collections import Counter
from html.parser import HTMLParser
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
ORIGIN = "nicolas-found42.github.io"
SITE_PREFIX = "/frankenrace/"
VOID = frozenset(
    "area base br col embed hr img input link meta param source track wbr".split()
)
TEST_EXAMPLES = frozenset({"grid-size", "station-count", "season-fixture"})
STALE_BROWSER_TERMS = (
    "TeaVM",
    "Transcrypt",
    "MathJSLab",
    "Fengari",
    "Opal-compiled",
    "Tau Prolog",
    "sql.js",
    "Scala.js",
    "Perlito",
    "dart2js",
    "PanthR",
    "Fable compiles",
    "just-bash",
    "Satriani",
    "Play in browser",
)


class Node:
    def __init__(self, tag="", attrs=()):
        self.tag = tag
        self.attrs = dict(attrs)
        self.children = []
        self.data = []

    def walk(self):
        yield self
        for child in self.children:
            yield from child.walk()

    def text(self):
        return "".join(self.data) + "".join(c.text() for c in self.children)


class Document(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.root = Node()
        self.stack = [self.root]
        self.feed(path.read_text())
        self.close()
        self.nodes = list(self.root.walk())
        self.ids = {n.attrs["id"] for n in self.nodes if n.attrs.get("id")}

    def handle_starttag(self, tag, attrs):
        node = Node(tag, attrs)
        self.stack[-1].children.append(node)
        if tag not in VOID:
            self.stack.append(node)

    def handle_endtag(self, tag):
        for i in range(len(self.stack) - 1, 0, -1):
            if self.stack[i].tag == tag:
                del self.stack[i:]
                return

    def handle_data(self, data):
        self.stack[-1].data.append(data)


def unique(actual, expected, subject):
    a, e = Counter(actual), Counter(expected)
    if a != e or any(v > 1 for v in a.values()):
        dupes = [k for k, v in a.items() if v > 1]
        raise ValueError(f"{subject}: missing {e - a}, unexpected {a - e}, duplicates {dupes}")


def parse_capture_3d_flags():
    src = (ROOT / "crates/frankenrace-render3d/examples/capture_3d.rs").read_text()
    flags = re.findall(r'"(--[a-z0-9-]+)"\s*=>', src)
    if not flags:
        raise ValueError("Failed to parse CLI flags from capture_3d.rs")
    return flags


def check_reference(docs, filename, attr, expected):
    entries = [n for n in docs[ROOT / "manual" / filename].nodes if attr in n.attrs]
    unique([n.attrs[attr] for n in entries], expected, attr)
    for entry in entries:
        linked = any(
            c.tag == "a" and c.attrs.get("href", "").startswith("learn.html#")
            for c in entry.walk()
        )
        if not linked:
            raise ValueError(f"Unlinked reference entry in {filename}: {entry.attrs}")
    return entries


def check_link(docs, path, link):
    parsed = urlsplit(link)
    if parsed.netloc:
        if parsed.netloc != ORIGIN or not parsed.path.startswith(SITE_PREFIX):
            return
        target = ROOT / unquote(parsed.path.removeprefix(SITE_PREFIX))
    elif parsed.scheme:
        return
    else:
        target = (path.parent / unquote(parsed.path)) if parsed.path else path
    if target.is_dir():
        target = target / "index.html"
    target = target.resolve()
    if not target.is_relative_to(ROOT) or not target.exists():
        raise ValueError(f"{path.name}: broken link {link}")
    if parsed.fragment and target in docs and unquote(parsed.fragment) not in docs[target].ids:
        raise ValueError(f"{path.name}: unknown anchor {link}")


def check_api_and_flag_links(doc, node, cli_flags):
    if node.tag != "code":
        return
    text = node.text().strip()
    for api in ("Weekend.inspect", "Weekend.circuit"):
        if api not in text:
            continue
        href = f"engineering.html#{api}"
        linked = any(
            a.tag == "a" and a.attrs.get("href") == href and node in a.walk()
            for a in doc.nodes
        )
        if not linked:
            raise ValueError(f"Unlinked {api} mention")
    if text in cli_flags:
        href = f"engineering.html#flag-{text.removeprefix('--')}"
        linked = any(
            a.tag == "a" and a.attrs.get("href") == href and node in a.walk()
            for a in doc.nodes
        )
        if not linked:
            raise ValueError(f"Unlinked CLI flag mention: {text}")


def check_examples(path, doc):
    for node in doc.nodes:
        if node.tag != "pre":
            continue
        test_kind = node.attrs.get("data-test")
        shell_kind = node.attrs.get("data-shell")
        if shell_kind != "checked-in-ci" and test_kind not in TEST_EXAMPLES:
            raise ValueError(f"Unregistered example in {path.name}")
        if test_kind == "season-fixture":
            fixture = json.loads(node.text())
            if fixture.get("version") != 2 or not fixture.get("rounds"):
                raise ValueError(f"Invalid season-fixture JSON in {path.name}")
            order = fixture["rounds"][0].get("order", [])
            if set(order) != {"YOU", "APEX", "NOVA", "VOLT"}:
                raise ValueError(f"Invalid season-fixture driver order in {path.name}")


def check_no_stale_browser_terms(path):
    text = path.read_text()
    hits = [term for term in STALE_BROWSER_TERMS if term in text]
    if hits:
        raise ValueError(f"Stale browser-edition terms in {path.name}: {hits}")


def check_document(docs, path, doc, cli_flags):
    unique([n.attrs["id"] for n in doc.nodes if "id" in n.attrs], doc.ids, path.name)
    check_no_stale_browser_terms(path)
    check_examples(path, doc)
    base = str(path.relative_to(ROOT))
    routes = {base}
    check_exports = path.stem in ("learn", "start", "guides")
    for node in doc.nodes:
        if re.fullmatch(r"h[1-6]", node.tag):
            if not node.attrs.get("id"):
                raise ValueError(f"Missing heading anchor in {base}")
            routes.add(f"{base}#{node.attrs['id']}")
        for key in ("href", "src"):
            if key in node.attrs:
                check_link(docs, path, node.attrs[key])
        if "srcset" in node.attrs:
            for candidate in node.attrs["srcset"].split(","):
                parts = candidate.strip().split()
                if parts:
                    check_link(docs, path, parts[0])
        if check_exports:
            check_api_and_flag_links(doc, node, cli_flags)
    return routes


def check_retained_history(published):
    event_file = os.environ.get("GITHUB_EVENT_PATH")
    if not event_file:
        return
    event = json.loads(Path(event_file).read_text())
    base = event.get("pull_request", {}).get("base", {}).get("sha") or event.get("before", "")
    if not (re.fullmatch(r"[a-f0-9]{40}", base) and base.strip("0")):
        return
    has_manifest = subprocess.run(
        ["git", "cat-file", "-e", f"{base}:manual/urls.txt"],
        cwd=ROOT,
        stderr=subprocess.DEVNULL,
    )
    if has_manifest.returncode != 0:
        return
    prior = subprocess.check_output(
        ["git", "show", f"{base}:manual/urls.txt"],
        cwd=ROOT,
        text=True,
    )
    if not (set(prior.splitlines()) <= published):
        raise ValueError("Historical route removed from the manifest")


def check_zero_js_ts():
    exts = (".js", ".cjs", ".mjs", ".ts", ".tsx", ".jsx")
    git = subprocess.run(
        ["git", "ls-files", *(f"*{ext}" for ext in exts)],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if git.returncode == 0:
        forbidden = [line for line in git.stdout.splitlines() if line]
    else:
        skip = {"target", "_site", ".git", "dist"}
        forbidden = []
        for dirpath, dirnames, filenames in os.walk(ROOT):
            dirnames[:] = [d for d in dirnames if d not in skip]
            rel_dir = Path(dirpath).relative_to(ROOT)
            for name in filenames:
                if name.endswith(exts):
                    forbidden.append(str(rel_dir / name if rel_dir != Path(".") else name))
    if forbidden:
        raise ValueError(f"Forbidden JS/TS files found in repo: {forbidden}")


def main():
    check_zero_js_ts()

    manifest = json.loads((ROOT / "languages/manifest.json").read_text())
    if len(manifest) != 30:
        raise ValueError(f"Expected 30 languages in languages/manifest.json, got {len(manifest)}")
    for entry in manifest:
        src = ROOT / entry["path"]
        if not src.is_file():
            raise ValueError(f"Missing language source file: {entry['path']}")

    names = [entry["name"] for entry in manifest]
    language_ids = [entry["id"] for entry in manifest]
    verified_names = json.loads((ROOT / "evidence/verified-30.json").read_text())["names"]
    unique(names, verified_names, "language evidence")

    cli_flags = parse_capture_3d_flags()

    manual = sorted((ROOT / "manual").glob("*.html"))
    docs = {path: Document(path) for path in [ROOT / "index.html", *manual]}

    lang_entries = check_reference(docs, "languages.html", "data-language", language_ids)
    lang_titles = [next(c.text() for c in n.children if c.tag == "h3") for n in lang_entries]
    unique(lang_titles, names, "language titles")
    check_reference(docs, "engineering.html", "data-diagnostic", ["inspect", "circuit"])
    check_reference(docs, "engineering.html", "data-flag", cli_flags)

    controls = [n.attrs["data-control"] for n in docs[ROOT / "manual/controls.html"].nodes if "data-control" in n.attrs]
    check_reference(docs, "controls.html", "data-control", controls)

    routes = set()
    for path, doc in docs.items():
        routes |= check_document(docs, path, doc, set(cli_flags))

    for label in ("README.md", "manual/readme-research.md"):
        path = ROOT / label
        for target in re.findall(r"\]\(([^\s)]+)\)", path.read_text()):
            check_link(docs, path, target)

    expected = ROOT / "manual/urls.txt"
    if "--update" in sys.argv:
        old = set(expected.read_text().splitlines()) if expected.exists() else set()
        expected.write_text("\n".join(sorted(old | routes)) + "\n")

    published = set(expected.read_text().splitlines())
    if not (routes <= published):
        raise ValueError("Add new routes with python3 scripts/check-docs.py --update")
    check_retained_history(published)

    for route in published:
        check_link(docs, ROOT / "index.html", route)

    print(
        f"{len(docs)} site pages, {len(controls)} controls, {len(names)} native languages (0 JS/TS), "
        f"2 diagnostics, {len(cli_flags)} CLI flags and {len(published)} retained routes passed."
    )


if __name__ == "__main__":
    main()
