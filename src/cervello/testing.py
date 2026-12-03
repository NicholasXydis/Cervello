import json
import re
import unittest
from datetime import date
from pathlib import Path

from cervello.core.files import atomic_write

CLONE = Path(__file__).resolve().parents[2]
SLICE = [f"G{number}" for number in range(1, 13)] + [f"T1.{number}" for number in range(1, 10)]
LIVE = {"T1.1", "T1.2", "T1.3", "T1.4", "T1.5", "T1.6", "T1.7"}
NAME = re.compile(r"test_([GTRC]\d+(?:_\d+)?)_")


def test_id(name: str) -> str | None:
    match = NAME.search(name)
    return match.group(1).replace("_", ".") if match else None


class Outcomes(unittest.TestResult):
    def __init__(self):
        super().__init__()
        self.by_id = {}

    def mark(self, test, passed: bool) -> None:
        found = test_id(test.id().split(".")[-1])
        if found:
            self.by_id[found] = self.by_id.get(found, True) and passed

    def addSuccess(self, test):
        super().addSuccess(test)
        self.mark(test, True)

    def addFailure(self, test, err):
        super().addFailure(test, err)
        self.mark(test, False)

    def addError(self, test, err):
        super().addError(test, err)
        self.mark(test, False)

    def addSubTest(self, test, subtest, err):
        super().addSubTest(test, subtest, err)
        if err is not None:
            self.mark(test, False)


def unit(tests: Path) -> Outcomes:
    suite = unittest.TestLoader().discover(str(tests), top_level_dir=str(tests.parent))
    result = Outcomes()
    suite.run(result)
    return result


def state_of(by_id: dict, found: str) -> str:
    if found.startswith("G"):
        return "in cargo test"
    if found not in by_id:
        return "not built"
    return "pass" if by_id[found] else "fail"


def status(by_id: dict, live: dict, today: date) -> str:
    lines = ["# Status", "", f"Written by cervello test on {today}. Live results come only from cervello test --live in your own terminal.", "", "## Slice 1", ""]
    for found in SLICE:
        extra = f", live {live.get(found, 'not run')}" if found in LIVE else ""
        lines.append(f"- {found} unit {state_of(by_id, found)}{extra}")
    others = sorted(key for key in by_id if key not in SLICE)
    lines += ["", "## Other checks", ""] + [f"- {found} {state_of(by_id, found)}" for found in others]
    return "\n".join(lines) + "\n"


def failures(result: Outcomes) -> list[str]:
    return [f"{test.id()} {trace.strip().splitlines()[-1]}" for test, trace in result.failures + result.errors]


def saved_live(path: Path) -> dict:
    return json.loads(path.read_text()) if path.exists() else {}


def run(live: bool = False, clone: Path | None = None, live_file: Path | None = None) -> int:
    root = clone or CLONE
    result = unit(root / "tests")
    path = live_file or Path.home() / ".cervello" / "state" / "live.json"
    results = saved_live(path)
    if live:
        from cervello import live as harness
        results = harness.run(path)
    for line in failures(result):
        print(line)
    if (root / "docs").is_dir() and (root / "policy").is_dir():
        atomic_write(root / "docs" / "STATUS.md", status(result.by_id, results, date.today()))
    live_ok = not live or all(value == "pass" for value in results.values())
    return 0 if result.wasSuccessful() and live_ok else 1
