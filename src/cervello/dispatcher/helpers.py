from cervello.core.models import Layout
from cervello.dispatcher.state import helpers_file, load_helpers, locked, save_helpers


def change(layout: Layout, session: str, edit) -> None:
    path = helpers_file(layout.state, session)
    with locked(path):
        data = load_helpers(path)
        edit(data)
        save_helpers(path, data)


def started(data: dict, agent: str) -> None:
    if agent not in data["seen"]:
        data["seen"].append(agent)
        if data["pending"]:
            data["pending"].pop(0)
    if agent not in data["running"]:
        data["running"].append(agent)


def stopped(data: dict, agent: str) -> None:
    if agent in data["running"]:
        data["running"].remove(agent)


def reconcile(data: dict, tasks: list) -> None:
    data["pending"] = []
    data["running"] = [task.get("id", "") for task in tasks if task.get("type") == "subagent" and task.get("status") == "running"]


def release(layout: Layout, session: str, task: str) -> None:
    change(layout, session, lambda data: stopped(data, task))


def clear_pending(layout: Layout, session: str) -> None:
    change(layout, session, lambda data: data.update(pending=[]))


def reset(layout: Layout, session: str) -> None:
    change(layout, session, lambda data: data.update(pending=[], running=[], seen=[]))


def run(event: dict, layout: Layout, policy: dict, env: dict, now: float) -> str:
    name, session = event.get("hook_event_name"), event.get("session_id", "")
    agent, kind = event.get("agent_id", ""), event.get("agent_type", "")
    if name == "SubagentStart" and kind:
        change(layout, session, lambda data: started(data, agent))
    elif name == "SubagentStop" and kind:
        change(layout, session, lambda data: stopped(data, agent))
    elif name == "Stop" and isinstance(event.get("background_tasks"), list):
        change(layout, session, lambda data: reconcile(data, event["background_tasks"]))
    return ""
