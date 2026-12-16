# Akasha Cortex

An experimental local memory graph for agents. The Rust CLI accepts JSON
through stdin. It needs no server, model or credentials. Use fictional
data only. The prototype retains history and assumes one trusted caller
domain. See the [agent protocol](docs/spec/memory.md) for limits.

## Install

From a source checkout, run `nix profile install .` on Apple Silicon
or Linux (x86_64 or ARM64). With Rust and a C compiler, you can also
build from source. The helper uses curl, jq, shasum and xz to prepare
the pinned static library. Skip it inside `nix develop`.

```sh
ORT_LIB_PATH=$(bash scripts/fetch-runtime.sh) || exit 1
ORT_LIB_PATH="$ORT_LIB_PATH" cargo install --locked --path . --features local-search
akasha-cortex --version
```

A plain `cargo install --locked --path .` omits semantic search,
dictionary support and model installation.

For a published release, download the archive for your platform and the
matching `.sha256` file from [GitHub Releases](https://github.com/akasha-app/akasha-cortex/releases).
In a directory containing only that pair, run

```sh
shasum -a 256 -c ./*.sha256
tar -xzf ./*.tar.gz
mkdir -p "$HOME/.local/bin"
install -m 755 akasha-cortex-*/akasha-cortex "$HOME/.local/bin/akasha-cortex"
"$HOME/.local/bin/akasha-cortex" --version
```

Make sure the installation directory is on the agent's PATH. Set
`AKASHA_DATA` to an absolute directory or use the default
`~/.local/share/akasha`. Cortex uses the private `cortex/` subdirectory.
Release binaries include the CPU inference engine. To enable
[semantic search](docs/design/local-search.md), run
`akasha-cortex install model` once with curl available. Retrieval runs offline.

## Use

In an empty disposable data root,
`akasha-cortex mutate` accepts this input.

```json
{ "changes": [{ "op": "add", "id": "a", "text": "Frost uses reed stock." }] }
```

| Command    | Purpose                                       | Input                               |
| ---------- | --------------------------------------------- | ----------------------------------- |
| `install`  | Install built-in skills or the optional model | `skills DIR` or `model`             |
| `recall`   | Find relevant memories or follow one          | `{"cue":"Frost"}` or `{"from":"a"}` |
| `mutate`   | Apply one atomic edit batch per record        | JSON or JSON Lines                  |
| `inspect`  | Read records, history or counts               | `{}` for the first page             |
| `explore`  | Sample a neighborhood for review              | Options only                        |
| `fragment` | Convert Markdown to edit batches              | Files or explicit `-`               |

Cortex ranks text matches and follows weighted links. Local resources use the same request. See the [design](docs/concept.md) for boundaries and tradeoffs.

## Markdown pipelines

`fragment` writes one batch per Markdown document without opening a store.
Use `-` once to read stdin at that position. Omitting all operands fails.

```bash
set -o pipefail
akasha-cortex fragment - < document.md | akasha-cortex mutate
akasha-cortex fragment a.md b.md | akasha-cortex mutate
akasha-cortex fragment - a.md b.md < document.md | akasha-cortex mutate
```

Each batch commits independently. At end of input, Cortex suggests lexical
links for new Markdown memories. Use `akasha-cortex mutate --connect defer` to
postpone this work. Inspect structure without returning memory text with
`echo '{"aggregate":"structure"}' | akasha-cortex inspect`.
See [document identity and retries](docs/spec/memory.md#fragment-markdown)
before running a pipeline again.

## Agent skills

- [akasha-cortex](skills/akasha-cortex/SKILL.md) helps an agent recall context and record a specific experience during a task.
- [akasha-cortex-dream](skills/akasha-cortex-dream/SKILL.md) guides a separate, explicitly requested review of memory structure and its effect on recall.

For a short dream, run `akasha-cortex explore --batch`.
Review the union of ten neighborhoods and send any edits to `akasha-cortex mutate`
with the returned version as `base`. For a focused pass use
`akasha-cortex explore --from job --limit 10`. See [joint exploration](docs/spec/memory.md#joint-exploration)
for repeated batches.

Install both embedded skills into the agent's skill directory, for example

```sh
akasha-cortex install skills "$HOME/.agents/skills"
```

The command works with the binary alone. It skips identical files and
stops at a conflicting SKILL.md. Review changes before replacing a
customized skill. Neither skill schedules work or grants access.

See the [fictional year benchmark](https://github.com/akasha-app/akasha-cortex/blob/main/evaluation/README.md) to record and replay blind association edits.

## Development

| Package                | Role                                                  |
| ---------------------- | ----------------------------------------------------- |
| akasha-cortex-graph    | Shared snapshot and record types                      |
| akasha-cortex-store    | SQLite persistence, revisions and conflict detection  |
| akasha-cortex-recall   | Read-only lexical and associative ranking             |
| akasha-cortex-language | Optional dictionary, local inference and vector cache |
| akasha-cortex-mutate   | Pure batch validation and graph edits                 |
| akasha-cortex-fragment | Markdown blocks and document order                    |
| akasha-cortex          | Process boundary, inspection, JSON and data root      |

Enter `nix develop` and run `just ci` for formatting, lint, tests and
a local release rehearsal. `just package` builds and tests only the
archive. Neither command publishes. See the [release procedure](docs/release.md).

## License

[MIT](LICENSE). Optional language assets have separate terms.
