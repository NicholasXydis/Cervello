import re
import sys
from pathlib import Path

from cervello.core.models import Problem

CLONE = Path(__file__).resolve().parents[2]
DOCS = {"plan": "docs/PLAN.md", "catalog": "docs/CATALOG.md"}
READERS = {"docs/PLAN.md": "plan", "docs/CATALOG.md": "catalog", "AGENTS.md": "", "README.md": ""}
HEADING = re.compile(r"^## (\d+)\. ", re.MULTILINE)
REFERENCE = re.compile(r"\b[Ss]ections? (\d+(?:(?:, | and )\d+)*)(?: of (?:`docs/(PLAN|CATALOG)\.md`|the (plan|catalog)))?")


def headings(root: Path, relative: str) -> set[str]:
    return set(HEADING.findall((root / relative).read_text()))


def line_problems(relative: str, number: int, line: str, own: str, known: dict) -> list[Problem]:
    problems = []
    for listed, upper, lower in REFERENCE.findall(line):
        kind = (upper or lower).lower() or own
        if not kind:
            continue
        for section in re.findall(r"\d+", listed):
            if section not in known[kind]:
                problems.append(Problem(relative, number, f"{kind} section {section} does not exist, fix the reference"))
    return problems


def check(root: Path) -> list[Problem]:
    if not all((root / relative).exists() for relative in DOCS.values()):
        return []
    known = {kind: headings(root, relative) for kind, relative in DOCS.items()}
    problems = []
    for relative, own in READERS.items():
        path = root / relative
        if path.exists():
            for number, line in enumerate(path.read_text().splitlines(), 1):
                problems.extend(line_problems(relative, number, line, own, known))
    return problems


def main(argv: list[str]) -> int:
    found = check(Path(argv[0]) if argv else CLONE)
    for problem in found:
        print(problem.render())
    return 1 if found else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
