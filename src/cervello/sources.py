import re
import sys
import unicodedata
from pathlib import Path

PAGE = re.compile(r"^## Page (\d+)\s*$", re.MULTILINE)
SWAPS = {"‘": "'", "’": "'", "“": '"', "”": '"', "–": "-", "—": "-", "ﬁ": "fi", "ﬂ": "fl"}


def pages(text: str) -> dict[int, str]:
    found, marks = {}, list(PAGE.finditer(text))
    for index, mark in enumerate(marks):
        end = marks[index + 1].start() if index + 1 < len(marks) else len(text)
        found[int(mark.group(1))] = text[mark.end():end]
    return found


def normalize(text: str) -> str:
    text = unicodedata.normalize("NFKC", text)
    for old, new in SWAPS.items():
        text = text.replace(old, new)
    text = re.sub(r"(\w)-\s*\n\s*(\w)", r"\1\2", text)
    return re.sub(r"\s+", " ", text).strip().lower()


def find(text: str, quote: str, page: int) -> bool:
    return normalize(quote) in normalize(pages(text).get(page, ""))


def locate(text: str, quote: str) -> list[int]:
    return [number for number, body in pages(text).items() if normalize(quote) in normalize(body)]


def main(argv: list[str]) -> int:
    if len(argv) != 4 or argv[0] != "check":
        print("usage check NOTE PAGE QUOTE")
        return 2
    note, page, quote = Path(argv[1]), int(argv[2]), argv[3]
    text = note.read_text()
    if find(text, quote, page):
        return 0
    elsewhere = locate(text, quote)
    where = f"it is on page {', '.join(map(str, elsewhere))}" if elsewhere else "it is nowhere in the stored text"
    print(f"{note}:1 the quote is not on page {page}, {where}. Fix the citation or drop the quote")
    return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
