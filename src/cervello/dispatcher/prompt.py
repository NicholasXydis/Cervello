import json

from cervello.core.models import Layout
from cervello.dispatcher import helpers
from cervello.dispatcher.state import safe


def context_tokens(layout: Layout) -> int:
    path = layout.state / "usage.json"
    if not path.exists():
        return 0
    return int(json.loads(path.read_text()).get("context_tokens", 0))


def run(event: dict, layout: Layout, policy: dict, env: dict, now: float) -> str:
    session = event.get("session_id", "")
    helpers.clear_pending(layout, session)
    tokens, limit = context_tokens(layout), policy["limits"]["context"]["nudge_tokens"]
    marker = layout.state / "nudged" / safe(session)
    if tokens <= limit or marker.exists():
        return ""
    marker.parent.mkdir(parents=True, exist_ok=True)
    marker.write_text(str(tokens))
    return json.dumps({"systemMessage": f"Context is at {tokens} tokens, past your nudge size of {limit}. Run /handoff before you clear or compact."})
