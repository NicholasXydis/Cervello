import difflib
import json
import shlex
import shutil
from pathlib import Path

from cervello.core.checks import file_hash

TOP = ("managed-settings.json", "CLAUDE.md")
TEXT_FOLDERS = ("policy",)
TEXT_FILES = ("install.toml",)


def hashed(root: Path) -> dict[str, str]:
    files = [path for folder in ("policy", "bin") for path in sorted((root / folder).rglob("*")) if path.is_file()]
    files += [root / "install.toml", root / "python" / "bin" / "python3"]
    return {path.relative_to(root).as_posix(): file_hash(path) for path in files if path.exists()}


def stage(staging: Path, sources: dict, values: dict, rendered: dict) -> Path:
    tree = staging / "protected"
    shutil.rmtree(tree, ignore_errors=True)
    root = tree / "cervello"
    shutil.copytree(sources["python"], root / "python", symlinks=True)
    (root / "policy").mkdir()
    for name in ("settings.toml", "sites.toml", "guard.toml"):
        shutil.copy(sources["policy"] / name, root / "policy" / name)
    (root / "bin").mkdir()
    shutil.copy(sources["scanner"], root / "bin" / "betterleaks")
    shutil.copy(sources["guard"], root / "bin" / "cervello-guard")
    (root / "bin" / "cervello-guard").chmod(0o755)
    lines = [f'{key} = "{values[key]}"' for key in ("home", "clone", "vault")]
    (root / "install.toml").write_text("\n".join(lines) + "\n")
    (root / "version").write_text(values["release_id"] + "\n")
    (root / "hashes.json").write_text(json.dumps(hashed(root), indent=2) + "\n")
    (tree / "managed-settings.json").write_text(rendered["managed-settings.json"])
    (tree / "CLAUDE.md").write_text(rendered["CLAUDE.md"])
    return tree


def text_names(tree: Path) -> list[str]:
    names = list(TOP) + [f"cervello/{name}" for name in TEXT_FILES]
    for folder in TEXT_FOLDERS:
        names += sorted(f"cervello/{path.relative_to(tree / 'cervello').as_posix()}" for path in (tree / "cervello" / folder).rglob("*") if path.is_file())
    return names


def changes(tree: Path, managed: Path) -> list[str]:
    found = []
    for name in text_names(tree):
        new, old = tree / name, managed / name
        before = old.read_text().splitlines(keepends=True) if old.exists() else []
        after = new.read_text().splitlines(keepends=True)
        found.extend(difflib.unified_diff(before, after, f"installed {name}", f"new {name}"))
    old_hashes = managed / "cervello" / "hashes.json"
    before = json.loads(old_hashes.read_text()) if old_hashes.exists() else {}
    after = json.loads((tree / "cervello" / "hashes.json").read_text())
    for name in sorted(set(before) | set(after)):
        if before.get(name) != after.get(name) and not name.startswith(TEXT_FOLDERS):
            found.append(f"binary file cervello/{name} changed\n")
    return found


def apply_script(tree: Path, managed: Path, owner: str | None) -> str:
    target, new, old = (shlex.quote(str(path)) for path in (managed / "cervello", managed / "cervello.new", managed / "cervello.prev"))
    steps = [
        "set -e",
        f"mkdir -p {shlex.quote(str(managed))}",
        f"rm -rf {new}",
        f"cp -R {shlex.quote(str(tree / 'cervello'))} {new}",
        f"if [ -d {target} ]; then rm -rf {old}; mv {target} {old}; fi",
        f"mv {new} {target}",
    ]
    for name in ("managed-settings.json", "CLAUDE.md"):
        destination = shlex.quote(str(managed / name))
        steps.append(f"if [ -f {destination} ]; then cp {destination} {destination}.prev; fi")
        steps.append(f"cp {shlex.quote(str(tree / name))} {destination}")
    if owner:
        steps.append(f"chown -R {owner} {target} {shlex.quote(str(managed / 'managed-settings.json'))} {shlex.quote(str(managed / 'CLAUDE.md'))}")
        steps.append(f"chmod -R go-w {target}")
    return "\n".join(steps)


def rollback_script(managed: Path) -> str:
    target, old, broken = (shlex.quote(str(path)) for path in (managed / "cervello", managed / "cervello.prev", managed / "cervello.broken"))
    steps = ["set -e", f"[ -d {old} ]", f"rm -rf {broken}", f"mv {target} {broken}", f"mv {old} {target}", f"mv {broken} {old}"]
    for name in ("managed-settings.json", "CLAUDE.md"):
        current, previous = shlex.quote(str(managed / name)), shlex.quote(str(managed / f"{name}.prev"))
        steps.append(f"if [ -f {previous} ]; then cp {current} {current}.swap; mv {previous} {current}; mv {current}.swap {previous}; fi")
    return "\n".join(steps)
