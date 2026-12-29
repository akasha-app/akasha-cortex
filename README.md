# Akasha Cortex

Akasha Cortex is a local memory graph for Claude Code and Codex. Agents
can record a fact, find it again with a query and follow weighted links to
related memories. An external agent can review and edit the graph in
short passes called dreams. Cortex runs as a Rust CLI with no server.

This is an experimental build. Use fictional data. Anyone with access
to the files can read what a memory once said. Retiring a memory
does not erase it. [Erasing](docs/spec/memory.md#erase-a-memory-for-good) does. See the [agent protocol](docs/spec/memory.md).

## Install the CLI

Release targets are macOS on Apple Silicon and Linux on x86_64 or ARM64.
To [build from source](#development), use Nix or Cargo.

With [Homebrew](https://brew.sh):

```sh
brew install akasha-app/tap/akasha-cortex
```

Without it, download the archive for your platform and the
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
plugin carries the skills, and hooks that
[remind the agent](docs/spec/memory.md#remind-an-agent-by-itself) of pinned
memories when a session starts and of the memories a prompt is about. The CLI is
installed separately, as above.

### Claude Code

```
/plugin install akasha-cortex --marketplace akasha-app/akasha-cortex
```

### Codex

```sh
codex plugin marketplace add akasha-app/akasha-cortex
codex plugin add akasha-cortex@akasha-cortex
```

Codex runs the hooks once you have approved them with `/hooks`.

### Without plugins

The CLI can write the skills it was built with into a directory, for another
agent or a single project. It installs no hooks. Use either this or the plugin, or the agent sees
each skill twice.

```sh
akasha-cortex install skills .agents/skills
```

The [akasha-cortex](skills/akasha-cortex/SKILL.md) skill covers everyday recall,
and recording. [akasha-cortex-dream](skills/akasha-cortex-dream/SKILL.md)
guides an explicitly requested review. Neither schedules work or grants access.
`install skills` skips identical files and stops at a conflict without overwriting edits.

## Try a recall

Cortex keeps everything in `~/.local/share/akasha/cortex/`. Set `AKASHA_DIR` to
another absolute directory to move what Akasha keeps. The example uses a
temporary one.

```sh
(
  set -e
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  export AKASHA_DIR="$scratch"
  echo '{"changes":[{"op":"add","id":"a","text":"Frost uses reed stock."}]}' | akasha-cortex mutate
  echo '{"query":"Frost"}' | akasha-cortex recall
)
```

The result includes memory `a`. Text search and graph traversal work offline
without a model. Release and Nix builds include the CPU inference engine.
For optional semantic search, run this once.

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
| `recall`   | Find relevant memories or follow one          | `{"query":"Frost"}` or `{"from":"a"}` |
| `mutate`   | Apply a batch of changes                      | JSON or JSON Lines                  |
| `inspect`  | Read memories, history or counts              | `{}` for the first page             |
| `explore`  | Sample a neighborhood for review              | Options only                        |
| `erase`    | Remove a memory and its history for good      | `{"ids":["a"]}` or `{"find":"…"}`   |
| `hook`     | Remind an agent, called by the plugin         | What the agent tells its hooks      |

Run `akasha-cortex --help`, or `akasha-cortex recall --help` for one command, to
see what it accepts with an example that runs as it stands.

A failed command exits nonzero and answers on stdout, for example
`{"error":{"code":"empty_cue","message":"the query is blank"}}`.
Compare the code. The message is for people. A malformed request also names the keys
that are wrong and those the command accepts. See [failures](docs/spec/memory.md#failures).

## Several computers, and memories to read besides

Every memory is one file. To work on the same memories on several computers, put
them in a folder that a service such as iCloud Drive synchronizes, and name it on
each computer in `~/.local/share/akasha/cortex/config.toml`:

```toml
data = "~/Shared/Akasha/Cortex"
```

A reference is such a folder that is only read. At work, for example, Cortex can
answer from what it knows at home without ever writing there:

```toml
[references]
private = "/Volumes/Home/Akasha/Cortex"
```

See [the details](docs/spec/memory.md#where-memories-are-kept).

## See whether it helps

Cortex records on this computer what was recalled and what was found.
`echo '{"aggregate":"usage"}' | akasha-cortex inspect` shows the numbers, and
`usage = false` in `config.toml` turns it off. See
[the details](docs/spec/memory.md#see-whether-the-memories-help).

## Review associations

For a short dream, run `akasha-cortex explore --batch`.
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
| akasha-cortex-store    | The files of the memories, their past and conflicts    |
| akasha-cortex-recall   | Read-only lexical and associative ranking             |
| akasha-cortex-language | Optional dictionary, local inference and vector cache |
| akasha-cortex-mutate   | Pure batch validation and graph edits                 |
| akasha-cortex          | Process boundary, inspection, JSON and settings       |

Enter `nix develop` and run `just ci` for formatting, lint, tests and
a local release rehearsal. `just package` builds and tests only the
archive. Neither command publishes. See the [release procedure](docs/release.md).

## License

[MIT](LICENSE). Optional language assets have separate terms.
