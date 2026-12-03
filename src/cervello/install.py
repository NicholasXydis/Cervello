import os
import shutil
import subprocess
from pathlib import Path

from cervello import generate, protected, tools
from cervello.core.errors import CervelloError
from cervello.core.files import read_toml, tree_hash
from cervello.core.models import Layout
from cervello.core.paths import installed, managed_dir
from cervello.core.policy import load

PARTS = ("src", "policy", "rules", "skills", "agents", "starter", "tests", "pyproject.toml")
SKIP = shutil.ignore_patterns("__pycache__", "*.pyc", ".DS_Store")
OWNER = "root:wheel"
MARKER = ".cervello"


def ask(question: str, default: str) -> str:
    answer = input(f"{question} [{default}] ").strip()
    return answer or default


def sudo(script: str) -> None:
    subprocess.run(["sudo", "/bin/sh", "-c", script], check=True)


def tool_install(release: Path) -> None:
    subprocess.run(["uv", "tool", "install", "--force", "--reinstall", str(release)], check=True, capture_output=True, text=True)


def release_files(clone: Path) -> list[Path]:
    found = []
    for part in PARTS:
        path = clone / part
        candidates = path.rglob("*") if path.is_dir() else [path]
        found.extend(item for item in candidates if item.is_file() and "__pycache__" not in item.parts)
    return found


def switch(link: Path, target: Path) -> None:
    temp = link.with_name(link.name + ".new")
    temp.unlink(missing_ok=True)
    temp.symlink_to(target)
    os.replace(temp, link)


def place_release(clone: Path, layout: Layout) -> Path:
    name = tree_hash(release_files(clone), clone)[:12]
    target = layout.releases / name
    if not target.exists():
        temp = layout.releases / f".{name}.tmp"
        shutil.rmtree(temp, ignore_errors=True)
        temp.mkdir(parents=True)
        for part in PARTS:
            source = clone / part
            if source.is_dir():
                shutil.copytree(source, temp / part, ignore=SKIP)
            elif source.exists():
                shutil.copy(source, temp / part)
        os.replace(temp, target)
    return target


def activate(layout: Layout, target: Path) -> None:
    current = layout.releases / "current"
    if current.exists() and current.resolve() != target:
        (layout.releases / "previous").write_text(str(current.resolve()))
    switch(current, target)


def private_setup(clone: Path, home: Path, question=ask) -> dict:
    private = clone / "private"
    config = private / "config.toml"
    if config.exists():
        return read_toml(config)
    if not private.exists():
        shutil.copytree(clone / "starter", private, ignore=shutil.ignore_patterns("vault"))
        with (private / "registry.toml").open("a") as handle:
            handle.write(f'\n[repos.cervello]\npath = "{clone}"\nclass = "own"\ncomments = "none"\n')
    vault = question("Path of your Obsidian vault", str(home / "Documents" / "Cervello"))
    host = question("Server host for cervello server, leave empty for none", "")
    comments = question("Default comment policy, none or allowed or required", "none")
    config.write_text(f'vault = "{vault}"\ncomments = "{comments}"\n')
    if host:
        with (private / "registry.toml").open("a") as handle:
            handle.write(f'\n[server]\nhost = "{host}"\n')
    vault_path = Path(vault).expanduser()
    if not vault_path.exists():
        shutil.copytree(clone / "starter" / "vault", vault_path)
    return read_toml(config)


def user_layer(layout: Layout, release: Path, rendered: dict) -> None:
    claude = layout.home / ".claude"
    claude.mkdir(parents=True, exist_ok=True)
    memory = claude / "CLAUDE.md"
    ours = rendered["user-CLAUDE.md"]
    existing = memory.read_text() if memory.exists() else ""
    if ".cervello/releases" not in existing:
        memory.write_text(ours + ("\n" + existing if existing else ""))
    for skill in sorted(path for path in (release / "skills").iterdir() if path.is_dir()):
        target = claude / "skills" / skill.name
        if target.exists() and not (target / MARKER).exists():
            continue
        shutil.rmtree(target, ignore_errors=True)
        shutil.copytree(skill, target, ignore=SKIP)
        (target / MARKER).write_text(release.name + "\n")
    (claude / "agents").mkdir(exist_ok=True)
    for agent in sorted((release / "agents").glob("*.md")):
        shutil.copy(agent, claude / "agents" / agent.name)


