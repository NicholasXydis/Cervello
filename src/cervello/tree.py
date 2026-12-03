from pathlib import Path

SKIP_DIRS = {".git", ".claude", ".github", ".live", "private", "__pycache__", ".cache", "node_modules", ".venv", "build", "dist", "target"}
SKIP_PREFIXES = ("tests/fixtures/",)


def skipped(relative: str) -> bool:
    parts = relative.split("/")
    if any(part in SKIP_DIRS or part.endswith(".egg-info") for part in parts):
        return True
    return any(relative.startswith(prefix) for prefix in SKIP_PREFIXES)


def files(root: Path) -> list[str]:
    found = []
    for path in sorted(root.rglob("*")):
        relative = path.relative_to(root).as_posix()
        if path.is_file() and not skipped(relative) and not path.name.startswith("."):
            found.append(relative)
    return found


def folders(root: Path) -> list[str]:
    found = []
    for path in sorted(root.rglob("*")):
        relative = path.relative_to(root).as_posix()
        if path.is_dir() and not skipped(relative + "/") and not path.name.startswith("."):
            found.append(relative + "/")
    return found
