# Shell

shellcheck and shfmt check the scripts. These are the choices they cannot make.

- Start every script with `set -euo pipefail` and quote every variable.
- Keep scripts short. When one passes about 50 lines or needs real data structures, write it in Python with uv.
- Never build a command from a string and run it with `eval`.
- Make a script safe to run twice.
- Test scripts with bats.
