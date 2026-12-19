# Akasha Cortex

Akasha Cortex is a local memory graph for Claude Code and Codex. Agents
can record a fact, recall it from a cue and follow weighted links to
related memories. An external agent can review and edit the graph in
short passes called dreams. Cortex runs as a Rust CLI with no server.

This is an experimental build. Use fictional data. Anyone with access
to the store can read its history and change the graph. Retiring a memory
does not erase it. [Erasing](docs/spec/memory.md#erase-a-memory-for-good) does. See the [agent protocol](docs/spec/memory.md).

## Install the CLI

Release targets are macOS on Apple Silicon and Linux on x86_64 or ARM64.
To [build from source](#development), use Nix or Cargo.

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

Put `$HOME/.local/bin` on the agent's `PATH`. The macOS release uses
a self-signed certificate. See [signing and trust](docs/release.md#macos-signing).

## Install agent skills

This repository is also a plugin marketplace for Claude Code and Codex. Its
plugin carries the skills. The CLI is installed separately, as above.

### Claude Code

```
/plugin install akasha-cortex --marketplace akasha-app/akasha-cortex
```

### Codex

```sh
codex plugin marketplace add akasha-app/akasha-cortex
codex plugin add akasha-cortex@akasha-cortex
```

### Without plugins

The CLI can write the skills it was built with into a directory, for another
agent or a single project. Use either this or the plugin, or the agent sees
each skill twice.

```sh
akasha-cortex install skills .agents/skills
```

The [akasha-cortex](skills/akasha-cortex/SKILL.md) skill covers everyday recall,
recording and Markdown ingestion. [akasha-cortex-dream](skills/akasha-cortex-dream/SKILL.md)
guides an explicitly requested review. Neither schedules work or grants access.
`install skills` skips identical files and stops at a conflict without overwriting edits.

## Try a recall

By default, Cortex stores data in `~/.local/share/akasha/cortex/`.
Set `AKASHA_DATA` to an absolute directory to change the shared Akasha
root. The example uses a separate temporary store.

```sh
(
  set -e
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  export AKASHA_DATA="$scratch"
  echo '{"changes":[{"op":"add","id":"a","text":"Frost uses reed stock."}]}' | akasha-cortex mutate
  echo '{"cue":"Frost"}' | akasha-cortex recall
)
```

The result includes memory `a`. Text search and graph traversal work offline
without a model. Release and Nix builds include the CPU inference engine.
For optional semantic search, run this once in the intended data root.

```sh
akasha-cortex install model
```

The CLI downloads and verifies multilingual E5 INT8 and its tokenizer.
Recall then combines text and vector matches with links using the same
request. See [local search](docs/design/local-search.md) for model overrides
and optional Japanese tokenization.

## Commands

| Command    | Purpose                                       | Input                               |
| ---------- | --------------------------------------------- | ----------------------------------- |
| `install`  | Install built-in skills or the optional model | `skills DIR` or `model`             |
| `recall`   | Find relevant memories or follow one          | `{"cue":"Frost"}` or `{"from":"a"}` |
| `mutate`   | Apply one atomic edit batch per record        | JSON or JSON Lines                  |
| `inspect`  | Read records, history or counts               | `{}` for the first page             |
| `explore`  | Sample a neighborhood for review              | Options only                        |
| `erase`    | Remove a memory and its history for good      | `{"ids":["a"]}` or `{"find":"…"}`   |
| `fragment` | Convert Markdown to edit batches              | Files or explicit `-`               |
| `share`    | Share memories through a synchronized folder  | `DIR`, `--stop` or nothing          |

A failed command exits nonzero and answers on stdout, for example
`{"error":{"code":"empty_cue","message":"the cue is blank"}}`.
Compare the code. The message is for people. See [failures](docs/spec/memory.md#failures).

## Read another secretary's memories

A store can also answer from the memories that another store
[shares](docs/spec/memory.md#share-memories-between-computers) through a
folder, for example those from home at work. Name the folder in
`records.json` in the data root:

```json
{
  "version": 1,
  "name": "work",
  "read": { "home": { "cortex": "/home/me/Shared/home/cortex" } }
}
```

`recall`, `inspect` and `explore` then mark what comes from there with
`"record":"home"`. Cortex never writes to that folder and refuses to change
these memories. See [the details](docs/spec/memory.md#read-the-memories-of-another-secretary).

## Markdown pipelines

`fragment` writes one batch per Markdown document without opening a store.
Use `-` once to read stdin at that position. Omitting all operands fails.

```bash
set -o pipefail
akasha-cortex fragment - < document.md | akasha-cortex mutate
akasha-cortex fragment a.md b.md | akasha-cortex mutate
akasha-cortex fragment - a.md b.md < document.md | akasha-cortex mutate
```

Each batch commits independently. At end of input, Cortex writes suggested lexical
links for new Markdown memories. Use `akasha-cortex mutate --connect defer` to
postpone this work. Inspect structure without returning memory text with
`echo '{"aggregate":"structure"}' | akasha-cortex inspect`.
See [document identity and retries](docs/spec/memory.md#fragment-markdown)
before running a pipeline again.

## Review associations

For a short dream, run `akasha-cortex explore --batch --own`.
Review the union of ten neighborhoods, then connect, split, merge, correct or
retire memories in one `akasha-cortex mutate` request with the returned version as `base`. For a focused pass use
`akasha-cortex explore --from ID --limit 10` with a current memory ID. See [joint exploration](docs/spec/memory.md#joint-exploration)
for repeated batches.

See the [fictional year benchmark](https://github.com/akasha-app/akasha-cortex/blob/main/evaluation/README.md) to record and replay blind association edits.

## Development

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
