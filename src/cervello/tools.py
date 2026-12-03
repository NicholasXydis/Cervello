import hashlib
import shutil
import subprocess
import tarfile
import urllib.request
from pathlib import Path

from cervello.core.errors import CervelloError


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(path: Path, expected: str) -> None:
    found = sha256(path)
    if found != expected:
        path.unlink(missing_ok=True)
        raise CervelloError(f"{path}:1 checksum {found} does not match tools.toml, nothing was installed")


def unpack(archive: Path, member: str, folder: Path) -> Path:
    folder.mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive) as bundle:
        entry = next((item for item in bundle.getmembers() if item.isfile() and Path(item.name).name == member), None)
        if entry is None:
            raise CervelloError(f"{archive}:1 has no {member}, check the url in tools.toml")
        target = folder / member
        with bundle.extractfile(entry) as source, target.open("wb") as handle:
            shutil.copyfileobj(source, handle)
    target.chmod(0o755)
    return target


def entry(tools: dict, name: str) -> dict:
    found = next((item for item in tools["tool"] if item["name"] == name), None)
    if found is None:
        raise CervelloError(f"policy/tools.toml:1 has no {name} entry")
    return found


def download(url: str, target: Path) -> Path:
    target.parent.mkdir(parents=True, exist_ok=True)
    with urllib.request.urlopen(url, timeout=60) as response, target.open("wb") as handle:
        shutil.copyfileobj(response, handle)
    return target


def betterleaks(tools: dict, base: Path, fetch=download) -> Path:
    item = entry(tools, "betterleaks")
    folder = base / "tools" / f"betterleaks-{item['version']}"
    archive = folder / "betterleaks.tar.gz"
    if not archive.exists():
        fetch(item["url"], archive)
    verify(archive, item["sha256"])
    return unpack(archive, "betterleaks", folder)


def python_home(tools: dict, run=subprocess.run) -> Path:
    version = entry(tools, "python")["version"]
    run(["uv", "python", "install", version], check=True, capture_output=True, text=True)
    found = run(["uv", "python", "find", "--managed-python", version], check=True, capture_output=True, text=True)
    interpreter = Path(found.stdout.strip()).resolve()
    return interpreter.parents[1]
