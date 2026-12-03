import subprocess

from cervello.core.errors import CervelloError
from cervello.core.files import read_toml
from cervello.core.models import Layout
from cervello.core.paths import installed
from cervello.core.policy import load


def command(layout: Layout, guard: dict, check: str) -> list[str]:
    allowed = guard["server"]["checks"]
    if check not in allowed:
        raise CervelloError(f"{check} is not a server check. Choose {', '.join(allowed[:-1])} or {allowed[-1]}")
    host = read_toml(layout.clone / "private" / "registry.toml").get("server", {}).get("host", "")
    if not host:
        raise CervelloError("private/registry.toml:1 has no server host, run cervello install to add one")
    key = layout.secrets / "server_ro"
    return ["ssh", "-i", str(key), "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes", host, check]


def run(check: str, layout: Layout | None = None, runner=subprocess.run) -> int:
    layout = layout or installed()
    guard = load(layout.releases / "current" / "policy")["guard"]
    return runner(command(layout, guard, check)).returncode
