import tomllib
import unittest
from pathlib import Path

from cervello import structure

FIXTURES = Path(__file__).parent / "fixtures" / "structure"
LIMITS = {"lines": {"code_file": 300, "function": 50, "files": {}, "pack": 60}}


def case(check: str) -> dict:
    with (FIXTURES / "cases.toml").open("rb") as handle:
        cases = tomllib.load(handle)["case"]
    return next(item for item in cases if item["check"] == check)


class StructureTest(unittest.TestCase):
    def found(self, check: str) -> list[str]:
        item = case(check)
        root = FIXTURES / item["tree"]
        problems = structure.CHECKS[check](root, LIMITS)
        rendered = [problem.render() for problem in problems]
        for expected in item["expect"]:
            self.assertTrue(any(expected in line for line in rendered), f"{expected} not in {rendered}")
        return rendered

    def test_T1_9_import_direction_catches_a_planted_break(self):
        self.found("imports")

    def test_T1_9_line_limit_catches_a_planted_break(self):
        self.found("limits")

    def test_T1_9_map_check_catches_a_planted_break(self):
        self.found("map")

    def test_T1_9_map_check_skips_a_public_clone_without_the_map(self):
        self.assertEqual(structure.check_map(FIXTURES / "nomap", LIMITS), [])

    def test_R3_comment_check_catches_a_planted_comment(self):
        self.found("comments")


if __name__ == "__main__":
    unittest.main()