def caches(layout: Layout) -> None:
    (layout.cache / "npm").mkdir(parents=True, exist_ok=True)
    uv = layout.cache / "uv"
    buckets = sorted(uv.glob("sdists-v*")) or [uv / "sdists-v9"]
    (uv / "gitmarker").parent.mkdir(parents=True, exist_ok=True)
    (uv / "gitmarker").touch()
    for bucket in buckets:
        bucket.mkdir(parents=True, exist_ok=True)
        link = bucket / ".git"
        if not link.is_symlink():
            link.unlink(missing_ok=True)
            link.symlink_to("../gitmarker")


def protected_layer(layout: Layout, release: Path, values: dict, rendered: dict, options: dict) -> bool:
    policy = load(release / "policy")
    scanner = options.get("scanner") or tools.betterleaks(policy["tools"], layout.base, options.get("fetch", tools.download))
    python = options.get("python") or tools.python_home(policy["tools"])
    guard = options.get("guard") or shutil.which("cervello-guard")
    if not guard:
        raise CervelloError("the guard program cervello-guard is missing. Install the Cervello wheel first")
    sources = {"guard": Path(guard), "python": python, "policy": release / "policy", "scanner": scanner}
    tree = protected.stage(layout.base / "staging", sources, values, rendered)
    diff = protected.changes(tree, layout.managed)
    if not diff:
        return True
    options.get("say", print)("".join(diff))
    if options.get("question", ask)("Install these protected changes with sudo, yes or no", "no").lower() not in ("y", "yes"):
        return False
    options.get("privileged", sudo)(protected.apply_script(tree, layout.managed, options.get("owner", OWNER)))
    return True


def run(clone: Path | None = None, **options) -> int:
    clone = (clone or Path.cwd()).resolve()
    if not (clone / "policy" / "settings.toml").exists():
        options.get("say", print)("cervello install runs inside your cervello clone. Change to that folder and run it again")
        return 1
    home = options.get("home") or Path.home()
    config = private_setup(clone, home, options.get("question", ask))
    layout = Layout(home=home, clone=clone, vault=Path(config["vault"]).expanduser(), managed=options.get("managed") or managed_dir())
    release = place_release(clone, layout)
    values = {"home": str(home), "clone": str(clone), "vault": str(layout.vault), "root": str(layout.cervello_root), "release": str(layout.releases / "current"), "release_id": release.name}
    rendered = generate.render(release, values)
    if not protected_layer(layout, release, values, rendered, options):
        options.get("say", print)("Nothing changed. The new release waits and the installed one stays live")
        return 1
    activate(layout, release)
    options.get("tool_install", tool_install)(release)
    user_layer(layout, release, rendered)
    caches(layout)
    options.get("say", print)(f"Installed release {release.name}. Start a new Claude Code session, then run cervello doctor")
    return 0


def version_of(folder: Path) -> str:
    path = folder / "version"
    return path.read_text().strip() if path.exists() else ""


def protected_rollback(layout: Layout, target: Path, privileged) -> str:
    if version_of(layout.managed / "cervello") == target.name:
        return "The protected layer already matches that release"
    if version_of(layout.managed / "cervello.prev") != target.name:
        return f"The protected layer of release {target.name} is not kept. Run cervello install from that release to restore it"
    privileged(protected.rollback_script(layout.managed))
    return "The protected layer moved back too"


def rollback(layout: Layout | None = None, protected_too: bool = False, privileged=sudo, say=print) -> int:
    layout = layout or installed()
    record = layout.releases / "previous"
    if not record.exists():
        say("There is no previous release to roll back to")
        return 1
    target, current = Path(record.read_text().strip()), (layout.releases / "current").resolve()
    switch(layout.releases / "current", target)
    record.write_text(str(current))
    if protected_too:
        say(protected_rollback(layout, target, privileged))
    say(f"The current release is now {target.name}")
    return 0
