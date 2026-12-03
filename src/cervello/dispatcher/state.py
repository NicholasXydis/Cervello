import fcntl
import json
import os
import tomllib
from contextlib import contextmanager
from datetime import date
from pathlib import Path


def read_toml(path: Path) -> dict:
    with path.open("rb") as handle:
        return tomllib.load(handle)


def safe(session: str) -> str:
    return "".join(char for char in session if char.isalnum() or char == "-") or "none"


@contextmanager
def locked(path: Path):
    path.parent.mkdir(parents=True, exist_ok=True)
    with (path.parent / f".{path.name}.lock").open("a") as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(handle, fcntl.LOCK_UN)


def helpers_file(state_dir: Path, session: str) -> Path:
    return state_dir / "helpers" / f"{safe(session)}.json"


def load_helpers(path: Path) -> dict:
    if path.exists():
        return json.loads(path.read_text())
    return {"pending": [], "running": [], "seen": []}


def save_helpers(path: Path, data: dict) -> None:
    temp = path.with_name(f".{path.name}.{os.getpid()}")
    temp.write_text(json.dumps(data))
    os.replace(temp, path)


def helper_count(state_dir: Path, session: str) -> int:
    data = load_helpers(helpers_file(state_dir, session))
    return len(data["pending"]) + len(data["running"])


def add_pending(state_dir: Path, session: str, tool_use_id: str) -> None:
    reserve(state_dir, session, tool_use_id, 10 ** 6)


def reserve(state_dir: Path, session: str, tool_use_id: str, limit: int) -> bool:
    path = helpers_file(state_dir, session)
    with locked(path):
        data = load_helpers(path)
        if len(data["pending"]) + len(data["running"]) >= limit:
            return False
        data["pending"].append(tool_use_id)
        save_helpers(path, data)
        return True


def repo_class(registry: Path, cwd: str, today: date) -> str:
    if not registry.exists():
        return "unknown"
    repos = read_toml(registry).get("repos", {})
    matches = [entry for entry in repos.values() if cwd == entry.get("path") or cwd.startswith(entry.get("path", "\0").rstrip("/") + "/")]
    if not matches:
        return "unknown"
    best = max(matches, key=lambda entry: len(entry["path"]))
    if best.get("class") == "hackathon" and best.get("ends") and date.fromisoformat(str(best["ends"])) < today:
        return "own"
    return best.get("class", "unknown")
