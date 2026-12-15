# Akasha Cortex

An experimental local memory graph for agents. The Rust CLI accepts JSON
through stdin. It needs no server, model or credentials. Use fictional
data only. The prototype retains history and assumes one trusted caller
domain. See the [agent protocol](docs/spec/memory.md) for limits.

Build with `cargo build --locked`. In an empty disposable data root,
`cortex mutate` accepts this input.

```json
{ "changes": [{ "op": "add", "id": "a", "text": "Frost uses reed stock." }] }
```

Pass `{"cue":"Frost"}` to `cortex recall` or `{}` to `cortex inspect`.
The [concept](docs/concept.md) and [evaluation plan](docs/design/evaluation.md)
describe the research goals.

## Search experiments

Use `lexical_graph` for model-free BM25 with associations. Build with
`cargo build --release --locked --features local-search` for optional
[Japanese and semantic search](docs/design/local-search.md). The default
remains `classic`. See [paired queries](docs/spec/memory.md#compare-recall-profiles)
and [scoped inspection](docs/spec/memory.md#select-and-summarize).

## Markdown pipelines

`fragment` writes one batch per Markdown document without opening a store.
Use `-` once to read stdin at that position. Omitting all operands fails.

```bash
set -o pipefail
cortex fragment - < document.md | cortex mutate
cortex fragment a.md b.md | cortex mutate
cortex fragment - a.md b.md < document.md | cortex mutate
```

Each batch commits independently. At end of input, Cortex suggests lexical
links for new Markdown memories. Use `cortex mutate --connect defer` to
postpone this work. Inspect structure without returning memory text with
`echo '{"aggregate":"structure"}' | cortex inspect`.
See [document identity and retries](docs/spec/memory.md#fragment-markdown)
before running a pipeline again.

## Agent skills

- [cortex](skills/cortex/SKILL.md) helps an agent recall context and record a specific experience during a task.
- [cortex-dream](skills/cortex-dream/SKILL.md) guides a separate, explicitly requested review of memory structure and its effect on recall.

For a [short dream](docs/design/dreams.md), run `cortex explore --batch --dense`
with local semantic resources or `cortex explore --batch` for lexical search.
Review the union of ten neighborhoods and send any edits to `cortex mutate`
with the returned version as `base`. For a focused pass use
`cortex explore --from job --limit 10`. See [joint exploration](docs/spec/memory.md#joint-exploration)
for repeated batches.

Each directory is self-contained. Make the desired skill directories
available to your agent and put the built `cortex` binary on its PATH.
Both skills use the same CLI. Neither schedules work or grants access.

See the [fictional year benchmark](evaluation/README.md) to record and replay blind association edits.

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

The three library consumers of graph are siblings. Keep scoring out of
storage and validation out of retrieval. The first implementation loads
the current graph into memory and builds term postings per recall. It is
a reference for small graphs. It has no large-history performance claim.

Run the focused test for the policy being changed before the workspace
checks. The integration tests use disposable stores.

```sh
cargo test -p akasha-cortex-recall
cargo test -p akasha-cortex-mutate
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```
