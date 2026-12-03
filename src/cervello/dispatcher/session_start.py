import json
from datetime import date
from pathlib import Path

from cervello.core import checks
from cervello.core.files import atomic_write, read_toml
from cervello.core.models import Layout
from cervello.dispatcher import helpers
from cervello.dispatcher.state import repo_class, safe

HANDOFF_LINES = 40
LARGE_BYTES = 5_000_000
OLD_SECONDS = 2 * 86400


def project_name(layout: Layout, cwd: str) -> str:
    registry = layout.clone / "private" / "registry.toml"
    repos = read_toml(registry).get("repos", {}) if registry.exists() else {}
    matches = [(len(entry["path"]), name) for name, entry in repos.items() if cwd == entry.get("path") or cwd.startswith(entry.get("path", "\0").rstrip("/") + "/")]
    return max(matches)[1] if matches else Path(cwd).name


def handoff(layout: Layout, name: str) -> str:
    path = layout.vault / "Projects" / name / "handoff.md"
    if not path.exists():
        return ""
    return "\n".join(path.read_text().splitlines()[:HANDOFF_LINES])


def resume_warning(event: dict, now: float) -> str:
    transcript = Path(event.get("transcript_path", ""))
    if event.get("source") != "resume" or not transcript.is_file():
        return ""
    info = transcript.stat()
    if info.st_size > LARGE_BYTES and now - info.st_mtime > OLD_SECONDS:
        return "This resumed session is large and old. A fresh session with /handoff costs less."
    return ""


def release_id(layout: Layout) -> str:
    current = layout.releases / "current"
    return current.resolve().name if current.exists() else "none"


def run(event: dict, layout: Layout, policy: dict, env: dict, now: float) -> str:
    session = event.get("session_id", "")
    health = layout.state / "health" / safe(session)
    if event.get("source", "startup") == "startup":
        helpers.reset(layout, session)
    problems = checks.quick(layout, env)
    if problems:
        health.unlink(missing_ok=True)
        found = " ".join(problem.render() for problem in problems[:5])
        return f"Cervello start check failed. {found} Fix the cause and start a new session."
    atomic_write(health, json.dumps({"session": session, "time": now, "release": release_id(layout)}))
    cwd = event.get("cwd", "")
    name = project_name(layout, cwd)
    kind = repo_class(layout.clone / "private" / "registry.toml", cwd, date.fromtimestamp(now))
    lines = [f"Cervello is on. Project {name}, class {kind}."]
    notes = handoff(layout, name)
    if notes:
        lines += ["Handoff from the last session", notes]
    warning = resume_warning(event, now)
    return "\n".join(lines + ([warning] if warning else []))
