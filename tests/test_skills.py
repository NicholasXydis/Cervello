import py_compile
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FRONT = re.compile(r"^---\nname: (?P<name>[a-z-]+)\ndescription: (?P<description>.+)\n---\n", re.DOTALL)
RELEASE = re.compile(r"~/\.cervello/releases/current/(\S+?)[` ]")
SKILL_DIR = re.compile(r"~/\.claude/skills/([a-z-]+)/(\S+?)[` ]")


class SkillsTest(unittest.TestCase):
    def skills(self) -> list[Path]:
        return sorted(path for path in (ROOT / "skills").iterdir() if path.is_dir())

    def test_every_skill_has_a_valid_front_matter(self):
        for skill in self.skills():
            with self.subTest(skill.name):
                match = FRONT.match((skill / "SKILL.md").read_text())
                self.assertIsNotNone(match)
                self.assertEqual(match.group("name"), skill.name)
                self.assertGreater(len(match.group("description")), 40)

    def test_every_path_a_skill_names_exists(self):
        for skill in self.skills():
            text = (skill / "SKILL.md").read_text()
            for relative in RELEASE.findall(text):
                self.assertTrue((ROOT / relative).exists(), f"{skill.name} names {relative}")
            for folder, relative in SKILL_DIR.findall(text):
                self.assertTrue((ROOT / "skills" / folder / relative).exists(), f"{skill.name} names {folder}/{relative}")

    def test_skill_scripts_compile(self):
        for script in (ROOT / "skills").rglob("*.py"):
            py_compile.compile(str(script), doraise=True)


if __name__ == "__main__":
    unittest.main()
