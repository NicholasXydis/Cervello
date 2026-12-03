import re
from fnmatch import fnmatch
from pathlib import Path

from cervello.core.models import Problem
from cervello.tree import files

WRITTEN = ("docs/*.md", "rules/**.md", "agents/*.md", "skills/*/SKILL.md", "MAP.md")
OWNER_TEXT = ("docs/PLAN.md",)
INLINE = re.compile(r"`[^`]*`|\]\([^)]*\)|https?://\S+")
LIST = re.compile(r"^\s*(?:[-*]|\d+\.)\s+")
SEPARATOR = re.compile(r"^\s*\|?\s*:?-{3,}")
RULES = (
    (re.compile(r"[—–]"), "em or en dash, rewrite the sentence"),
    (re.compile(r";"), "semicolon, split the sentence"),
    (re.compile(r":"), "colon, rewrite the sentence without it"),
    (re.compile(r"\S\s-\s\S"), "dash used as punctuation, rewrite the sentence"),
)


def prose(text: str):
    lines = text.splitlines()
    fenced = False
    start = 0
    if lines and lines[0].strip() == "---":
        start = next((index for index in range(1, len(lines)) if lines[index].strip() == "---"), 0) + 1
    for number, line in enumerate(lines[start:], start + 1):
        if line.strip().startswith("```"):
            fenced = not fenced
            continue
        if not fenced and not SEPARATOR.match(line):
            yield number, LIST.sub("", INLINE.sub("", line))


def check_file(root: Path, relative: str) -> list[Problem]:
    problems = []
    for number, line in prose((root / relative).read_text()):
        for pattern, message in RULES:
            if pattern.search(line):
                problems.append(Problem(relative, number, message))
    return problems


def check_style(root: Path, limits: dict) -> list[Problem]:
    problems = []
    for relative in files(root):
        written = any(fnmatch(relative, pattern) for pattern in WRITTEN)
        owner = any(fnmatch(relative, pattern) for pattern in OWNER_TEXT)
        if written and not owner:
            problems.extend(check_file(root, relative))
    return problems
