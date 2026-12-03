from pathlib import Path

from cervello.core.errors import PolicyError
from cervello.core.files import read_toml

FILES = ("settings", "sites", "guard", "routing", "limits", "jobs", "facts", "tools")


def load(policy_dir: Path) -> dict[str, dict]:
    loaded = {}
    for name in FILES:
        path = policy_dir / f"{name}.toml"
        if not path.exists():
            raise PolicyError(f"{path}:1 missing policy file, restore it from the release")
        loaded[name] = read_toml(path)
    return loaded
