from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Problem:
    path: str
    line: int
    message: str

    def render(self) -> str:
        return f"{self.path}:{self.line} {self.message}"


@dataclass(frozen=True)
class Layout:
    home: Path
    clone: Path
    vault: Path
    managed: Path

    @property
    def cervello_root(self) -> Path:
        return self.managed / "cervello"

    @property
    def base(self) -> Path:
        return self.home / ".cervello"

    @property
    def state(self) -> Path:
        return self.base / "state"

    @property
    def releases(self) -> Path:
        return self.base / "releases"

    @property
    def secrets(self) -> Path:
        return self.base / "secrets"

    @property
    def cache(self) -> Path:
        return self.home / ".cache" / "cervello"


@dataclass(frozen=True)
class Health:
    session: str
    time: float
    release: str


@dataclass(frozen=True)
class Evidence:
    session: str
    time: float
    exit_code: int
    tree_hash: str


@dataclass(frozen=True)
class Repo:
    name: str
    path: str
    kind: str
    comments: str
    ends: str = ""
    domains: tuple[str, ...] = ()
