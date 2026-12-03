import getpass
import os
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SKIP = {"private", ".claude", ".git", ".live", "__pycache__", ".cache", "node_modules", ".venv", "target"}


def personal_values() -> list[str]:
    found = [str(Path.home())]
    if not os.environ.get("GITHUB_ACTIONS"):
        found.append(getpass.getuser())
    profile, registry = ROOT / "private" / "profile.toml", ROOT / "private" / "registry.toml"
    if profile.exists():
        found.append(tomllib.loads(profile.read_text()).get("email", ""))
    if registry.exists():
        found.append(tomllib.loads(registry.read_text()).get("server", {}).get("host", ""))
    return [value for value in found if len(value) >= 4]


def shared_files() -> list[Path]:
    return [path for path in ROOT.rglob("*") if path.is_file() and not SKIP & set(path.relative_to(ROOT).parts)]


class PrivateTest(unittest.TestCase):
    def test_C13_no_personal_value_lives_outside_private(self):
        values = [value.lower() for value in personal_values()]
        for path in shared_files():
            lines = path.read_text(errors="ignore").lower().splitlines()
            if path.relative_to(ROOT).as_posix() == "LICENSE":
                lines = [line for line in lines if not line.startswith("copyright (c)")]
            text = "\n".join(lines)
            for value in values:
                self.assertNotIn(value, text, f"{path.relative_to(ROOT)} holds a personal value, move it to private/")


if __name__ == "__main__":
    unittest.main()
