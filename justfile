set shell := ["/bin/sh", "-c"]
export PATH := env_var("HOME") / ".cargo/bin" + ":" + env_var("PATH")

setup:
    @cargo --version >/dev/null 2>&1 || { echo "Rust is needed, install it with rustup"; exit 1; }

test:
    @out=$(cargo test --quiet --workspace 2>&1) || { printf '%s\n' "$out"; exit 1; }
    @cargo run --quiet --features test-root --bin cervello -- test

check:
    @cargo fmt --all --check
    @cargo clippy --quiet --workspace --all-targets -- -D warnings
    @cargo clippy --quiet --workspace --all-targets --features test-root -- -D warnings
    @out=$(cargo test --quiet --workspace 2>&1) || { printf '%s\n' "$out"; exit 1; }
    @cargo run --quiet --features test-root --bin cervello -- test

stress:
    @cargo test --quiet --release --test stress

regenerate:
    @CERVELLO_REGENERATE=1 cargo test --quiet --test generate

fuzz seconds="60":
    @cargo +nightly run --quiet --manifest-path fuzz/Cargo.toml --bin seed
    @for target in shell guard readers words; do cargo +nightly fuzz run "$target" -- -max_total_time={{seconds}} -timeout=5 -rss_limit_mb=2048 || exit 1; done
