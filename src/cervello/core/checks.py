import hashlib
import json
from pathlib import Path

from cervello.core.models import Layout, Problem

KEYS = ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN")


def file_hash(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def hash_list(root: Path) -> list[Problem]:
    listing = root / "hashes.json"
    if not listing.exists():
        return [Problem(str(listing), 1, "missing, run cervello install")]
    problems = []
    for relative, digest in json.loads(listing.read_text()).items():
        path = root / relative
        if not path.exists() or file_hash(path) != digest:
            problems.append(Problem(str(path), 1, "changed since install, run cervello install or cervello rollback"))
    return problems


def sandbox_on(managed: Path) -> list[Problem]:
    path = managed / "managed-settings.json"
    if not path.exists():
        return [Problem(str(path), 1, "missing, run cervello install")]
    box = json.loads(path.read_text()).get("sandbox", {})
    if box.get("enabled") and box.get("failIfUnavailable"):
        return []
    return [Problem(str(path), 1, "the sandbox is not required, run cervello install")]


def no_api_key(env: dict) -> list[Problem]:
    return [Problem("environment", 1, f"{key} is set, unset it so the subscription login is used") for key in KEYS if env.get(key)]


def quick(layout: Layout, env: dict) -> list[Problem]:
    return hash_list(layout.cervello_root) + sandbox_on(layout.managed) + no_api_key(env)
