import unittest

from cervello import commits

CLEAN = "Add the guard fixtures\n\nOne file per step."
CREDITED = "Add the guard\n\nCo-Authored-By: Claude <noreply@anthropic.com>"
GENERATED = "Fix the parser\n\nGenerated with Claude Code"


class CommitsTest(unittest.TestCase):
    def test_R4_credit_lines_are_caught(self):
        self.assertEqual(commits.credited(CLEAN), [])
        self.assertEqual(len(commits.credited(CREDITED)), 1)
        self.assertEqual(len(commits.credited(GENERATED)), 1)


if __name__ == "__main__":
    unittest.main()
