# Rust

rustfmt and clippy check the code itself. These are the choices they cannot make.

- Use the newest edition and keep `Cargo.lock` in the repository.
- Return `Result` with a message that says what failed and the one fix. Never `unwrap` outside tests.
- Prefer the standard library. Add a crate only when it saves real work, and pin it.
- Keep `unsafe` out unless the owner agrees, and then keep it in one small module.
- Put shared logic in a library crate and keep each program thin.
- Write the test first, next to the code for unit tests and in `tests/` for whole programs.
- Run tests with `cargo nextest run` where it is installed, and `cargo deny check` before adding a crate.
- Measure before making anything faster, with a benchmark you keep.
