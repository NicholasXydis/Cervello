import sys

from pypdf import PdfReader


def main(path: str) -> int:
    for number, page in enumerate(PdfReader(path).pages, 1):
        print(f"## Page {number}\n")
        print((page.extract_text() or "").strip())
        print()
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1]))
