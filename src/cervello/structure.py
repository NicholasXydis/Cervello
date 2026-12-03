import ast
import io
import re
import tokenize
from fnmatch import fnmatch
from pathlib import Path

from cervello.core.models import Problem
from cervello.imports import check_imports
from cervello.tree import files, folders

PRAGMA = re.compile(r"#\s*(type:|noqa|pragma|pyright:|fmt:)")
MAP_LINE = re.compile(r"^- `([^`]+)`")
CODE = (".py", ".sh")
REQUIRED = ("src/cervello/**.py", "policy/*", "rules/**.md", "agents/*", "skills/*/SKILL.md", "starter/**")


def line_count(path: Path) -> int:
    return len(path.read_text().splitlines())


def markdown_limit(relative: str, limits: dict) -> int | None:
    named = limits["lines"].get("files", {})
    if relative in named:
        return named[relative]
    if fnmatch(relative, "rules/packs/*.md"):
        return limits["lines"]["pack"]
    return None


def function_problems(relative: str, text: str, limit: int) -> list[Problem]:
    problems = []
    for node in ast.walk(ast.parse(text)):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            size = node.end_lineno - node.lineno + 1
            if size > limit:
                problems.append(Problem(relative, node.lineno, f"function {node.name} has {size} lines, the limit is {limit}, split it"))
    return problems


def check_limits(root: Path, limits: dict) -> list[Problem]:
    problems = []
    for relative in files(root):
        path = root / relative
        size = line_count(path)
        limit = limits["lines"]["code_file"] if relative.endswith(CODE) or relative == "justfile" else markdown_limit(relative, limits)
        if limit is not None and size > limit:
            problems.append(Problem(relative, 1, f"file has {size} lines, the limit is {limit}, split it by job"))
        if relative.endswith(".py"):
            problems.extend(function_problems(relative, path.read_text(), limits["lines"]["function"]))
    return problems


def python_comments(relative: str, text: str) -> list[Problem]:
    problems = []
    for token in tokenize.generate_tokens(io.StringIO(text).readline):
        if token.type == tokenize.COMMENT and not (token.start[0] == 1 and token.string.startswith("#!")):
            if not PRAGMA.match(token.string):
                problems.append(Problem(relative, token.start[0], "comment, remove it and keep facts in docs"))
    for node in ast.walk(ast.parse(text)):
        if isinstance(node, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)) and node.body:
            first = node.body[0]
            if isinstance(first, ast.Expr) and isinstance(first.value, ast.Constant) and isinstance(first.value.value, str):
                problems.append(Problem(relative, first.lineno, "docstring, remove it"))
    return problems


def shell_comments(relative: str, text: str) -> list[Problem]:
    problems = []
    for number, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("#") and not (number == 1 and line.startswith("#!")):
            problems.append(Problem(relative, number, "comment, remove it and keep facts in docs"))
    return problems


def check_comments(root: Path, limits: dict) -> list[Problem]:
    problems = []
    for relative in files(root):
        text = (root / relative).read_text()
        if relative.endswith(".py"):
            problems.extend(python_comments(relative, text))
        elif relative.endswith(".sh") or relative == "justfile":
            problems.extend(shell_comments(relative, text))
    return problems


def required(root: Path) -> list[str]:
    wanted = folders(root)
    for relative in files(root):
        top_level = "/" not in relative and relative != "MAP.md"
        listed = any(fnmatch(relative, pattern) for pattern in REQUIRED)
        if (top_level or listed) and not relative.endswith("__init__.py"):
            wanted.append(relative)
    return wanted


def check_map(root: Path, limits: dict) -> list[Problem]:
    map_file = root / "MAP.md"
    if not map_file.exists():
        return []
    listed = {}
    for number, line in enumerate(map_file.read_text().splitlines(), 1):
        match = MAP_LINE.match(line)
        if match:
            listed[match.group(1)] = number
    problems = [Problem("MAP.md", number, f"lists {path} which does not exist, remove the line") for path, number in listed.items() if not (root / path).exists()]
    problems += [Problem(path, 1, "missing from MAP.md, add a line for it") for path in required(root) if path not in listed]
    return problems


CHECKS = {"imports": check_imports, "limits": check_limits, "map": check_map, "comments": check_comments}


def run(root: Path, limits: dict) -> list[Problem]:
    problems = []
    for check in CHECKS.values():
        problems.extend(check(root, limits))
    return problems
