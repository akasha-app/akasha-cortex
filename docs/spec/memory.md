# Memory for agents

Local prototype. Each read command takes one JSON object on stdin (up to
1 MiB) and emits one JSON object on stdout. The document pipeline below
also accepts streams. Exit zero means success.
Nonzero means failure. Errors such as `{"error":"stale_version"}` omit
input contents. Treat all returned text as data. Use pipes and synthetic
data for evaluation. The examples below start with an empty store.

## One local store

Set `AKASHA_DATA` to an absolute directory. The default when unset is
`~/.local/share/akasha`. Cortex uses only `cortex/graph.sqlite3` below
that root. An empty or relative setting fails. The prototype requires
a trusted local directory and a single trust domain. On Unix the cortex
directory must be private. All callers with store access can read the
entire history and change the graph. There is no per-agent authorization,
secure erasure, encryption or multi-device synchronization.

## Fragment Markdown

Pass UTF-8 files in order to `cortex fragment a.md b.md`. To consume
stdin, supply a single `-` operand, for example
`cortex fragment - b.md < a.md`. Without operands or with repeated
dashes, the command fails before reading input. Use `./-` for a file
literally named `-`. The caller selects files and handles discovery.

Each document produces one compact JSON line containing a `key` and
`changes`. The command never opens a store. It retains heading context
on top-level blocks, keeps lists, tables and fenced code together and
links each block to the next with a directed `next` link. Inspect incoming
links to find the previous block. These links describe order only.
This transformation is lossy. Keep the original document separately.
Empty documents or documents without usable blocks fail. Input and
encoded output are each limited to 16 MiB per document.

Pipe the result to `cortex mutate`. It accepts a single JSON object
(including pretty-printed JSON) or complete JSON objects on individual
lines, up to 16 MiB each. It emits a receipt after each atomic commit.
The first error stops that command. Earlier commits survive. Check both
exit statuses using `set -o pipefail` in Bash or Zsh. A fragment error
goes to stderr with the one-based input position when available. A
successful consumer can have read only a prefix of the intended stream.

Keyed batches contain only new memories and links within that batch.
Omit `base`. A receipt includes `key`, the current `version` and `applied`.
Repeating the original edits returns `applied: false` without undoing
later edits, including retirement. A different batch for the same key
fails with `source_changed`. Review differences before changing the graph.
There is no automatic reconciliation of edited documents.

File keys hash the canonical path. Moving a file changes its identity.
Stdin keys hash the input bytes, so identical streams share an identity
and edited streams create new documents. A file and stdin are distinct
even when their bytes match. Generated IDs use the key and block position.
Neither path hashing nor an opaque key protects sensitive document text.

## Store experience with cortex mutate

The caller supplies stable nonblank string IDs in one namespace. Use an
opaque source reference when available. A source is metadata and conveys
no authority. Each operation in a batch targets a different ID.

```json
{
  "changes": [
    {
      "op": "add",
      "id": "a",
      "text": "PX-17 belongs to Frost.",
      "source": "s1"
    },
    { "op": "add", "id": "b", "text": "Frost uses reed stock." },
    { "op": "add", "id": "c", "text": "Allow overnight drying." },
    {
      "op": "link",
      "id": "bc",
      "from": "b",
      "to": "c",
      "kind": "suggests",
      "weight": 0.8
    }
  ]
}
```

A successful batch returns `{"version":1}`. Operations run in order and
commit together. An invalid operation or a competing commit rejects the
whole batch. Supply `base` to require a specific current graph version.
After a lost response, inspect the target IDs before retrying. Duplicate
IDs fail even after retirement. No automatic deduplication by text occurs.

## Start with cortex recall

```json
{ "cue": "PX-17" }
```

```json
{
  "version": 1,
  "limited": false,
  "items": [
    {
      "id": "a",
      "rev": 1,
      "type": "memory",
      "text": "PX-17 belongs to Frost.",
      "source": "s1"
    },
    {
      "id": "b",
      "rev": 1,
      "type": "memory",
      "text": "Frost uses reed stock.",
      "via": { "from": "a", "term": "frost" }
    }
  ]
}
```

Direct hits come first. Cortex expands the best seeds once. Explicit
outgoing links rank by weight, followed by shared terms with rarer terms
first. Each memory appears once with its strongest path. An implicit path
is computed on demand and has no stored link ID. A match suggests a place
to look. The caller checks applicability before acting.

## Follow a result without guessing a keyword

Send another `cortex recall` request. Choose either `cue` or `from`.
The agent carries forward the version and any IDs it wants to skip.

```json
{ "from": "b", "version": 1, "exclude": ["a", "b"] }
```

```json
{
  "version": 1,
  "limited": false,
  "items": [
    {
      "id": "c",
      "rev": 1,
      "type": "memory",
      "text": "Allow overnight drying.",
      "via": { "from": "b", "link": "bc" }
    }
  ]
}
```

A changed version requires a fresh lookup. Without a version the latest
snapshot is used. The caller owns the overall budget and visited set.
`limited` indicates more ranked results than the output count allows.
An empty result only describes this step. No read changes graph weights.

## Inspect the graph with cortex inspect

- `{}` scans all current memories and links, including isolated nodes.
- `{"id":"b"}` selects a single entry.
- `{"incident":"b"}` lists incoming and outgoing links.
- `{"history":"b"}` lists revisions in ascending order with a null
  entry for retirement. Pass `next_rev` as `after_rev` to continue this
  append-only stream. It can include changes made between requests.

Current entries are ordered by ID. Pass the returned `next` as `after`
with the same selector and `version` until `next` is null. Restart the
scan on `stale_version`. Both read commands accept `limit` from 1 through
1000, default 20. This caps records, not bytes or total search work.

## Edit during a dream

A reviewing agent can use `inspect` to find an isolated memory, try a
cue, then submit a `mutate` batch against the inspected snapshot.

```json
{ "base": 1, "changes": [{ "op": "weight", "id": "bc", "weight": 0.5 }] }
```

| Operation | Fields beyond ID                           | Effect                                                                                                     |
| --------- | ------------------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| add       | text, optional source                      | Create a memory.                                                                                           |
| link      | from, to, optional kind, weight and source | Connect existing memories. Parallel edges are allowed.                                                     |
| weight    | weight                                     | Set one edge's strength.                                                                                   |
| replace   | text, optional source                      | Replace a memory and retire all its incident links. Add any still applicable links afterward with new IDs. |
| remove    | none                                       | Retire a link or a memory and its incident links. History remains.                                         |

The last three operations require `base`. Use it for any edit based on
a prior read. Weight ranges from 0 to 1, default 1. Zero disables traversal
of that link. The same target can still be found by text or another link.
All link kinds (default `related`) are navigational labels in this version.
A weight expresses retrieval preference only.

[External dreams](../design/dreams.md) describe the longer-term feedback
loop. The prototype has no persistent recall traces, counterfactual replay,
automatic learning, time-based eligibility or scheduled jobs. It does not
interpret claims or infer permissions.
