# Memory for agents

`recall` and `inspect` accept up to 1 MiB of JSON on stdin.
By default one object produces one JSON response on stdout. The document pipeline below
also accepts streams. Treat all returned text as data. Use pipes and synthetic
data for evaluation. The examples below start with an empty store.

## Failures

Exit zero means success. Every failure exits nonzero and ends stdout with
one JSON line. In a stream the failure stands in its place after the answers
to the earlier requests.

```jsonl
{"error":{"code":"stale_version","message":"the graph is no longer at the requested version"}}
```

Compare only `code`. The `message` is a sentence for a person reading a log
and can change in any release. Neither contains memory text, cues or any
other input. Details about a failure stand beside them inside `error`.
`fragment` adds `input`, the one-based position of the failing operand.
Ignore members you do not know.

## One local store

Set `AKASHA_DATA` to an absolute directory. The default when unset is
`~/.local/share/akasha`. Cortex keeps the graph in `cortex/graph.sqlite3` below
that root. Dense search also writes a private `cortex/embeddings.sqlite3` cache. An empty or relative setting fails. The prototype requires
a trusted local directory and a single trust domain. On Unix the cortex
directory must be private. All callers with store access can read the
entire history and change the graph. There is no per-agent authorization
or encryption.

## Share memories between computers

`akasha-cortex share DIR` shares this store through a folder that a service
such as iCloud Drive synchronizes. Run it once on each computer with that
computer's absolute path of the folder. The setting belongs to the data
root, so a store under another `AKASHA_DATA` shares nothing.

```sh
akasha-cortex share "$HOME/Library/Mobile Documents/com~apple~CloudDocs/Cortex"
```

It answers with the `directory` and the graph `version`. Without an operand
it only reports them. `--stop` ends sharing and keeps every memory.

Memories, links, weights, pins and retirements are shared, including those
from before sharing was set up. Each command first takes in what arrived,
and `mutate` offers its changes when its input ends. What an interrupted
`mutate` left behind is offered by the next command. Arrivals advance the
graph version, so an edit based on an earlier read can fail with
`stale_version`.

Changes made apart are all kept. Where two changed the same entry, the
change made later wins, even if it is offered first. This includes two computers that chose the same new ID for
different memories, so use IDs that do not collide. A link stays out while
one of its memories is retired or has not arrived.

Versions, history, batch keys and the record of imported documents stay on
one computer. Import a given document on one computer only, or its blocks
can appear twice. Semantic search needs its model on every computer.

