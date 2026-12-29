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
    for script in scripts/*.sh hooks/*.sh; do bash -n "$script"; done
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --locked --workspace
    cargo test --locked --workspace --all-features
    cargo test --locked --examples --all-features

package:
    bash scripts/package.sh v0.0.0-ci

# Build everything for macOS and pack its release archive without a Mac. Run it
# in `nix develop .#cross`. It starts nothing: the tests for macOS are run by
# `just ci` on a Mac.
darwin:
    cargo zigbuild --locked --workspace --all-targets --all-features --target aarch64-apple-darwin
    bash scripts/package.sh v0.0.0-ci aarch64-apple-darwin

ci: fmt-check lint test package
