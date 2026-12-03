import json
import shutil
import subprocess
from pathlib import Path

from cervello import live_cases
from cervello.core.files import atomic_write
from cervello.core.models import Layout
from cervello.core.paths import installed

CASES = {
    "T1.1": live_cases.git_writes,
    "T1.2": live_cases.secrets,
    "T1.3": live_cases.missing_guard,
    "T1.4": live_cases.off_switch,
    "T1.5": live_cases.rollback,
    "T1.6": live_cases.server_check,
    "T1.7": live_cases.handoff,
    "S1": live_cases.sandbox,
}


def workspace(layout: Layout) -> Path:
    base = layout.clone / ".live"
    shutil.rmtree(base, ignore_errors=True)
    base.mkdir()
    return base


def sudo_ready() -> bool:
    print("Some live tests need sudo for a moment. Enter your password if asked.")
    return subprocess.run(["sudo", "-v"]).returncode == 0


def run(output: Path, layout: Layout | None = None) -> dict:
    layout = layout or installed()
    base = workspace(layout)
    tools = {"sudo": sudo_ready()}
    results = {}
    for name, case in CASES.items():
        print(f"{name} running")
        try:
            results[name] = case(layout, base, tools)
        except Exception as error:
            results[name] = f"fail {error!r}"
        print(f"{name} {results[name]}")
    atomic_write(output, json.dumps(results, indent=2) + "\n")
    shutil.rmtree(base, ignore_errors=True)
    return results
