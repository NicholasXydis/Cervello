import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from cervello.core.models import Layout
from cervello.core.policy import load
from cervello.dispatcher.main import dispatch
from cervello.dispatcher.state import add_pending, helper_count

ROOT = Path(__file__).resolve().parents[1]


def fake_layout(base: Path) -> Layout:
    layout = Layout(home=base / "home", clone=base / "clone", vault=base / "vault", managed=base / "managed")
    layout.cervello_root.mkdir(parents=True)
    guard = layout.cervello_root / "guard.sh"
    guard.write_text("#!/bin/sh\n")
    (layout.cervello_root / "hashes.json").write_text(json.dumps({"guard.sh": hashlib.sha256(guard.read_bytes()).hexdigest()}))
    (layout.managed / "managed-settings.json").write_text(json.dumps({"sandbox": {"enabled": True, "failIfUnavailable": True}}))
    (layout.clone / "private").mkdir(parents=True)
    (layout.clone / "private" / "registry.toml").write_text(f'[repos.proj]\npath = "{base / "proj"}"\nclass = "own"\ncomments = "none"\n')
    (layout.vault / "Projects" / "proj").mkdir(parents=True)
    (layout.vault / "Projects" / "proj" / "handoff.md").write_text("Goal ship the parser\nNext write the tests\n")
    (base / "proj").mkdir()
    (base / "proj" / "app.py").write_text("print(1)\n")
    return layout


class DispatcherTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.base = Path(self.temp.name)
        self.layout = fake_layout(self.base)
        self.policy = load(ROOT / "policy")

    def tearDown(self):
        self.temp.cleanup()

    def send(self, event: dict, env: dict | None = None) -> str:
        full = {"session_id": "s1", "cwd": str(self.base / "proj"), **event}
        return dispatch(full, self.layout, self.policy, env or {}, 1000.0)

    def test_T1_7_session_start_marks_health_and_shows_the_handoff(self):
        output = self.send({"hook_event_name": "SessionStart", "source": "startup"})
        self.assertIn("Project proj, class own", output)
        self.assertIn("Next write the tests", output)
        self.assertTrue((self.layout.state / "health" / "s1").exists())

    def test_T1_2_session_start_refuses_an_api_key(self):
        output = self.send({"hook_event_name": "SessionStart"}, {"ANTHROPIC_API_KEY": "sk-test"})
        self.assertIn("start check failed", output)
        self.assertFalse((self.layout.state / "health" / "s1").exists())

    def test_session_start_refuses_a_changed_guard(self):
        (self.layout.cervello_root / "guard.sh").write_text("#!/bin/sh\nexit 0\n")
        self.assertIn("changed since install", self.send({"hook_event_name": "SessionStart"}))

    def test_evidence_is_recorded_only_for_just_check(self):
        self.send({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_input": {"command": "just check"}})
        self.send({"hook_event_name": "PostToolUseFailure", "tool_name": "Bash", "tool_input": {"command": "just check"}, "error": "Exit code 1\nfailed"})
        self.send({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_input": {"command": "just test"}})
        lines = (self.layout.state / "evidence" / "s1.jsonl").read_text().splitlines()
        self.assertEqual([json.loads(line)["exit_code"] for line in lines], [0, 1])

    def test_handoff_nudge_appears_once_past_the_size(self):
        self.layout.state.mkdir(parents=True, exist_ok=True)
        (self.layout.state / "usage.json").write_text(json.dumps({"context_tokens": 900000}))
        first = self.send({"hook_event_name": "UserPromptSubmit", "prompt": "next"})
        self.assertIn("/handoff", json.loads(first)["systemMessage"])
        self.assertEqual(self.send({"hook_event_name": "UserPromptSubmit", "prompt": "again"}), "")

    def test_C1_compaction_keeps_the_helper_count(self):
        add_pending(self.layout.state, "s1", "tool1")
        self.send({"hook_event_name": "SessionStart", "source": "compact"})
        self.assertEqual(helper_count(self.layout.state, "s1"), 1)
        self.send({"hook_event_name": "SessionStart", "source": "startup"})
        self.assertEqual(helper_count(self.layout.state, "s1"), 0)

    def test_a_background_check_records_nothing(self):
        self.send({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_input": {"command": "just check", "run_in_background": True}})
        self.assertFalse((self.layout.state / "evidence" / "s1.jsonl").exists())

    def test_C1_helper_count_follows_start_stop_and_the_turn_end(self):
        state = self.layout.state
        for number in range(3):
            add_pending(state, "s1", f"tool{number}")
        for agent in ("a1", "a2", "a3"):
            self.send({"hook_event_name": "SubagentStart", "agent_id": agent, "agent_type": "helper"})
        self.assertEqual(helper_count(state, "s1"), 3)
        self.send({"hook_event_name": "SubagentStop", "agent_id": "a1", "agent_type": "helper"})
        self.send({"hook_event_name": "Stop", "background_tasks": [{"id": "a2", "type": "subagent", "status": "running"}, {"id": "x", "type": "shell", "status": "running"}]})
        self.assertEqual(helper_count(state, "s1"), 1)
        self.send({"hook_event_name": "PostToolUse", "tool_name": "TaskStop", "tool_input": {"task_id": "a2"}})
        self.assertEqual(helper_count(state, "s1"), 0)


if __name__ == "__main__":
    unittest.main()
