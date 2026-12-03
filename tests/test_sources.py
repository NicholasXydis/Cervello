import io
import tomllib
from contextlib import redirect_stdout
import unittest
from pathlib import Path

from cervello import sources

FIXTURES = Path(__file__).parent / "fixtures" / "sources"


class SourcesTest(unittest.TestCase):
    def test_T1_8_a_quote_is_found_only_at_its_cited_page(self):
        text = (FIXTURES / "note.md").read_text()
        with (FIXTURES / "cases.toml").open("rb") as handle:
            cases = tomllib.load(handle)["case"]
        for item in cases:
            with self.subTest(item["quote"]):
                self.assertEqual(sources.find(text, item["quote"], item["page"]), item["found"])
                if "elsewhere" in item:
                    self.assertEqual(sources.locate(text, item["quote"]), item["elsewhere"])

    def test_T1_8_the_check_command_reports_a_wrong_page(self):
        with redirect_stdout(io.StringIO()) as output:
            code = sources.main(["check", str(FIXTURES / "note.md"), "1", "Retrieval practice works better than rereading"])
        self.assertEqual(code, 1)
        self.assertIn("it is on page 2", output.getvalue())


if __name__ == "__main__":
    unittest.main()
