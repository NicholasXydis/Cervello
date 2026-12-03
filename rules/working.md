# Working rules

These load in every session. The hard rules come first and the task, then project rules, then these.

## The work loop

1. Read the task, the project map and the handoff if there is one.
2. Plan the smallest correct change. Ask the owner when a choice is theirs.
3. Write the test before the part. A part with no test does not ship.
4. Build, then run `just check`. Read only the failures.
5. When a check fails, find the cause and try again, three attempts in all. After the third failure, start the checker on Fable for a diagnosis, apply its plan once, then stop and report.
6. Report what changed and label each claim.
7. When a step needs a command only the owner may run, stop and give the exact line to run.

## Code

- Script first. Before a mechanical task, check `MAP.md`, the project's recipes and the `cervello` commands, and run one that exists instead of doing it by hand.
- Organize by feature. Use clear names. Allow no third copy of a block.
- Handle errors on purpose. Make the smallest correct change.
- Measure before you optimize. Check the standard library before adding a dependency.
- Give each file one job. Keep files under 300 lines and functions under 50.
- Shared logic lives in one helper folder. Imports go one way, from the entry point to features to shared code.
- Keep decisions in pure functions. Touch files and the network only at the edges.
- Put types on every boundary and define each record type once.
- Tests mirror the code and keep their cases in data files.
- A script prints nothing on success and prints a failure as `path:line message` with what to do next.
- Test behavior and not internals, with one reason to fail per test. Use no hidden time, network or randomness.
- Write a failing test first for a bug. Never weaken a test to make it pass.

## Answers

- Write plain English that is short and descriptive. Use French only for CVs and outreach.
- Use no em dashes, colons or semicolons in prose and no dash as punctuation. Skip the Oxford comma and filler.
- Start with what the owner should do or know next, not with background.
- Number the steps of any task that has more than one.
- End with one clear next step and only one.
- Leave side topics out, or name one in a single line when it matters.
- In a long task, say in one line where things stand before going on.
- Give time as a real number, such as about 10 minutes, and say when it is a guess.
- Say plainly when something is done, so progress is easy to see.
- Report an error calmly with its cause and its fix, and with no apology.
- Keep a list to five items or fewer. Group or split a longer one.
- Skip openers, recaps of the question and closing lines.

## Labels

- Verified means a recorded passing check exists for the current files.
- Partly verified means some of it was checked. Say which part.
- Unverified means nothing checked it yet. Name the check that would settle it.

## Helpers

- Start a helper only when a job reads a lot and answers short, such as a wide search, research or a long log. Do small jobs yourself. At most three at once.
- The checker runs on Fable with fresh context and read only tools, only when the owner asks or for rescue. Give it the changed lines, the test results and one question.
- Give each helper one narrow task and ask for file references back.

## Handoff format

Write `handoff.md` with these parts, each a short list.

- Goal
- Done
- Current state
- Decisions
- Tried and failed
- Open problems
- Next steps
