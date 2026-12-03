import sys
from pathlib import Path

from cervello import generate, refs, structure, style
from cervello.core.policy import load

CLONE = Path(__file__).resolve().parents[2]


def problems(root: Path) -> list:
    limits = load(root / "policy")["limits"]
    found = structure.run(root, limits) + style.check_style(root, limits)
    return found + generate.check(root, root / "tests" / "fixtures" / "generate") + refs.check(root)


def main(argv: list[str] | None = None) -> int:
    root = Path(argv[0]) if argv else CLONE
    found = problems(root)
    for problem in found:
        print(problem.render())
    return 1 if found else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
