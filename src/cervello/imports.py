import ast
import sys
from pathlib import Path

from cervello.core.models import Problem

ALLOWED = {
    "core": {"core"},
    "dispatcher": {"core", "dispatcher"},
    "feature": {"core", "feature"},
    "cli": {"core", "feature", "dispatcher"},
}


def layer(parts: tuple[str, ...]) -> str:
    if parts == ("cli.py",):
        return "cli"
    if parts[0] in ("core", "dispatcher") and len(parts) > 1:
        return parts[0]
    return "feature"


def target_layer(name: str) -> str:
    parts = name.split(".")
    if len(parts) < 2:
        return "feature"
    if parts[1] == "cli":
        return "cli"
    if parts[1] in ("core", "guard", "dispatcher"):
        return parts[1]
    return "feature"


def imported(tree: ast.AST) -> list[tuple[int, str, int]]:
    names = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            names.extend((node.lineno, alias.name, 0) for alias in node.names)
        elif isinstance(node, ast.ImportFrom):
            base = node.module or ""
            if base == "cervello" and node.level == 0:
                names.extend((node.lineno, f"cervello.{alias.name}", 0) for alias in node.names)
            else:
                names.append((node.lineno, base, node.level))
    return names


def judge(source: str, line: int, name: str, level: int, relative: str) -> Problem | None:
    if level:
        return None
    top = name.split(".")[0]
    if top == "cervello":
        target = target_layer(name)
        if target not in ALLOWED[source]:
            return Problem(relative, line, f"imports {name}, a {source} file may not import the {target} layer")
        return None
    if top in sys.stdlib_module_names or top == "__future__" or (source == "guard" and top == "guard"):
        return None
    return Problem(relative, line, f"imports {top}, the system uses only the standard library")


def feature_edges(src: Path) -> dict[str, set[str]]:
    edges = {}
    for path in sorted(src.glob("*.py")):
        if path.name in ("cli.py", "__init__.py"):
            continue
        targets = {name.split(".")[1] for _, name, level in imported(ast.parse(path.read_text())) if not level and name.startswith("cervello.") and target_layer(name) == "feature"}
        edges[path.stem] = targets
    return edges


def cycles(edges: dict[str, set[str]]) -> list[list[str]]:
    found, seen = [], set()

    def visit(node: str, trail: list[str]) -> None:
        if node in trail:
            found.append(trail[trail.index(node):] + [node])
            return
        if node in seen:
            return
        seen.add(node)
        for nxt in sorted(edges.get(node, ())):
            visit(nxt, trail + [node])

    for start in sorted(edges):
        visit(start, [])
    return found


def check_imports(root: Path, limits: dict) -> list[Problem]:
    src = root / "src" / "cervello"
    problems = []
    for path in sorted(src.rglob("*.py")):
        parts = path.relative_to(src).parts
        relative = path.relative_to(root).as_posix()
        for line, name, level in imported(ast.parse(path.read_text())):
            problem = judge(layer(parts), line, name, level, relative)
            if problem:
                problems.append(problem)
    for loop in cycles(feature_edges(src)):
        problems.append(Problem(f"src/cervello/{loop[0]}.py", 1, f"import cycle {' then '.join(loop)}, move shared code to core"))
    return problems
