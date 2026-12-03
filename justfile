set shell := ["/bin/sh", "-c"]
export PATH := home_directory() / ".cargo/bin" + ":" + env_var("PATH")

setup:
    @python3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 11) else "Python 3.11 or newer is needed")'
    @cargo --version >/dev/null 2>&1 || { echo "Rust is needed, install it with rustup"; exit 1; }

test:
    @out=$(cargo test --quiet --workspace 2>&1) || { printf '%s\n' "$out"; exit 1; }
    @PYTHONPATH=src python3 -c 'from cervello import testing; raise SystemExit(testing.run())'

check:
    @PYTHONPATH=src python3 -m cervello.check
    @PYTHONPATH=src python3 -c 'from cervello import testing; raise SystemExit(testing.run())'
    @cargo fmt --all --check
    @cargo clippy --quiet --workspace --all-targets -- -D warnings
    @cargo clippy --quiet --workspace --all-targets --features test-root -- -D warnings
    @out=$(cargo test --quiet --workspace 2>&1) || { printf '%s\n' "$out"; exit 1; }
    @out=$(cargo test --quiet --workspace --features test-root 2>&1) || { printf '%s\n' "$out"; exit 1; }

stress:
    @cargo test --quiet --release --test stress

regenerate:
    @PYTHONPATH=src python3 -m cervello.generate --write
