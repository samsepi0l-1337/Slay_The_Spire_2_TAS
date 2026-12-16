"""Run the repository check against small, isolated Git trees."""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

CHECK = Path(__file__).resolve().parents[1] / "check_repo.py"


class RepoCheck(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.index = self.root / "docs/README.md"
        self.index.parent.mkdir()
        self.index.write_text("[Playbook](playbook.md)\n")
        self.index.with_name("playbook.md").touch()
        self.git("init", "-q")
        self.git("add", "docs")
        self.base = self.git("write-tree").strip()

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, text=True)

    def check(self, error=None):
        result = subprocess.run([sys.executable, CHECK, "--base", self.base],
                                cwd=self.root, capture_output=True, text=True)
        self.assertEqual(result.returncode, int(error is not None), result.stderr)
        if error:
            self.assertIn(error, result.stderr)

    def test_only_rendered_links_count(self):
        for text in ["<!-- [Playbook](playbook.md) -->", "\x60[Playbook](playbook.md)\x60",
                     "~~~\n[Playbook](playbook.md)\n~~~", "![image](playbook.md)"]:
            with self.subTest(text=text):
                self.index.write_text(text)
                self.check("Add a link to")
        self.index.write_text('[Playbook](playbook.md "Playbook")')
        self.check()
        self.index.write_text('[Rules][ref]\n\n[ref]: playbook.md#screen "Rules"')
        self.check()
        self.index.write_text('[Playbook](playbook.md)\n[Broken](absent.md "Title")')
        self.check("links to missing absent.md")

    def test_example_property_change_needs_docs_only_with_implementation(self):
        repo = CHECK.parents[1]
        example = Path("examples/compare_encoders.rs")
        sources = [repo / example, *(repo / "tests").rglob(example.name)]
        for source in sources:
            target = self.root / source.relative_to(repo)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(source.read_bytes())
        self.git("add", ".")
        self.base = self.git("write-tree").strip()

        name = b"fn finished_runs_split_per_character"
        prop = next(path for path in self.root.rglob(example.name) if name in path.read_bytes())
        prop.write_bytes(prop.read_bytes().replace(name, name + b"_extended"))
        self.check()
        implementation = self.root / example
        implementation.write_bytes(implementation.read_bytes() + b"\n// implementation change\n")
        self.check("Update README.md")

    def test_documentation_required_only_for_production_changes(self):
        for path in ["tests/dataset.rs", "bridge/Sts2TasMod.Tests/Test.cs",
                     "scripts/tests/test.ps1", ".github/workflows/windows-exe.yml",
                     "src/dataset.rs", "examples/compare_encoders.rs",
                     "bridge/Sts2TasMod/RunFlow.cs", "bridge/Sts2TelemetryBridge/Program.cs",
                     "scripts/windows-play.ps1", "scripts/dev-env.sh"]:
            with self.subTest(path=path):
                file = self.root / path
                file.parent.mkdir(parents=True, exist_ok=True)
                file.touch()
                self.git("add", path)
                production = path.startswith(("src/", "examples/", "bridge/Sts2TasMod/",
                                              "bridge/Sts2TelemetryBridge/", "scripts/windows-", "scripts/dev-"))
                self.check("Update README.md" if production else None)
                self.git("rm", "-q", "-f", path)
        self.index.write_text("# Index\n[Playbook](playbook.md)")
        self.git("add", "docs")
        source = self.root / "src/main.rs"
        source.parent.mkdir(exist_ok=True)
        source.touch()
        self.git("add", "src")
        self.check()


if __name__ == "__main__":
    unittest.main()
