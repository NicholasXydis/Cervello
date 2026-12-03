import argparse
import sys

from cervello import server, testing
from cervello.core.errors import CervelloError


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(prog="cervello", allow_abbrev=False)
    verbs = root.add_subparsers(dest="verb", required=True)
    test = verbs.add_parser("test", allow_abbrev=False, help="run the safety tests and write docs/STATUS.md")
    test.add_argument("--live", action="store_true", help="add the sandbox probes and a scripted session")
    check = verbs.add_parser("server", allow_abbrev=False, help="run one read only check on your server")
    check.add_argument("check")
    return root


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_args(sys.argv[1:] if argv is None else argv)
    actions = {
        "test": lambda: testing.run(live=args.live),
        "server": lambda: server.run(args.check),
    }
    try:
        return actions[args.verb]()
    except CervelloError as error:
        print(error)
        return 1