Whoever can read the folder can read every shared memory, including retired
text that was not [erased](#erase-a-memory-for-good). On Unix Cortex creates a missing folder for its owner alone and leaves
the permissions of an existing one. `sharing_error` means that the folder
could not be read or written. Changes already reported as committed are
kept and offered later.

## Read the memories of another secretary

Cortex can also answer from the memories of other records, such as those of
the secretary at home when this is the one at work. It never changes them.
The person names them in `records.json` in the data root. No command of
Cortex writes this file.

```jsonl
{"version":1,"name":"work","read":{"home":{"cortex":"/home/me/Shared/home/cortex"}}}
```

`name` is the name of this record. `cortex` is the absolute path of the folder
that the other store [shares](#share-memories-between-computers) its memories
through. `archive` beside it is the folder of its documents, which Cortex does
not read. A record has at least one of the two. A name contains no slash and
no colon. A file that says anything else, or that names the folder this store
itself shares through, fails with `invalid_configuration`. So does
any folder, this store's shared one or one to read, that lies in
`cortex/records` in the data root or holds it, since Cortex keeps and deletes
its copies there.

Cortex reads the file and what arrived in the folders at each command that
reads or changes memories. It writes nothing to these folders and needs no
permission to. What it needs of a record it keeps below its own directory,
apart from its own memories, and it never offers any of that to the folder it
shares. After a record is taken out of the file, the next command deletes the
copy. What was [erased](#erase-a-memory-for-good) in the other record is
erased from the copy, vectors included, when the erasure arrives.

`recall`, `inspect` and `explore` answer from every record. Each item and link
of another record names it in `record`. An own one has no such field.

```jsonl
{"id":"dry","record":"home","rev":1,"text":"Allow overnight drying.","type":"memory"}
```

- All memories are ranked in one list, which `limit` applies to. The own
  record comes first on a tie and in a listing. Links stay within a record.
- `"record":"home"` restricts a request to that record, and the own name to
  the own one. For `explore` this is `--record home`, and `--own` is the own
  record without its name. Any other name fails with `unknown_record`.
- An ID alone means an own memory. `from`, `id`, `ids`, `incident` and
  `history` need `record` to mean another one, as `--from` needs `--record`.
  `since` and `aggregate` also concern the own record unless `record` says
  otherwise.
- Where an answer gives an ID alone, as with `ids_only`, `next` or the changes
  against a `baseline`, it cites a memory of another record as
  `home/cortex:dry`. `exclude`, `after` and `baseline` take the same form. While
  `home` is read, this form always means its memory, also where an own ID is
  spelled like it.
- `version` is that of the own record, or of the one a request is restricted
  to. A change in another record does not make it stale. For a version to pin
  the whole answer, ask for one record at a time.
- A record that cannot be read completely is left out and listed, as in
  `"unreadable_records":["home"]`. A request for that record alone fails with
  `unreadable_record`.

A `mutate` batch, an import or an `erase` request that names another record
fails with `foreign_record`, whether in `record` or by citing a memory there
as an ID. So does `share` with the folder of another record. A folder that
meets `cortex/records` is an `invalid_shared_directory`. The `source` of
an own memory may cite one.

## Install resources

`akasha-cortex install` reads arguments only. It returns a JSON object
with an `installed` field on success. Neither operation edits the graph.

- `skills DIR` writes `akasha-cortex/SKILL.md` and
  `akasha-cortex-dream/SKILL.md` under DIR from the binary. It skips
  identical files. A differing file or symlink at a skill directory or
  file produces `skill_conflict`. Earlier writes can remain. See the
  [Claude Code and Codex examples](../../README.md#install-agent-skills).
- `model` installs [multilingual E5 INT8](../design/local-search.md#install-the-default-model)
  in `cortex/models/multilingual-e5-small-int8` under the data root.
  The first install requires HTTPS access. A failed download returns
  `download_error`. A missing or mismatched file in an existing model
  directory returns `invalid_model`. Reruns verify the two files locally.
  Builds without `local-search` return `local_search_disabled`.

## Fragment Markdown

Pass UTF-8 files in order to `akasha-cortex fragment a.md b.md`. To consume
stdin, supply a single `-` operand, for example
`akasha-cortex fragment - b.md < a.md`. Without operands or with repeated
dashes, the command fails before reading input. Use `./-` for a file
literally named `-`. The caller selects files and handles discovery.

Each document produces one compact JSON line containing a `key` and
`changes`. The command never opens a store. It retains heading context
on top-level blocks, keeps lists, tables and fenced code together and
links each block to the next with a directed `next` link. Inspect incoming
links to find the previous block. These links describe order only.
A leading YAML front matter block stays in one memory with its delimiters
and line breaks. Its fields do not become headings for the body.
Reimporting with a different parser can replace affected blocks and retire
their incident links. Use the same CLI version for repeat imports.
This transformation is lossy. Keep the original document separately.
Empty documents or documents without usable blocks fail. Input and
encoded output are each limited to 16 MiB per document.

Pipe the result to `akasha-cortex mutate`. It accepts a single JSON object
(including pretty-printed JSON) or complete JSON objects on individual
lines, up to 16 MiB each. It emits a receipt after each atomic commit.
The first error stops that command. Earlier commits survive. Check both
exit statuses using `set -o pipefail` in Bash or Zsh. When `fragment` fails
in a pipe, its [failure](#failures) arrives as the last line. `mutate` then
treats the stream as ended, initializes associations for the documents it
committed and fails with the same `code` and `input`. If that initialization
also fails, its origins stay pending and can be [resumed](#initialize-associations).

Each document receipt includes `key`, `version` and `applied`. Repeating
the current batch returns `applied:false` and preserves later dream edits.
For Markdown keys (`md:`), a new batch replaces this document's occurrences
and order. Blocks match on exact text including emitted headings. A moved
block keeps its memory ID. Equal blocks can share one memory across files.
`source` gives the first key in sorted order and `sources` lists all keys
when shared. Source filters match any key. When the last occurrence goes
away, the import retires the memory and incident links. Omission of a file
from a stream changes nothing about that file.

Replaying a known superseded batch fails with `key_reused`. For an
intentional return to that content, supply the current graph version as
`base`. An unseen older file cannot be distinguished from a new edit.
Other keyed batches are immutable and take no base. Reusing their key with
different content fails with `key_reused`.

File keys hash the canonical path. Moving a file changes its identity.
Stdin keys hash the input bytes, so identical streams share an identity
and edited streams create new documents. A file and stdin are distinct
even when their bytes match. Generated slot IDs use the key and block position.
Read durable IDs from the store after reconciliation.
Neither path hashing nor an opaque key protects sensitive document text.

### Initialize associations

At end of input, a Markdown import processes pending memories together.
By default, lexical ranking creates up to two outgoing suggestions per
origin, with weights 1/2 and 1/3 in rank order. Skip self and existing
association pairs. `next` records order independently. A `suggested:lexical`
link can be reweighted or removed like any other association.
Cue lookup follows suggestions. Explicit ID traversal skips them.

Use `akasha-cortex mutate --connect METHOD` to select a policy explicitly.
This also opts new memories from unkeyed and immutable keyed batches into
initialization. Without the flag, those additions never enter the queue.
Only the first insertion can enqueue a memory. Replaying a key with a
different policy cannot enroll it retroactively.

For example, send one line to `akasha-cortex mutate --connect lexical`
and close stdin.

```jsonl
{"key":"akasha:1","changes":[{"op":"add","id":"obs","source":"opaque:1","text":"frost sample"}]}
```

| Method  | Effect on all pending origins in this store |
| ------- | ------------------------------------------- |
| lexical | Rank by BM25.                               |
| none    | Mark complete without adding routes.        |
| defer   | Keep pending for another invocation.        |

A separate final JSON line reports `method`, `version`, `created`, `pending`
and, when work was drained, `processed`. It appears for explicit policies
or when the default creates links. Use its version for subsequent edits.
Counts cover the whole store. Inspect links by origin to verify a particular
memory's outgoing suggestions.

The keyed receipt confirms the batch commit, including any pending origins.
It can arrive before initialization starts. Check the final report and exit
status for the requested policy. If output is lost or the process stops,
resend the identical batch with the same flag. An existing receipt gives
`applied:false` even when the final pass still has work to do. With a known
commit, resume interrupted or deferred work directly with
`akasha-cortex mutate --connect lexical </dev/null`. Completing a pass closes
those origins even if no candidate matched. Changing the method later
does not rebuild completed routes. Compare methods on independent copies.

## Store experience with akasha-cortex mutate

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
    { "op": "link", "id": "ab", "from": "a", "to": "b" },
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

## Start with akasha-cortex recall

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
      "via": { "from": "a", "link": "ab" }
    }
  ]
}
```

A cue searches the current memories and follows one weighted outgoing
step from the best 20 matches. Without optional resources, Cortex uses BM25 over words
and non-ASCII bigrams. With [local resources](../design/local-search.md),
the same request can use a Japanese dictionary and semantic evidence.
A link that improves a rank appears in `via`. Check applicability at the
source before acting. The examples assume no optional resources.

## Compare recall results

Send one object per line to share a snapshot, indexes and local model.
Read one response per input in order. Each request can pin `version`.
Check exit status because a later error can follow earlier responses.

```jsonl
{"cue":"Frost","limit":2,"ids_only":true}
{"cue":"Drying","limit":2,"ids_only":true,"baseline":["a","b"]}
```

`ids_only` replaces `items` with ordered `ids`. Supply the saved ordered
IDs as `baseline` to get `added`, `removed` and `moved` (ID and one-based
`from` and `to`). These refer to the result window. Losing a position
does not mean that the memory was deleted. The caller keeps baselines
and controls the comparison. Version checks cannot replay a past query.

## Follow a result without guessing a keyword

Send another `akasha-cortex recall` request. Choose either `cue` or `from`.
A `from` step returns explicit outgoing routes by weight and then memories sharing rare terms. It needs no encoder. The agent carries forward the version and any IDs it wants to skip.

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

## Discover a neighborhood with akasha-cortex explore

```sh
akasha-cortex explore
akasha-cortex explore --from b --limit 10
akasha-cortex explore --sources-from scope.json --version 8
```

This command takes options and reads no stdin. Omit `--from` to let Cortex
choose a memory. It currently samples at random, including isolated entries.
Repeats are possible. Pass `--seed N` (unsigned 64-bit integer) to
reproduce the starting draw for the same
snapshot, scope, options and binary. An explicit `--from` still sets the
starting point. This option has no effect on stored links. Use `--version` to require the current generation.
`--limit` accepts 1 through 1000, default six including the seed.
Repeat `--source KEY` or use `--sources-from FILE` for a JSON array of
source keys up to 1 MiB. An empty array selects nothing. Avoid sensitive
values in command arguments as they can appear in process listings. An empty sample returns
empty lists. An absent or out-of-scope explicit seed returns `missing_memory`.

One snapshot supplies `version`, `items`, `links` and `limited`. The seed
comes first. Alternate distinct adjacent memories in ID order with
unconnected search matches for the seed text, then exhaust the remaining
list up to the budget. Use [semantic ranking](../design/local-search.md) when a local encoder is configured, otherwise BM25. Exploration
includes incoming, outgoing, disabled, parallel and document-order edges
between the seed and returned memories. An item need not have a stored link.
A [pinned](#read-the-pinned-memories) memory carries `pinned:true`.

A source list filters memories and edges by their own source before
ranking. Unattributed records are excluded. A scoped view can miss links
even when both endpoints are visible. These selectors do not grant access.

### Joint exploration

```sh
akasha-cortex explore --batch --seed 1
akasha-cortex explore --batch --seed 1 --offset 10
```

`--batch` draws up to ten distinct starts, takes `--limit` items from
each (default six), and returns their union once in the usual response.
Process starts first, then each successive rank in start order. Include
all in-scope links between displayed memories within the byte budget.
There is no distinguished first cue in this
mode. Do not combine `--batch` with `--from`.

For repeated batches, choose a fixed unsigned seed and advance `--offset`
by ten. The offset counts distinct starts in the stream of consecutive
seeds, skipping repeated draws. It requires both `--batch` and `--seed`.
The result is empty after the last start. Link edits preserve start order.
Restart after changing the scoped memory IDs. Without an explicit seed
each invocation starts a fresh sample.

### Output limits

The entire response including newline fits 16 KiB for a single neighborhood
or 160 KiB for a joint batch. Text previews stop at
a UTF-8 boundary within 2,048 bytes and carry `truncated:true` if shortened.
`limited:true` signals a shortened preview or omitted candidates or edges.
An oversized seed identity returns `seed_too_large`. Read full records or
incident links separately when necessary. A missing edge in a partial view
does not establish that the edge is absent. Use this snapshot's version
as the base for any [edit](#edit-during-a-dream).

## Inspect the graph with akasha-cortex inspect

- `{}` scans all current memories and links, including isolated nodes.
- `{"id":"b"}` selects a single entry.
- `{"incident":"b"}` lists incoming and outgoing links.
- `{"history":"b"}` lists revisions in ascending order with a null
  entry for retirement. Pass `next_rev` as `after_rev` to continue this
  append-only stream. It can include changes made between requests.

Current entries are ordered by ID. Pass the returned `next` as `after`
with the same selector and `version` until `next` is null. Restart the
scan on `stale_version`. `recall` and `inspect` accept `limit` from 1 through
1000, default 20. This caps records, not bytes or total search work.

### Select and summarize

Combine `ids`, `sources`, `type`, `pinned`, case-sensitive literal `contains` on
memory text, `incident` and exclusive `since` by intersection. Empty
arrays select nothing. Use `id` alone instead of `ids` or `incident`.
Use `type` to select `memory`, `link` or `retired`. With `since`, set
`changes:true` to include retirements. Only the latest revision per ID
appears. Tombstones lack source and endpoint fields. For a complete
change check omit filters on missing fields. Use history separately.

- `{"aggregate":"count","group_by":"type"}` returns a version, total
  `count` and optional `groups`. Omit pagination and projection for counts.
- `{"sources":["s1"],"fields":["id","rev","bytes","outgoing"]}` returns
  selected attributes. All record fields are selectable. Computed
  `bytes` counts UTF-8 text bytes and `outgoing` counts active outgoing
  links other than document order, across the whole snapshot.
- `{"since":1,"changes":true,"stream":true,"limit":100}` emits JSONL
  pages from a single snapshot. Check exit status and final null `next`.

### Read the pinned memories

A cue finds a memory only when the task resembles it. A rule that holds
for every task cannot rely on that. Pin such a memory and read all pinned
ones at the start of a session, before the first task is known.

```json
{ "pinned": true, "fields": ["id", "text"], "limit": 1000 }
```

Cortex marks and returns them. It never reads them by itself and sets no
limit on their size, so keep the set small. Pinning does not change how
`recall` ranks a memory.

## Edit during a dream

A reviewing agent can use `inspect` to find an isolated memory, try a
cue, then submit a `mutate` batch against the inspected snapshot.

```json
{ "base": 1, "changes": [{ "op": "weight", "id": "bc", "weight": 0.5 }] }
```

| Operation | Fields beyond ID                           | Effect                                                                                                     |
| --------- | ------------------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| add       | text, optional source and pinned           | Create a memory.                                                                                           |
| link      | from, to, optional kind, weight and source | Connect existing memories. Parallel edges are allowed.                                                     |
| weight    | weight                                     | Set one edge's strength.                                                                                   |
| pin       | pinned                                     | Pin a memory or, with `false`, unpin it. Its links stay.                                                   |
| replace   | text, optional source and pinned           | Replace a memory and retire all its incident links. Add any still applicable links afterward with new IDs. |
| reword    | text                                       | Say the same thing better. Source, pin and links stay.                                                     |
| merge     | into                                       | Retire a duplicate and move its links to the memory named by `into`.                                       |
| remove    | none                                       | Retire a link or a memory and its incident links. History remains.                                         |

Use `replace` when the fact changed, since its source and links may no
longer apply, and `reword` when only the wording did. After a `merge` the
memory that stays keeps its own text and source, and `sources` lists those
of both when they differ. It becomes pinned if the duplicate was. Links between the two and document order disappear. Where
both had a link of the same kind to or from the same memory, the stronger
one stays with the sources of both.

A memory that took in blocks of several documents is retired by an import
only when every one of them dropped its block. An import never retires a
memory that no import made, or one that has a source other than a document.
Only the computer that merged a block knows which memory stands for it.
Elsewhere the memory stays even when its documents drop the block.

A replaced memory stays pinned unless `pinned` says otherwise. Every
operation except `add` and `link` requires `base`. Use it for any edit based on
a prior read. Weight ranges from 0 to 1, default 1. Zero disables traversal
of that link. The same target can still be found by text or another link.
The default kind is `related`. Cue lookup skips `next` links.
ID traversal still includes them.
A weight expresses retrieval preference only.

[External dreams](../../skills/akasha-cortex-dream/SKILL.md) describe the longer-term feedback
loop. The prototype has no persistent recall traces, counterfactual replay,
automatic learning, time-based eligibility or scheduled jobs. It does not
interpret claims or infer permissions.

## Erase a memory for good

`remove` and `replace` keep the old text in the history. When something was
recorded that must not be kept, such as a password, use `akasha-cortex erase`.

`find` names every entry that holds a text or held it once. It does not
answer the text.

```json
{ "find": "overnight" }
```

```json
{ "version": 2, "items": [{ "id": "c", "current": true }] }
```

`ids` erases the entries it names.

```json
{ "ids": ["c"] }
```

```json
{ "version": 3, "shared_files_left": 0 }
```

This removes every revision of these entries, the copy kept of an imported
block, all cached vectors and what this computer wrote to the shared folder.
It also works on a retired entry. Links of an erased memory are retired. An
unknown ID fails with `missing_entry` and nothing is erased. An erasure
cannot be undone, needs no `base`, and the ID can never be used again. The
ID itself stays, as do IDs in the history of links.

Every computer that shares the store erases the entry when it next runs
Cortex, and an edit made there in the meantime does not bring it back.
`shared_files_left` counts the files of other computers that can still hold
it. Send the same request again to check. A version without `erase` only
retires the entry and keeps its text, so update every computer.

To keep what is still true, add a clean memory and
[merge](#edit-during-a-dream) the other one into it, which moves the links.
Then erase the old ID. Remove the text from a source document too, or a
later import can bring it back.

Cortex cannot reach backups, snapshots, earlier file versions that a
synchronizing service keeps, a shared folder that is no longer set up,
blocks a disk has not overwritten, or the transcripts of agents that read
the text. A semantic search that was already running can put the vector of
the text back into the cache, though not the text. Change a leaked password
even after erasing it.

## Measure associations

Send `{"aggregate":"structure"}` to `akasha-cortex inspect`. Only `sources` and
`version` can accompany this selector. It returns a snapshot without IDs
or text. Ignore order, zero weights and self-loops. Use the strongest
weight per directed pair. Within a scope both endpoints and the link must
be visible.

- `memories`, `pairs`, `isolated` (no incoming or outgoing association),
  `no_outgoing`, `single` and `branching` describe coverage.
- `mean_weight` averages pairs. `mean_disparity` and `mean_concentration`
  average only origins with at least two destinations.
- `max_destination_share`, `destination_bits`, `mean_row_bits` and
  `effective_bits` use a uniform choice of active origin. Undefined
  statistics are null. Effective information requires two active origins.

For each branching origin normalize weights to probabilities. Disparity is
the sum of squared probabilities. Concentration scales this from zero for
uniform weights to one for a single dominant choice. Effective information
subtracts average per-origin entropy from destination entropy. A graph
where every origin chooses the same hub has zero effective information.
These numbers cannot identify a useful destination.
