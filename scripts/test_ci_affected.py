import importlib.util
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

SCRIPT = Path(__file__).with_name("ci-affected.py")
SPEC = importlib.util.spec_from_file_location("ci_affected", SCRIPT)
ci = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ci)


class AffectedScopeTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory(prefix="frankenrace-ci-scope-")
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        override = patch.object(ci, "ROOT", self.root)
        override.start()
        self.addCleanup(override.stop)
        self.git("init", "-q")
        self.git("config", "user.email", "tests@example.invalid")
        self.git("config", "user.name", "Affected scope tests")
        self.write(
            "Cargo.toml", '[workspace]\nresolver = "2"\nmembers = ["crates/*"]\n'
        )
        self.write("README.md", "# Handbook\n")
        self.crate("frankenrace-runtimes")
        self.crate("render")
        self.crate(
            "ui",
            """[target.'cfg(target_os = "macos")'.dev-dependencies]
render = { path = "../render" }
""",
        )
        self.crate("app", '[dependencies]\nui = { path = "../ui" }\n')
        subprocess.run(
            ["cargo", "generate-lockfile", "--offline"], cwd=self.root, check=True
        )
        self.base = self.commit("baseline")

    def git(self, *args):
        return ci.git(*args).decode().strip()

    def write(self, path, content):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)

    def crate(self, name, extra=""):
        self.write(
            f"crates/{name}/Cargo.toml",
            f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n\n{extra}',
        )
        self.write(f"crates/{name}/src/lib.rs", "pub fn example() {}\n")

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-qm", message)
        return self.git("rev-parse", "HEAD")

    def assert_plan(self, mode, packages=(), base=None, full=False):
        actual_mode, actual_packages, _ = ci.plan(base or self.base, full)
        self.assertEqual((actual_mode, actual_packages), (mode, list(packages)))

    def test_leaf_only(self):
        self.write("crates/app/src/lib.rs", "pub fn updated() {}\n")
        self.commit("change app")
        self.assert_plan("affected", ["app"])

    def test_reverse_closure_includes_target_specific_dev_dependencies(self):
        self.write("crates/render/src/lib.rs", "pub fn updated() {}\n")
        self.commit("change renderer")
        self.assert_plan("affected", ["app", "render", "ui"])

    def test_shared_inputs_trigger_full_suite(self):
        for path in (
            "crates/frankenrace-runtimes/src/lib.rs",
            "Cargo.lock",
            "manual/env.yml",
            ".github/workflows/desktop.yml",
            "evidence/fixtures/replay.json",
            "languages/go/go.mod",
            "crates/app/Cargo.toml",
            "unknown",
        ):
            with self.subTest(path=path):
                self.git("switch", "--detach", self.base)
                self.write(path, "changed\n")
                self.commit(f"change {path}")
                self.assert_plan("full")

    def test_docs_and_explicit_full_event(self):
        self.write("README.md", "# Updated handbook\n")
        self.write("manual/example.html", "<p>A new reference</p>\n")
        self.commit("change docs")
        self.assert_plan("docs")
        self.assert_plan("full", full=True)

    def test_missing_base_falls_back(self):
        self.assert_plan("full", base="missing-base")

    def test_pr_uses_merge_base_with_divergent_history(self):
        self.write("languages/go/go.mod", "module base_change\n")
        newer_base = self.commit("advance base with shared toolchain change")
        self.git("switch", "--detach", self.base)
        self.write("crates/app/src/lib.rs", "pub fn updated() {}\n")
        self.commit("change app on the PR")
        self.assert_plan("affected", ["app"], base=newer_base)

    def test_rename_keeps_old_owner_in_scope(self):
        self.write("crates/render/src/legacy.rs", "pub fn moved() {}\n")
        self.base = self.commit("add a file to move")
        self.git("mv", "crates/render/src/legacy.rs", "crates/app/src/legacy.rs")
        self.commit("move source between crates")
        self.assert_plan("affected", ["app", "render", "ui"])

    @unittest.skipUnless(shutil.which("rustfmt"), "requires rustfmt")
    def test_formatting_flags_new_debt_and_tolerates_untouched_debt(self):
        path = "crates/app/src/lib.rs"
        self.write(path, "pub fn  legacy() {}\n\npub fn example() {}\n")
        base = self.commit("seed existing rustfmt debt")
        self.write(path, "pub fn  legacy() {}\n\npub fn updated() {}\n")
        self.commit("change a formatted line")
        self.assertEqual(ci.check_format(base), 0)
        self.write(path, "pub fn  legacy() {}\n\npub fn  updated() {}\n")
        self.commit("change an unformatted line")
        self.assertEqual(ci.check_format(base), 1)


if __name__ == "__main__":
    unittest.main()
