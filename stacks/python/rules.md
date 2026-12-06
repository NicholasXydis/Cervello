# Python

Ruff formats and lints. pyright checks types. These are the choices they cannot make.

- Manage everything with uv. Keep `pyproject.toml` and `uv.lock` in the repository and never use pip directly.
- Run every program and test through `uv run`.
- Type every function. Use dataclasses or Pydantic models for structured data, never loose dictionaries.
- Prefer the standard library. Add a package only when it saves real work.
- Read settings from the environment in one place and never print a secret.
- Write the test first with pytest, one test file per module.
- Keep scripts small and put shared code in a package under `src/`.
