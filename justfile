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
    bash -n scripts/package.sh
    bash -n scripts/install-model.sh
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --locked --workspace
    cargo test --locked --workspace --all-features
    cargo test --locked --examples --all-features

package:
    bash scripts/package.sh v0.0.0-ci

ci: fmt-check lint test package
