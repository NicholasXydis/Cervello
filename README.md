# Cervello

Cervello is a program that sits next to Claude Code and turns it into a safe hub for any kind of work that spends few tokens. Claude Code leads, and Codex, OpenCode and Gemini through Antigravity can join under the same rules, shown together in one hub, T3 Code. Cervello sets up the machine, hands the agent the right context, checks what it did, keeps it inside limits, learns how you like to work and cleans up after it.

## Status

Cervello is not ready to install. Building has started. The safety core is being rewritten from an early Python slice into Rust one part at a time. The Rust core and the guard, which checks every action an agent tries before it runs, are written. The other parts still run in Python until their turn comes.

## What it will give you

| | |
|---|---|
| One command to install | A bootstrap line that installs uv, then `uv tool install cervello` and `cervello init`, on macOS, Linux and Windows |
| Safe by default | Agents cannot commit, push, deploy, send, pay or submit. Only the admin password can loosen that |
| Few tokens | Everyday things run with no AI, a session starts small and only what the work needs is loaded |
| It learns | What you ask it to remember and what a check proves become lessons in your own notes |
| One app everywhere | The same app on phone, laptop and desktop, with passkey login |
| Every agent in one hub | Claude Code, Codex, OpenCode and Gemini side by side in T3 Code, sharing one set of notes, tools and safety rules |
| Everything is a module | Every language, engine, database, skill, tool and agent is added or removed in one place |
| Your own setup | A generic starter for everyone and your complete setup in a private folder of your own |

## What is in this repository

| Folder | What it holds |
|---|---|
| `src/` | The two programs, and the Python parts not yet rewritten |
| `crates/` | The Rust libraries, the core and the guard |
| `policy/` | The default settings |
| `rules/`, `skills/`, `agents/` | The rules, skills and helper agents Cervello installs for every agent |
| `starter/` | The clean private folder and notes a new user starts from |
| `tests/` | The tests, which Cervello also runs to prove its safety works on your machine |

## Working in this repository

`just check` runs every repository check and all tests. It needs Python 3.11 or newer, Rust through rustup, which reads `rust-toolchain.toml`, and `just`, and it prints nothing when all is well.

## Security

See `SECURITY.md` for how to report a problem.

## Licence

MIT. See `LICENSE`.
