import tomllib
import unittest
from pathlib import Path

from cervello import style

FIXTURES = Path(__file__).parent / "fixtures" / "style"


class StyleTest(unittest.TestCase):
    def test_R10_style_flags_colons_semicolons_and_dashes(self):
        with (FIXTURES / "cases.toml").open("rb") as handle:
            item = tomllib.load(handle)["case"][0]
        problems = style.check_file(FIXTURES, item["file"])
        rendered = [problem.render() for problem in problems]
        for expected in item["expect"]:
            self.assertTrue(any(line.startswith(expected) for line in rendered), f"{expected} not in {rendered}")
        flagged = {problem.line for problem in problems}
        self.assertFalse(flagged & set(item["clean_lines"]), rendered)


if __name__ == "__main__":
    unittest.main()
