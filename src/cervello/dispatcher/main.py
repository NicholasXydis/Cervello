import json
import os
import sys
import time
from pathlib import Path

SRC = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(SRC))

from cervello.core.models import Layout
from cervello.core.paths import installed
from cervello.core.policy import load
from cervello.dispatcher import after_tool, helpers, prompt, session_start

ROUTES = {
    "SessionStart": session_start.run,
    "UserPromptSubmit": prompt.run,
    "PostToolUse": after_tool.run,
    "PostToolUseFailure": after_tool.run,
    "SubagentStart": helpers.run,
    "SubagentStop": helpers.run,
    "Stop": helpers.run,
}


def dispatch(event: dict, layout: Layout, policy: dict, env: dict, now: float) -> str:
    handler = ROUTES.get(event.get("hook_event_name", ""))
    return handler(event, layout, policy, env, now) if handler else ""


def report(error: Exception) -> None:
    try:
        log = installed().state / "dispatcher.log"
        log.parent.mkdir(parents=True, exist_ok=True)
        with log.open("a") as handle:
            handle.write(f"{time.time()} {error!r}\n")
    except Exception:
        print(f"cervello dispatcher error {error!r}", file=sys.stderr)


if __name__ == "__main__":
    try:
        output = dispatch(json.load(sys.stdin), installed(), load(SRC.parent / "policy"), dict(os.environ), time.time())
        if output:
            print(output)
    except Exception as error:
        report(error)
    raise SystemExit(0)
