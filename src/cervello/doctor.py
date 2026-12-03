import os
import sqlite3
import subprocess
import time

from cervello.core import checks
from cervello.core.models import Layout, Problem
from cervello.core.paths import installed
from cervello.core.policy import load

TOKEN_DAYS = 90
WARN_DAYS = 14


def token(layout: Layout, now: float) -> list[Problem]:
    path = layout.secrets / "github"
    try:
        made = path.stat().st_mtime
    except FileNotFoundError:
        return [Problem(str(path), 1, "no read only GitHub token yet, cervello ci needs one from slice 2")]
    except PermissionError:
        return []
    left = TOKEN_DAYS - (now - made) / 86400
    return [Problem(str(path), 1, f"the GitHub token runs out in about {int(left)} days, make a new one")] if left < WARN_DAYS else []


def versions(tools: dict, runner) -> list[Problem]:
    problems = []
    for item in tools["tool"]:
        if item.get("source") != "installed" or not item.get("version"):
            continue
        command = "claude" if item["name"] == "claude-code" else item["name"]
        try:
            found = runner([command, "--version"], capture_output=True, text=True, timeout=20).stdout
        except (FileNotFoundError, subprocess.TimeoutExpired):
            found = ""
        if item["version"] not in found:
            problems.append(Problem("policy/tools.toml", 1, f"{item['name']} is not {item['version']}, run cervello upgrade or pin the new version"))
    return problems


def search_index() -> list[Problem]:
    options = " ".join(row[0] for row in sqlite3.connect(":memory:").execute("pragma compile_options"))
    return [] if "ENABLE_FTS5" in options else [Problem("python", 1, "SQLite has no full text search, cervello search will not work")]


def scanner(layout: Layout) -> list[Problem]:
    path = layout.cervello_root / "bin" / "betterleaks"
    return [] if path.exists() else [Problem(str(path), 1, "the secret scanner is missing, run cervello install")]


def run(layout: Layout | None = None, env: dict | None = None, now: float | None = None, runner=subprocess.run) -> int:
    layout = layout or installed()
    policy = load(layout.releases / "current" / "policy")
    found = checks.quick(layout, env if env is not None else dict(os.environ))
    found += token(layout, now or time.time()) + versions(policy["tools"], runner) + search_index() + scanner(layout)
    for problem in found:
        print(problem.render())
    if not found:
        print("cervello doctor found nothing to fix")
    return 1 if found else 0
