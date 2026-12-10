runner := `[ "${PROJECT_DIRECT:-}" = "1" ] || printf 'podman compose run --rm tooling'`

default:
    @just --list

# Build the tooling image and wire git hooks (idempotent, layer-cached)
image:
    podman compose build
    git config core.hooksPath .githooks

# Interactive shell in the tooling container
shell:
    podman compose run --rm tooling bash

# Full quality gate: fmt check + clippy + tests + parity
check: fmt-check clippy test tools-test parity
    @.githooks/pre-commit --record

# Cheap lint gate
lint: fmt-check clippy

# Run the tooling tests (bump.py, gate freshness)
tools-test:
    {{ runner }} python3 -m unittest discover -s tools -p 'test_*.py'
    {{ runner }} python3 tools/test_doc_size.py
    sh tools/test_gate_freshness.sh
    sh tools/test_gate_freshness_git_env.sh
    sh tools/test_install_desktop.sh
    bash tools/test_wine_smoke.sh

# Run the offline test suite
test:
    {{ runner }} cargo test

# Regenerate the upstream parity checklist and validate its evidence
parity:
    {{ runner }} python3 tools/parity.py all

# Run a single test by name
one name:
    {{ runner }} cargo test {{name}}

# Check formatting
fmt-check:
    {{ runner }} cargo fmt --check

# Fix formatting
fmt:
    {{ runner }} cargo fmt

# Lint with warnings as errors
clippy:
    {{ runner }} cargo clippy --all-targets -- -D warnings

# Debug build (container)
build:
    {{ runner }} cargo build

# Debug build (container), then run the GUI on the host display
run *args:
    {{ runner }} cargo build
    ./target/debug/7zfm-rust {{args}}

# Fail early when the crates.io token mount is missing (see compose.yml)
auth-check:
    @test -f ~/.cargo/credentials.toml \
        || (echo 'missing ~/.cargo/credentials.toml, create it host-side with: cargo login'; exit 1)

# Regenerate test fixtures from real 7zz output (container)
fixture:
    {{ runner }} tools/make-fixtures.sh

# Bump Cargo.lock (cargo update), run the full gate, open a PR
bump:
    {{ runner }} python3 tools/bump.py
