import io
import json
import tempfile
import time
import unittest
from contextlib import redirect_stdout
from datetime import date
from pathlib import Path

from cervello import cli, server, testing
from cervello.core.errors import CervelloError
from cervello.core.models import Layout
from cervello.core.policy import load

ROOT = Path(__file__).resolve().parents[1]
GUARD = load(ROOT / "policy")["guard"]


def quiet(action):
    with redirect_stdout(io.StringIO()) as output:
        code = action()
    return code, output.getvalue()


class CommandsTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        base = Path(self.temp.name)
        self.layout = Layout(home=base / "home", clone=base / "clone", vault=base / "vault", managed=base / "managed")
        (self.layout.clone / "private").mkdir(parents=True)

    def tearDown(self):
        self.temp.cleanup()

    def test_T1_6_server_runs_only_a_listed_check_with_the_restricted_key(self):
        (self.layout.clone / "private" / "registry.toml").write_text('[server]\nhost = "box.example"\n')
        argv = server.command(self.layout, GUARD, "uptime")
        self.assertEqual(argv[0], "ssh")
        self.assertIn(str(self.layout.secrets / "server_ro"), argv)
        self.assertEqual(argv[-2:], ["box.example", "uptime"])
        with self.assertRaises(CervelloError):
            server.command(self.layout, GUARD, "rm -rf /")

    def test_T1_6_server_needs_a_host(self):
        (self.layout.clone / "private" / "registry.toml").write_text("[repos]\n")
        with self.assertRaises(CervelloError):
            server.command(self.layout, GUARD, "disk")

    def test_status_lists_every_slice_one_id(self):
        text = testing.status({"G1": True, "T1.9": False}, {"T1.1": "pass"}, date(2026, 11, 12))
        self.assertIn("- G1 unit in cargo test", text)
        self.assertIn("- T1.9 unit fail", text)
        self.assertIn("- T1.1 unit not built, live pass", text)
        self.assertIn("- G12 unit in cargo test", text)

    def test_test_ids_come_from_test_names(self):
        self.assertEqual(testing.test_id("test_T1_9_import_direction"), "T1.9")
        self.assertEqual(testing.test_id("test_G10_fixture_cases"), "G10")
        self.assertIsNone(testing.test_id("test_plain"))

    def test_G6_cli_refuses_shortened_flags(self):
        with redirect_stdout(io.StringIO()), self.assertRaises(SystemExit):
            import contextlib
            with contextlib.redirect_stderr(io.StringIO()):
                cli.parser().parse_args(["test", "--liv"])

    def test_cli_knows_every_slice_one_verb(self):
        for verb in (["install"], ["rollback"], ["doctor"], ["test"], ["server", "disk"]):
            self.assertEqual(cli.parser().parse_args(verb).verb, verb[0])


if __name__ == "__main__":
    unittest.main()
