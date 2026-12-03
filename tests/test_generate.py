import json
import unittest

from cervello import generate
from cervello.core.paths import expand
from cervello.core.policy import load


class GenerateTest(unittest.TestCase):
    def setUp(self):
        self.output = generate.render(generate.CLONE, generate.SAMPLE)
        self.settings = json.loads(self.output["managed-settings.json"])
        self.policy = load(generate.CLONE / "policy")
        self.values = generate.complete(generate.SAMPLE)

    def test_generated_files_match_stored_copies(self):
        self.assertEqual(generate.check(generate.CLONE, generate.STORED), [])

    def test_protected_list_feeds_edit_rules_and_sandbox(self):
        for path in self.policy["settings"]["lists"]["protected"]:
            full = expand(path, self.values)
            self.assertIn(f"Edit({generate.rule_path(full)})", self.settings["permissions"]["deny"])
            self.assertIn(full, self.settings["sandbox"]["filesystem"]["denyWrite"])

    def test_secrets_list_feeds_read_rules_and_sandbox(self):
        for path in self.policy["settings"]["lists"]["secrets"]:
            full = expand(path, self.values)
            self.assertIn(f"Read({generate.rule_path(generate.read_target(full))})", self.settings["permissions"]["deny"])
            self.assertIn(full, self.settings["sandbox"]["filesystem"]["denyRead"])

    def test_secret_files_are_denied_as_files(self):
        for path in self.policy["settings"]["lists"]["secret_files"]:
            full = expand(path, self.values)
            self.assertIn(f"Read({generate.rule_path(full)})", self.settings["permissions"]["deny"])
            self.assertIn(full, self.settings["sandbox"]["filesystem"]["denyRead"])

    def test_every_env_file_is_a_secret_anywhere_on_the_disk(self):
        self.assertIn("Read(//**/.env)", self.settings["permissions"]["deny"])
        self.assertIn("Read(//**/.env.*)", self.settings["permissions"]["deny"])
        self.assertIn("/**/.env.*", self.settings["sandbox"]["filesystem"]["denyRead"])

    def sites(self):
        return [site for group in self.policy["sites"].values() for site in group]

    def test_documentation_sites_stay_out_of_the_rules_and_the_command_network(self):
        allow = self.settings["permissions"]["allow"]
        self.assertFalse([rule for rule in allow if rule.startswith("WebFetch")])
        downloads = self.policy["settings"]["sandbox"]["allowed_domains"]
        self.assertEqual(self.settings["sandbox"]["network"]["allowedDomains"], downloads)

    def test_commands_cannot_reach_the_github_api(self):
        network = self.settings["sandbox"]["network"]["allowedDomains"]
        self.assertNotIn("api.github.com", network)
        self.assertIn("github.com", network)
        self.assertIn("release-assets.githubusercontent.com", network)

    def test_settings_follow_section_11_of_the_plan(self):
        self.assertEqual(self.settings["permissions"]["defaultMode"], "auto")
        self.assertIn("Agent(claude-code-guide)", self.settings["permissions"]["deny"])
        self.assertIn("cervello compute *", self.settings["sandbox"]["excludedCommands"])
        self.assertNotIn("autoMemoryEnabled", self.settings)
        effort = {model: value["effortLevel"] for model, value in self.settings["modelSettings"].items()}
        self.assertEqual(effort["claude-sonnet-5-5"], "medium")
        self.assertEqual(effort["claude-opus-5-5"], "high")

    def test_web_search_runs_without_a_prompt(self):
        self.assertIn("WebSearch", self.settings["permissions"]["allow"])

    def test_documentation_sites_are_plain_unique_host_names(self):
        listed = self.sites()
        self.assertEqual(len(listed), len(set(listed)))
        for site in listed:
            self.assertRegex(site, r"^[a-z0-9-]+(\.[a-z0-9-]+)+$")

    def test_telemetry_and_error_reports_are_off(self):
        self.assertEqual(self.settings["env"]["DISABLE_TELEMETRY"], "1")
        self.assertEqual(self.settings["env"]["DISABLE_ERROR_REPORTING"], "1")

    def test_R5_haiku_points_to_sonnet_and_is_denied(self):
        self.assertIn("sonnet", self.settings["env"]["ANTHROPIC_DEFAULT_HAIKU_MODEL"])
        self.assertIn("Agent(model:haiku)", self.settings["permissions"]["deny"])
        self.assertNotIn("haiku", " ".join(self.settings["availableModels"]))

    def test_every_hook_runs_its_program_directly_so_spaces_in_paths_hold(self):
        for entries in self.settings["hooks"].values():
            for hook in entries[0]["hooks"]:
                self.assertIsInstance(hook.get("args"), list, hook["command"])

    def test_T1_3_guard_hook_blocks_when_it_fails(self):
        guard = self.settings["hooks"]["PreToolUse"][0]["hooks"][0]
        self.assertEqual(guard["onFailure"], "block")
        self.assertLessEqual(guard["timeout"], 10)

    def test_C14_network_list_is_strict(self):
        self.assertTrue(self.settings["sandbox"]["network"]["strictAllowlist"])
        self.assertFalse(self.settings["sandbox"]["allowUnsandboxedCommands"])


if __name__ == "__main__":
    unittest.main()
