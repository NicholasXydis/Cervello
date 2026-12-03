import json
import sys
from pathlib import Path

from cervello.core.models import Problem
from cervello.core.paths import expand
from cervello.core.policy import load

CLONE = Path(__file__).resolve().parents[2]
STORED = CLONE / "tests" / "fixtures" / "generate"
SAMPLE = {
    "home": "/Users/example",
    "clone": "/Users/example/cervello",
    "vault": "/Users/example/vault",
    "root": "/Library/Application Support/ClaudeCode/cervello",
    "release": "/Users/example/.cervello/releases/current",
}


def complete(values: dict[str, str]) -> dict[str, str]:
    return {**values, "python": f"{values['root']}/python/bin/python3"}


def rule_path(path: str) -> str:
    return "/" + path if path.startswith("/") else path


def read_target(path: str) -> str:
    return path if "*" in path else path + "/**"


def permissions(policy: dict, values: dict) -> dict:
    lists = policy["settings"]["lists"]
    perms = policy["settings"]["permissions"]
    deny = [f"Edit({rule_path(expand(path, values))})" for path in lists["protected"]]
    deny += [f"Read({rule_path(read_target(expand(path, values)))})" for path in lists["secrets"]]
    deny += [f"Read({rule_path(expand(path, values))})" for path in lists["secret_files"]]
    return {
        "deny": deny + perms["deny_extra"],
        "allow": perms["allow"],
        "additionalDirectories": [expand(path, values) for path in perms["additional_directories"]],
        "disableBypassPermissionsMode": perms["disable_bypass"],
        "defaultMode": perms["default_mode"],
    }


def sandbox(policy: dict, values: dict) -> dict:
    lists = policy["settings"]["lists"]
    box = policy["settings"]["sandbox"]
    return {
        "enabled": box["enabled"],
        "failIfUnavailable": box["fail_if_unavailable"],
        "allowUnsandboxedCommands": box["allow_unsandboxed_commands"],
        "excludedCommands": box["excluded_commands"],
        "filesystem": {
            "denyWrite": [expand(path, values) for path in lists["protected"]],
            "allowWrite": [expand(path, values) for path in box["allow_write"]],
            "denyRead": [expand(path, values) for path in lists["secrets"] + lists["secret_files"]],
        },
        "network": {
            "allowedDomains": box["allowed_domains"],
            "allowLocalBinding": box["allow_local_binding"],
            "strictAllowlist": box["strict_allowlist"],
        },
    }


def hooks(policy: dict, values: dict) -> dict:
    timing = policy["settings"]["hooks"]
    guard = {"type": "command", "command": f"{values['root']}/bin/cervello-guard", "args": [], "timeout": timing["guard_timeout"], "onFailure": "block"}
    dispatch = {"type": "command", "command": values["python"], "args": ["-I", f"{values['release']}/src/cervello/dispatcher/main.py"], "timeout": timing["dispatcher_timeout"]}
    wired = {"PreToolUse": [{"hooks": [guard]}]}
    for event in timing["dispatcher_events"]:
        wired[event] = [{"hooks": [dispatch]}]
    return wired


def managed(policy: dict, values: dict) -> dict:
    settings = policy["settings"]
    models = settings["models"]
    session = settings["session"]
    env = {name: expand(value, values) for name, value in settings["env"].items()}
    return {
        "permissions": permissions(policy, values),
        "allowManagedHooksOnly": session["allow_managed_hooks_only"],
        "sandbox": sandbox(policy, values),
        "forceLoginMethod": session["force_login_method"],
        "availableModels": models["available"],
        "model": models["default"],
        "modelSettings": {model: {"effortLevel": models["effort"][model]} for model in models["ids"]},
        "autoCompactWindow": session["auto_compact_window"],
        "env": {**env, "ANTHROPIC_DEFAULT_HAIKU_MODEL": models["small"]},
        "attribution": session["attribution"],
        "bashOutputMaxChars": session["bash_output_max_chars"],
        "hooks": hooks(policy, values),
        "statusLine": {"type": "command", "command": f"\"{values['python']}\" -I \"{values['release']}/src/cervello/statusline.py\""},
    }


def render(clone: Path, values: dict[str, str]) -> dict[str, str]:
    full = complete(values)
    policy = load(clone / "policy")
    return {
        "managed-settings.json": json.dumps(managed(policy, full), indent=2) + "\n",
        "CLAUDE.md": (clone / "rules" / "hard.md").read_text(),
        "user-CLAUDE.md": f"@{full['release']}/rules/working.md\n",
    }


def check(clone: Path, stored: Path) -> list[Problem]:
    problems = []
    for name, text in render(clone, SAMPLE).items():
        path = stored / name
        if not path.exists() or path.read_text() != text:
            problems.append(Problem(path.relative_to(clone).as_posix(), 1, "differs from the generated output, review the change and run just regenerate"))
    return problems


def write(clone: Path, stored: Path) -> None:
    stored.mkdir(parents=True, exist_ok=True)
    for name, text in render(clone, SAMPLE).items():
        (stored / name).write_text(text)


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    if "--write" in args:
        write(CLONE, STORED)
        return 0
    problems = check(CLONE, STORED)
    for problem in problems:
        print(problem.render())
    return 1 if problems else 0


if __name__ == "__main__":
    raise SystemExit(main())
