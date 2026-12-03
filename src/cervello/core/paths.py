import platform
from pathlib import Path

from cervello.core.files import read_toml
from cervello.core.models import Layout

MANAGED = {"Darwin": Path("/Library/Application Support/ClaudeCode"), "Linux": Path("/etc/claude-code")}


def managed_dir(system: str | None = None) -> Path:
    return MANAGED.get(system or platform.system(), MANAGED["Linux"])


def layout(home: Path, clone: Path, vault: Path, managed: Path | None = None) -> Layout:
    return Layout(home=home, clone=clone, vault=vault, managed=managed or managed_dir())


def expand(value: str, values: dict[str, str]) -> str:
    text = value
    if text.startswith("~/"):
        text = "{home}/" + text[2:]
    for key, inner in values.items():
        text = text.replace("{" + key + "}", inner)
    return text


def installed(managed: Path | None = None) -> Layout:
    folder = managed or managed_dir()
    record = read_toml(folder / "cervello" / "install.toml")
    return Layout(home=Path(record["home"]), clone=Path(record["clone"]), vault=Path(record["vault"]), managed=folder)
