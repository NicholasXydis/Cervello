import tomllib
import unittest
from pathlib import Path

from cervello import refs

FIXTURES = Path(__file__).parent / "fixtures" / "refs"


def case(tree: str) -> list[str]:
    with (FIXTURES / "cases.toml").open("rb") as handle:
        cases = tomllib.load(handle)["case"]
    return next(item for item in cases if item["tree"] == tree)["expect"]


def rendered(tree: str) -> list[str]:
    return [problem.render() for problem in refs.check(FIXTURES / tree)]


class RefsTest(unittest.TestCase):
    def test_T1_9_cross_reference_check_passes_real_sections(self):
        self.assertEqual(rendered("good"), case("good"))

    def test_T1_9_cross_reference_check_catches_planted_breaks(self):
        found = rendered("bad")
        expected = case("bad")
        self.assertEqual(len(found), len(expected), found)
        for want in expected:
            self.assertTrue(any(line.startswith(want) for line in found), f"{want} not in {found}")


if __name__ == "__main__":
    unittest.main()
