import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from cervello.core.files import atomic_write
from cervello.core.paths import installed


def reading(data: dict, now: float) -> dict:
    window = data.get("context_window") or {}
    limits = data.get("rate_limits") or {}
    found = {}
    if "used_percentage" in window:
        found["context_percent"] = window["used_percentage"]
        if "context_window_size" in window:
            found["context_tokens"] = int(window["context_window_size"] * window["used_percentage"] / 100)
    for key, label in (("five_hour", "five_hour_percent"), ("seven_day", "seven_day_percent")):
        if "used_percentage" in (limits.get(key) or {}):
            found[label] = limits[key]["used_percentage"]
    return {"time": now, **found} if found else {}


def line(found: dict, guarded: bool) -> str:
    parts = []
    for key, label in (("context_percent", "ctx"), ("five_hour_percent", "5h"), ("seven_day_percent", "7d")):
        if key in found:
            parts.append(f"{label} {round(found[key])}%")
    parts.append("guard on" if guarded else "guard off")
    return " | ".join(parts)


def main() -> int:
    data = json.load(sys.stdin)
    layout = installed()
    found = reading(data, time.time())
    if found:
        atomic_write(layout.state / "usage.json", json.dumps(found))
    print(line(found, (layout.cervello_root / "hashes.json").exists()))
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception:
        print("cervello status unavailable")
        raise SystemExit(0)
