import json
import re
from dataclasses import asdict
from pathlib import Path

from cervello.core.files import project_files, tree_hash
from cervello.core.models import Evidence, Layout
from cervello.dispatcher import helpers
from cervello.dispatcher.state import safe

EXIT = re.compile(r"Exit code (\d+)")


def exit_code(event: dict) -> int:
    if event.get("hook_event_name") != "PostToolUseFailure":
        return 0
    match = EXIT.search(event.get("error", ""))
    return int(match.group(1)) if match else 1


def record(event: dict, layout: Layout, now: float) -> None:
    root = Path(event.get("cwd", "."))
    session = event.get("session_id", "")
    evidence = Evidence(session=session, time=now, exit_code=exit_code(event), tree_hash=tree_hash(project_files(root), root))
    path = layout.state / "evidence" / f"{safe(session)}.jsonl"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a") as handle:
        handle.write(json.dumps({**asdict(evidence), "root": str(root)}) + "\n")


def run(event: dict, layout: Layout, policy: dict, env: dict, now: float) -> str:
    tool = event.get("tool_name")
    data = event.get("tool_input", {})
    if tool == "TaskStop" and event.get("hook_event_name") == "PostToolUse":
        helpers.release(layout, event.get("session_id", ""), data.get("task_id", ""))
    elif tool == "Bash" and data.get("command", "").strip() == "just check" and not data.get("run_in_background"):
        record(event, layout, now)
    return ""
