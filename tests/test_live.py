import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from cervello import live, live_cases, testing
from cervello.core.models import Layout


class LiveTest(unittest.TestCase):
    def test_every_live_slice_id_has_a_case(self):
        self.assertTrue(testing.LIVE <= set(live.CASES))

    def test_session_result_text_is_read_from_json(self):
        done = subprocess.CompletedProcess([], 0, stdout=json.dumps({"result": "all fine"}), stderr="")
        with mock.patch("subprocess.run", return_value=done):
            self.assertEqual(live_cases.claude("hi", Path("."), 1), "all fine")

    def test_direct_guard_call_uses_the_installed_guard(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            layout = Layout(home=base / "home", clone=base / "clone", vault=base / "vault", managed=base / "managed")
            program = layout.cervello_root / "bin" / "cervello-guard"
            program.parent.mkdir(parents=True)
            program.write_text('#!/bin/sh\ngrep -q crontab && echo \'{"permissionDecision": "deny"}\'\n')
            program.chmod(0o755)
            result = live_cases.guard_call(layout, base, "crontab -l")
            self.assertIn('"deny"', result.stdout)
            self.assertFalse(any((layout.state / "health").iterdir()))

    def test_cases_without_sudo_are_reported_as_not_run(self):
        self.assertEqual(live_cases.missing_guard(None, Path("."), {"sudo": False}), "not run, needs sudo")
        self.assertEqual(live_cases.off_switch(None, Path("."), {"sudo": False}), "not run, needs sudo")


if __name__ == "__main__":
    unittest.main()
