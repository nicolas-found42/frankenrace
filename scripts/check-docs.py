"""Validate the published handbook against the standalone game and retained routes."""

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


def slug(text):
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


def unique(actual, expected, subject):
    a, e = Counter(actual), Counter(expected)
    if a != e or any(v > 1 for v in a.values()):
        dupes = [k for k, v in a.items() if v > 1]
        raise ValueError(f"{subject}: missing {e - a}, unexpected {a - e}, duplicates {dupes}")


def control_id(node):
    if node.tag == "summary":
        return f"summary-{slug(node.text())}"
    if node.tag not in ("button", "input", "select"):
        return None
    if node.attrs.get("id"):
        return node.attrs["id"]
    if "data-drive" in node.attrs:
        return f"touch-{node.attrs['data-drive']}"
    return slug(node.attrs["aria-label"])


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


def check_api_links(doc, node):
    if node.tag != "code":
        return
    text = node.text()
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


def check_document(docs, path, doc):
    unique([n.attrs["id"] for n in doc.nodes if "id" in n.attrs], doc.ids, path.name)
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
        if (
            node.tag == "pre"
            and node.attrs.get("data-shell") != "checked-in-ci"
            and node.attrs.get("data-test") not in TEST_EXAMPLES
        ):
            raise ValueError(f"Unregistered example in {base}")
        if check_exports:
            check_api_links(doc, node)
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


def main():
    game = Document(ROOT / "frankenrace.html")
    unique([n.attrs["id"] for n in game.nodes if "id" in n.attrs], game.ids, "frankenrace.html")
    manual = sorted((ROOT / "manual").glob("*.html"))
    docs = {path: Document(path) for path in [ROOT / "index.html", *manual]}
    release = {n.attrs["id"]: n for n in game.nodes if n.attrs.get("id")}

    controls = [cid for n in game.nodes if (cid := control_id(n)) is not None]
    names = json.loads(release["build-map"].text())["weekendLanguages"]
    verified_names = json.loads((ROOT / "evidence/verified-30.json").read_text())["names"]
    unique(names, verified_names, "language evidence")

    check_reference(docs, "controls.html", "data-control", controls)
    language_ids = [s.removeprefix("source-") for s in release if s.startswith("source-")]
    lang_entries = check_reference(docs, "languages.html", "data-language", language_ids)
    lang_titles = [next(c.text() for c in n.children if c.tag == "h3") for n in lang_entries]
    unique(lang_titles, names, "language titles")
    check_reference(docs, "engineering.html", "data-diagnostic", ["inspect", "circuit"])

    routes = set()
    for path, doc in docs.items():
        routes |= check_document(docs, path, doc)

    for label in ("README.md", "manual/readme-research.md"):
        path = ROOT / label
        for target in re.findall(r"\]\(([^\s)]+)\)", path.read_text()):
            check_link(docs, path, target)

    expected = ROOT / "manual/urls.txt"
    if "--update" in sys.argv:
        # Retain historical URLs so removing a former page or anchor requires a working alias.
        old = set(expected.read_text().splitlines()) if expected.exists() else set()
        expected.write_text("\n".join(sorted(old | routes)) + "\n")

    published = set(expected.read_text().splitlines())
    if not (routes <= published):
        raise ValueError("Add new routes with python3 scripts/check-docs.py --update")
    check_retained_history(published)

    for route in published:
        check_link(docs, ROOT / "index.html", route)

    print(
        f"{len(docs)} site pages, {len(controls)} controls, {len(names)} languages, "
        f"2 diagnostics and {len(published)} retained routes passed."
    )


if __name__ == "__main__":
    main()
