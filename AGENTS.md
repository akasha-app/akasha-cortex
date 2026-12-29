# Akasha Cortex

Akasha Cortex is a local memory graph for Claude Code and Codex.

## How it is built

- **Test first.** Red → green → refactor. Write the failing test before the
  code that makes it pass.
- **Each layer holds one thing.** Put a fact in the one layer that owns it,
  and nowhere else.

  | Layer | Holds |
  | --- | --- |
  | `docs/concept.md` | what this is and for whom |
  | `docs/adr/` | one decision and why it was made |
  | `docs/spec/` | the behaviour users and other components can rely on |
  | Tests | the details that pin the behaviour down: rules, boundaries, tables |
  | Code | how it is done |
  | Commits | why a change was made |
  | Comments | why it is not done another way |

  Before writing, fixing or reviewing a record, read `docs/adr/README.md`;
  before writing, fixing or reviewing a spec, read `docs/spec/README.md`.
  Follow their writing order.
- **Dependencies are current.** Before adding or bumping one, look up its
  latest release in the registry. Do not copy a version from memory or from
  another repository.

## Quality gate

Run `just ci` inside the Nix development shell (`nix develop`, or direnv with
`.envrc.sample`) before reporting a change as done. CI runs the same recipe.
It includes `just package`, which stamps a copy of the manifests and builds
and smoke-tests a release archive the way the release workflow does; the
release procedure is in `docs/release.md`.

## Layout

| Path | What lives there |
| --- | --- |
| `src/` | the `akasha-cortex` CLI |
| `crates/` | the libraries behind it, one package `akasha-cortex-<dir>` per directory |
| `tests/` | CLI and integration tests |
| `examples/` | evaluation drivers run with `cargo run --example` |
| `evaluation/` | fictional datasets and recorded evaluation results |
| `skills/` | the agent skills, carried by the plugin and written by `akasha-cortex install` |
| `hooks/` | the hooks of the plugin, which call `akasha-cortex hook` |
| `.claude-plugin/` | the marketplace Claude Code and Codex read, whose one plugin is this repository |
| `scripts/` | packaging, signing and version stamping used by `just` and the release |
| `notices/` | third-party notices shipped with release archives |
| `docs/` | concept, ADRs, specs, design notes, references, release procedure |

## Language

- README, docs and commit messages: English
- Code comments, log and error messages: English

## Commits

Scoped Commits:

```
<scope>: <description>

<why this change is needed>
```

- The scope names where the change is, from the table below. Several scopes
  are joined with `, `; a change across the whole tree uses `treewide`.
- The description starts in lower case, has no trailing period, and stays
  within 72 characters.
- The body explains why. The code shows how; the tests show what.
- A release commit is `release: vX.Y.Z`.
- A breaking change says so in the body and carries a `BREAKING CHANGE:`
  trailer.

| Scope | Covers |
| --- | --- |
| `graph`, `language`, `mutate`, `recall`, `store` | the crate of that name under `crates/` |
| `cli` | `src/` as a whole: commands, flags, output |
| `erase`, `explore`, `hook`, `inspect`, `install`, `search`, `usage` | that module in `src/` |
| `tests` | `tests/` |
| `evaluation` | `evaluation/`, `examples/` |
| `skills` | `skills/`, `hooks/`, `.claude-plugin/` |
| `docs` | `README.md`, `AGENTS.md`, `docs/` outside ADRs and specs |
| `adr` | `docs/adr/` |
| `spec` | `docs/spec/` |
| `build` | `flake.nix`, `flake.lock`, `justfile`, `rust-toolchain.toml`, repository files |
| `workspace` | the Cargo workspace layout |
| `ci` | `.github/workflows/ci.yml` |
| `release` | `.github/workflows/release.yml`, `scripts/`, `docs/release.md` |
| `license`, `distribution` | `LICENSE`, `notices/`, what an archive ships |
| `deps` | dependency updates |

Add a row when a new area appears.
