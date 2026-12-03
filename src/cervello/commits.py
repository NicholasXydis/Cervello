import re
import subprocess
import sys

CREDIT = re.compile(r"co-authored-by:.*(claude|anthropic|openai|copilot|gpt)|generated (with|by) .*(claude|ai|chatgpt|copilot)|\U0001f916|noreply@anthropic\.com", re.IGNORECASE)


def credited(message: str) -> list[str]:
    return [line for line in message.splitlines() if CREDIT.search(line)]


def messages(span: str) -> list[tuple[str, str]]:
    output = subprocess.run(["git", "log", "--format=%H%x00%B%x01", span], capture_output=True, text=True, check=True).stdout
    found = []
    for record in output.split("\x01"):
        if "\x00" in record:
            sha, body = record.strip().split("\x00", 1)
            found.append((sha, body))
    return found


def main(argv: list[str]) -> int:
    problems = [(sha, line) for sha, body in messages(argv[0] if argv else "HEAD") for line in credited(body)]
    for sha, line in problems:
        print(f"commit {sha[:10]}:1 has an AI credit line, remove it before you push. {line.strip()}")
    return 1 if problems else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
