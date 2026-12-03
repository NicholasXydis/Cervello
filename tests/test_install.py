import io
import json
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

from cervello import install, tools
from cervello.core.errors import CervelloError
from cervello.core.models import Layout

ROOT = Path(__file__).resolve().parents[1]


def plain(script: str) -> None:
    subprocess.run(["/bin/sh", "-c", script], check=True)


class InstallTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        base = Path(self.temp.name)
        self.home, self.managed, self.clone, self.vault = base / "home", base / "managed", base / "clone", base / "vault"
        self.clone.mkdir()
        for part in install.PARTS:
            source = ROOT / part
            if source.is_dir():
                shutil.copytree(source, self.clone / part, ignore=install.SKIP)
            elif source.exists():
                shutil.copy(source, self.clone / part)
        self.scanner = base / "scanner" / "betterleaks"
        self.scanner.parent.mkdir(parents=True)
        self.scanner.write_text("#!/bin/sh\nexit 0\n")
        self.guard = base / "guard" / "cervello-guard"
        self.guard.parent.mkdir(parents=True)
        self.guard.write_text("#!/bin/sh\nexit 2\n")
        self.python = base / "python"
        (self.python / "bin").mkdir(parents=True)
        (self.python / "bin" / "python3").symlink_to(sys.executable)
        self.tools = []

    def tearDown(self):
        self.temp.cleanup()

    def answer(self, question: str, default: str) -> str:
        if "vault" in question:
            return str(self.vault)
        return "yes" if "sudo" in question else default

    def install(self) -> int:
        return install.run(self.clone, home=self.home, managed=self.managed, python=self.python, scanner=self.scanner, guard=self.guard, question=self.answer, privileged=plain, owner=None, say=lambda *args: None, tool_install=self.tools.append)

    def layout(self) -> Layout:
        return Layout(home=self.home, clone=self.clone, vault=self.vault, managed=self.managed)

    def test_first_install_places_every_layer(self):
        self.assertEqual(self.install(), 0)
        settings = json.loads((self.managed / "managed-settings.json").read_text())
        self.assertTrue(settings["sandbox"]["enabled"])
        self.assertIn(f"{self.home}/.cervello/**", settings["sandbox"]["filesystem"]["denyWrite"])
        self.assertIn("/**/.git/**", settings["sandbox"]["filesystem"]["denyWrite"])
        self.assertIn("Edit(//**/.git/**)", settings["permissions"]["deny"])
        self.assertTrue((self.managed / "cervello" / "bin" / "cervello-guard").exists())
        self.assertIn(".cervello/releases/current/rules/working.md", (self.home / ".claude" / "CLAUDE.md").read_text())
        self.assertTrue((self.home / ".cache" / "cervello" / "uv" / "sdists-v9" / ".git").is_symlink())

    def test_the_cervello_command_is_installed_from_the_release(self):
        self.install()
        self.assertEqual([path.resolve() for path in self.tools], [(self.home / ".cervello" / "releases" / "current").resolve()])

    def test_C13_first_install_starts_clean_and_registers_the_clone(self):
        self.install()
        registry = (self.clone / "private" / "registry.toml").read_text()
        self.assertIn(f'path = "{self.clone.resolve()}"', registry)
        self.assertEqual((self.clone / "private" / "profile.toml").read_text(), (ROOT / "starter" / "profile.toml").read_text())
        self.assertTrue((self.vault / "Home.md").exists())

    def test_T1_5_a_second_install_rolls_back(self):
        self.install()
        first = (self.home / ".cervello" / "releases" / "current").resolve().name
        with (self.clone / "rules" / "hard.md").open("a") as handle:
            handle.write("16. A rule added for the second release.\n")
        self.install()
        second = (self.home / ".cervello" / "releases" / "current").resolve().name
        self.assertNotEqual(first, second)
        self.assertEqual(install.rollback(self.layout(), protected_too=True, privileged=plain, say=lambda *args: None), 0)
        self.assertEqual((self.home / ".cervello" / "releases" / "current").resolve().name, first)
        self.assertEqual((self.managed / "cervello" / "version").read_text().strip(), first)

    def test_a_refused_sudo_question_changes_nothing_protected(self):
        result = install.run(self.clone, home=self.home, managed=self.managed, python=self.python, scanner=self.scanner, guard=self.guard, question=lambda question, default: str(self.vault) if "vault" in question else "no", privileged=plain, owner=None, say=lambda *args: None, tool_install=lambda release: None)
        self.assertEqual(result, 1)
        self.assertFalse((self.managed / "managed-settings.json").exists())
        self.assertFalse((self.home / ".cervello" / "releases" / "current").exists())

    def test_rollback_never_pairs_a_release_with_an_older_protected_layer(self):
        self.install()
        with (self.clone / "rules" / "hard.md").open("a") as handle:
            handle.write("16. A rule added for the second release.\n")
        self.install()
        second = (self.home / ".cervello" / "releases" / "current").resolve().name
        with (self.clone / "rules" / "working.md").open("a") as handle:
            handle.write("\nA working rule for the third release.\n")
        self.install()
        install.rollback(self.layout(), protected_too=True, privileged=plain, say=lambda *args: None)
        self.assertEqual((self.home / ".cervello" / "releases" / "current").resolve().name, second)
        self.assertEqual((self.managed / "cervello" / "version").read_text().strip(), second)

    def test_a_skill_only_change_needs_no_sudo(self):
        self.install()
        (self.clone / "skills" / "check" / "SKILL.md").write_text((self.clone / "skills" / "check" / "SKILL.md").read_text() + "\nOne more line.\n")
        asked = []
        install.run(self.clone, home=self.home, managed=self.managed, python=self.python, scanner=self.scanner, guard=self.guard, question=lambda question, default: asked.append(question) or (str(self.vault) if "vault" in question else "yes"), privileged=plain, owner=None, say=lambda *args: None, tool_install=lambda release: None)
        self.assertFalse(any("sudo" in question for question in asked))

    def test_the_diff_shows_guard_program_changes(self):
        self.install()
        self.guard.write_text("#!/bin/sh\nexit 1\n")
        shown = []
        install.run(self.clone, home=self.home, managed=self.managed, python=self.python, scanner=self.scanner, guard=self.guard, question=self.answer, privileged=plain, owner=None, say=shown.append, tool_install=lambda release: None)
        self.assertTrue(any("cervello/bin/cervello-guard" in text for text in shown))


class ToolsTest(unittest.TestCase):
    def test_a_wrong_checksum_installs_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "tool.tar.gz"
            path.write_bytes(b"not the real tool")
            with self.assertRaises(CervelloError):
                tools.verify(path, "0" * 64)
            self.assertFalse(path.exists())

    def test_unpack_takes_only_the_named_binary(self):
        with tempfile.TemporaryDirectory() as folder:
            archive = Path(folder) / "bundle.tar.gz"
            with tarfile.open(archive, "w:gz") as bundle:
                for name, data in (("README.md", b"docs"), ("betterleaks", b"#!/bin/sh\n")):
                    info = tarfile.TarInfo(name)
                    info.size = len(data)
                    bundle.addfile(info, io.BytesIO(data))
            target = tools.unpack(archive, "betterleaks", Path(folder) / "out")
            self.assertEqual([path.name for path in target.parent.iterdir()], ["betterleaks"])


if __name__ == "__main__":
    unittest.main()
