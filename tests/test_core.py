import shutil
import tempfile
import tomllib
import unittest
from pathlib import Path

from cervello.core import files, models, paths, policy
from cervello.core.errors import PolicyError
from cervello.dispatcher.state import safe

ROOT = Path(__file__).resolve().parents[1]
CASES = tomllib.loads((ROOT / "tests" / "fixtures" / "core" / "cases.toml").read_text())
SYSTEMS = {"macos": "Darwin", "linux": "Linux"}


def written(root: Path, entries: list) -> list[Path]:
    made = []
    for relative, text in entries:
        path = root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        made.append(path)
    return made


class CoreCasesTest(unittest.TestCase):
    def test_core_cases_render(self):
        for case in CASES["render"]:
            self.assertEqual(models.Problem(case["path"], case["line"], case["message"]).render(), case["expect"])

    def test_core_cases_expand(self):
        for case in CASES["expand"]:
            self.assertEqual(paths.expand(case["value"], case["values"]), case["expect"])

    def test_core_cases_managed_folder(self):
        for case in CASES["managed"]:
            if not case.get("rust_only"):
                self.assertEqual(str(paths.managed_dir(SYSTEMS[case["system"]])), case["expect"])

    def test_core_cases_layout(self):
        for case in CASES["layout"]:
            layout = paths.layout(Path(case["home"]), Path("/unused"), Path(case["vault"]), Path(case["managed"]))
            for key, value in case["expect"].items():
                if hasattr(layout, key):
                    self.assertEqual(str(getattr(layout, key)), value, key)

    def test_core_cases_installed(self):
        for case in CASES["installed"]:
            with tempfile.TemporaryDirectory() as folder:
                managed = Path(folder)
                (managed / "cervello").mkdir()
                (managed / "cervello" / "install.toml").write_text(case["record"])
                layout = paths.installed(managed)
                for key, value in case["expect"].items():
                    self.assertEqual(str(getattr(layout, key)), value, key)

    def test_core_cases_tree_hash(self):
        for case in CASES["tree_hash"]:
            with tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                made = written(root, case["files"])
                self.assertEqual(files.tree_hash(list(reversed(made)), root), case["expect"])

    def test_core_cases_policy(self):
        for case in CASES["policy"]:
            with tempfile.TemporaryDirectory() as folder:
                copy = Path(folder) / "policy"
                shutil.copytree(ROOT / "policy", copy)
                if case["missing"]:
                    (copy / f"{case['missing']}.toml").unlink()
                    with self.assertRaises(PolicyError) as raised:
                        policy.load(copy)
                    self.assertTrue(str(raised.exception).endswith(case["error"]))
                else:
                    self.assertEqual(list(policy.load(copy)), case["expect"])

    def test_core_cases_atomic_write(self):
        for case in CASES["atomic"]:
            with tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                files.atomic_write(root / case["path"], case["text"])
                found = sorted(path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file())
                self.assertEqual(found, case["expect"])
                self.assertEqual((root / case["path"]).read_text(), case["text"])

    def test_core_cases_project_files(self):
        for case in CASES["project_files"]:
            with tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                written(root, [(name, "x") for name in case["files"]])
                found = sorted(path.relative_to(root).as_posix() for path in files.project_files(root))
                self.assertEqual(found, case["expect"])

    def test_core_cases_safe_session_names(self):
        for case in CASES["safe"]:
            self.assertEqual(safe(case["session"]), case["expect"])


if __name__ == "__main__":
    unittest.main()
