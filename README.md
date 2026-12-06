# Cervello

Cervello is a program that sits next to Claude Code and turns it into a safe hub for any kind of work that spends few tokens. Claude Code leads, and Codex, OpenCode and Gemini through Antigravity can join under the same rules, shown together in one hub, T3 Code. Cervello sets up the machine, hands the agent the right context, checks what it did, keeps it inside limits, learns how you like to work and cleans up after it.

## Status

Cervello is not ready to install. Building has started. The safety core is now written in Rust, including the guard, which checks every action an agent tries before it runs, the hooks, the health report, the installer and the checks. The start-up check, the first run setup, upgrade, rollback, uninstall and the Cervello plugin are written too, along with settings, presets, lessons, safe repairs and the clean start that archives what agents set up before. Modules have begun, with stacks for Rust, Python, TypeScript and shell that `cervello list`, `add`, `remove`, `update` and `sync` manage, and `cervello setup` installs the core and terminal tools through mise and applies your dotfiles through chezmoi, each after a preview and your yes. A full rehearsal on a test Mac and a test Linux machine, with live Claude sessions, comes before the first real install.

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
| `src/` | The cervello program and its library, with the hooks, checks, installer and server check |
| `crates/` | The Rust libraries, the core and the guard |
| `policy/` | The default settings, with the setup groups in `setup.toml` |
| `stacks/` | One folder per stack, with its manifest and its short rule sheet |
| `presets/` | The starter preset every new user begins with |
| `rules/`, `skills/`, `agents/` | The rules, skills and helper agents Cervello installs for every agent |
| `starter/` | The clean private folder and notes a new user starts from |
| `tests/` | The tests, which Cervello also runs to prove its safety works on your machine |

## Working in this repository

`just check` runs every repository check and all tests. It needs Rust through rustup, which reads `rust-toolchain.toml`, and `just`, and it prints nothing when all is well.

## Security

See `SECURITY.md` for how to report a problem.

## Licence

MIT. See `LICENSE`.
