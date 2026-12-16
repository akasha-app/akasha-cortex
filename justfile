set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

fmt:
    cargo fmt --all
    nixfmt flake.nix

fmt-check:
    cargo fmt --all -- --check
    nixfmt --check flake.nix

lint:
    actionlint .github/workflows/*.yml
    for script in scripts/*.sh; do bash -n "$script"; done
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --locked --workspace
    cargo test --locked --workspace --all-features
    cargo test --locked --examples --all-features

package:
    bash scripts/package.sh v0.0.0-ci

ci: fmt-check lint test package
