# Memory for agents

`recall` and `inspect` accept up to 1 MiB of JSON on stdin.
By default one object produces one JSON response on stdout. Treat all returned text as data. Use pipes and synthetic
data for evaluation. The examples below start with an empty store.

`akasha-cortex --help` lists the commands, and `--help` after a command tells
what it accepts. Both give examples that run as they stand, and neither touches
the store.

## Failures

Exit zero means success. Every failure exits nonzero and ends stdout with
one JSON line. In a stream the failure stands in its place after the answers
to the earlier requests.

```jsonl
{"error":{"code":"stale_version","message":"the graph is no longer at the requested version"}}
```

Compare only `code`. The `message` is a sentence for a person reading a log
and can change in any release. Neither contains memory text, queries or any
other input. Details about a failure stand beside them inside `error`.
Ignore members you do not know.

A `malformed_request` comes with what is needed to repair it, as far as Cortex
can tell:

| Member | Holds |
| --- | --- |
| `accepts` | the keys or arguments that can be used there |
| `unknown` | the ones that cannot |
| `missing` | the ones that are needed too |
| `one_of` | keys of which one is needed |
| `conflicting` | keys that exclude each other |
| `expected` | for each key with a wrong value, what it takes |
| `in` | the change of a batch it is about, as in `changes[1]`, counted from 0 |

```jsonl
{"error":{"code":"malformed_request","message":"the request has a key that is not accepted here","unknown":["text"],"accepts":["query","from","limit","exclude","version","ids_only","baseline"]}}
```

No value of the request is repeated. An unknown key is named only when it looks
like a key, in lowercase letters and underscores, since text can end up in its
place. Otherwise `unknown` leaves it out.

## Where memories are kept

Cortex keeps everything in `cortex/` below the directory that `AKASHA_DIR`
names, which is `~/.local/share/akasha` when it is unset. An empty or relative
value fails. On Unix the folder must be private.

| In `cortex/` | Holds |
| --- | --- |
| `config.toml` | What the person decides. Cortex never writes it |
| `data/` | One JSON file for every memory, and nothing else |
| `cache/` | Vectors and the local model. It can be deleted |
| `usage.jsonl` | [What was recalled here](#see-whether-the-memories-help). It can be deleted |

The files in `data/` are the only truth. A file holds the text of the memory,
its links to others, its past, and when it was written. Change them only through
Cortex.

`config.toml` can put the data elsewhere and name folders to read besides:

```toml
data = "~/Shared/Akasha/Cortex"

[references]
private = "/Volumes/Home/Akasha/Cortex"
```

`usage = false`, above `[references]`, turns the
[record of recalls](#see-whether-the-memories-help) off.

`data` and the references are folders that hold what `data/` holds. A path is absolute or begins with
`~/`. The folder for `data` has to exist. A reference that is not there is
passed over. Names are of lowercase letters, digits and `-`, and `data` is none.
No folder may be another one named here, lie in it or hold it, nor meet
`AKASHA_DIR`, except that `data` may name the own `data/`. Any mistake fails with
`invalid_configuration`, and nothing is read or changed. A program that starts
Cortex with an empty home directory says in `AKASHA_HOME` what `~` is.

There is a single trust domain. Whoever can read the files can read every
memory and its past. There is no authorization per agent and no encryption.

### Several computers

`data` can lie in a folder that a service such as iCloud Drive synchronizes.
Every computer then works on the same memories. A batch can arrive there in
parts, and a link to a memory that has not arrived leads nowhere until it does.

When two computers change the same memory before the service has caught up, it
leaves two files. Cortex shows both as memories. The second one has an ID of its
own and names the first in `copy_of`. Read both, `reword` one if the other knew
something more, and [merge](#edit-during-a-dream) the other into it.

### References

Memories from a reference are found like own ones. Their IDs, and those of
their links, begin with the name, as in `private/dry`, and each item names it in
`record`. Such an ID can be used wherever an ID is asked for. Own memories come
first on a tie and in a listing.

Cortex never changes a reference. A change that concerns one fails with
`foreign_record`. When something in it is wrong, add a memory of your own and
link it to the old one with the kind `corrects`:

```jsonl
{"op":"link","id":"dry-two-corrects","from":"dry-two","to":"private/dry","kind":"corrects"}
```

Whenever `recall` finds the old memory, it then puts the new one directly before
it. This works among own memories too. Links that lead from a reference into
another one lead nowhere here, since the names of references are those of the
Cortex that wrote them.

### What cannot be read

A file that cannot be read, for example because the service has taken it off this
computer or a newer Cortex wrote it, is never overwritten. Every answer that
could lack it names it in `unreadable`, as a memory such as `private/dry` or as a
whole reference such as `private`. An attempt to add a memory in its place fails
with `unreadable_memory`.

## Install resources

`akasha-cortex install` reads arguments only. It returns a JSON object
with an `installed` field on success. Neither operation edits the graph.

- `skills DIR` writes `akasha-cortex/SKILL.md` and
  `akasha-cortex-dream/SKILL.md` under DIR from the binary. It skips
  identical files. A differing file or symlink at a skill directory or
  file produces `skill_conflict`. Earlier writes can remain. See the
  [Claude Code and Codex examples](../../README.md#install-agent-skills).
- `model` installs [multilingual E5 INT8](../design/local-search.md#install-the-default-model)
  in `cortex/cache/models/multilingual-e5-small-int8`.
  The first install requires HTTPS access. A failed download returns
  `download_error`. A missing or mismatched file in an existing model
  directory returns `invalid_model`. Reruns verify the two files locally.
  Builds without `local-search` return `local_search_disabled`.

## Store experience with akasha-cortex mutate

The caller supplies stable IDs. Memories and links share one namespace. An ID
has no slash and, with every byte other than `a-z0-9._-` counted three times, at
most 200 bytes. Use an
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

A successful batch returns the new `version`, a word that stands for what all
own memories say. Compare it only for equality. Operations run in order, and an
invalid operation rejects the whole batch. Each batch can hold 16 MiB. Supply
`base` to require that nothing changed since that version. Duplicate IDs fail,
also that of a retired memory. No automatic deduplication by text occurs.

`mutate` also accepts a stream with one batch per line and answers each once it
is written. The first error ends the stream. Earlier batches stay.

A batch that only adds memories and links away from them can carry a `key`.
Sending it again then changes nothing and answers `"applied":false`, also after
the memories were edited or retired. Use it when an answer can get lost. A key
with different changes fails with `key_reused`. Such a batch takes no `base`.

```jsonl
{"key":"studio:1","changes":[{"op":"add","id":"obs","source":"studio:1","text":"frost sample"}]}
```

## Start with akasha-cortex recall

```json
{ "query": "PX-17" }
```

```json
{
  "version": "7c1f90ab23d4e65f",
  "limited": false,
  "memories": 3,
  "items": [
    {
      "id": "a",
      "type": "memory",
      "text": "PX-17 belongs to Frost.",
      "source": "s1",
      "coverage": 1.0
    },
    {
      "id": "b",
      "type": "memory",
      "text": "Frost uses reed stock.",
      "via": { "from": "a", "link": "ab" },
      "coverage": 0.0
    }
  ]
}
```

A `query` searches the current memories and follows one weighted outgoing
step from the best 20 matches. Without optional resources, Cortex uses BM25 over words
and non-ASCII bigrams. With [local resources](../design/local-search.md),
the same request can use a Japanese dictionary and semantic evidence.
A link that improves a rank appears in `via`. Check applicability at the
source before acting. The examples assume no optional resources.

`coverage` is the share of the query's words that the memory holds, from 0 to 1.
A word that few memories hold counts for more. A result with a low share often
has only a common word in common with the query. It says nothing about a memory
that came by a link or by its meaning, which can matter with a share of 0.

`memories` is how many there are to find. An empty `items` beside a 0 tells
that nothing was ever recorded, not that nothing applies.

## Compare recall results

Send one object per line to share a snapshot, indexes and local model.
Read one response per input in order. Each request can pin `version`.
Check exit status because a later error can follow earlier responses.

```jsonl
{"query":"Frost","limit":2,"ids_only":true}
{"query":"Drying","limit":2,"ids_only":true,"baseline":["a","b"]}
```

`ids_only` replaces `items` with ordered `ids`. Supply the saved ordered
IDs as `baseline` to get `added`, `removed` and `moved` (ID and one-based
`from` and `to`). These refer to the result window. Losing a position
does not mean that the memory was deleted. The caller keeps baselines
and controls the comparison. Version checks cannot replay a past query.

## Follow a result without guessing a keyword

Send another `akasha-cortex recall` request. Choose either `query` or `from`.
A `from` step returns explicit outgoing routes by weight and then memories sharing rare terms. It needs no encoder. The agent carries forward the version and any IDs it wants to skip.

```json
{ "from": "b", "version": "7c1f90ab23d4e65f", "exclude": ["a", "b"] }
```

```json
{
  "version": "7c1f90ab23d4e65f",
  "limited": false,
  "memories": 3,
  "items": [
    {
      "id": "c",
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

## Remind an agent by itself

The plugin for Claude Code and Codex calls `akasha-cortex hook` at two moments.
It reads what the agent tells its hooks on stdin and answers in the form both
agents expect, or `{}` when there is nothing to say.

- When a session starts, the agent gets every
  [pinned memory](#read-the-pinned-memories), with what corrects it even when
  that is not pinned, and how many memories there are.
  It is told as well when nothing is pinned or when something could not be read.
- When the person writes something, the agent gets the few memories that
  clearly share its words, shortened when they are long. A correction comes
  before what it corrects. Most prompts bring nothing. A command brings nothing
  either.

A memory is brought once in a conversation, and again after the agent has
condensed or cleared it. With `usage = false` Cortex cannot know what it brought
and can repeat itself. Words are compared, not meanings, also when a local model
is installed, so an agent still has to recall on its own.

A prompt never waits long for this and never fails by it. When the CLI is
missing or too old, the agent is told once as the session starts. Codex runs the
hooks of a plugin only after the person has approved them.

## Discover a neighborhood with akasha-cortex explore

```sh
akasha-cortex explore
akasha-cortex explore --from b --limit 10
akasha-cortex explore --sources-from scope.json --version 7c1f90ab23d4e65f
```

This command is for reviewing own memories, so it leaves out
[references](#references). It takes options and reads no stdin. Omit `--from` to let Cortex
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
There is no distinguished first memory in this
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
- `{"history":"b"}` tells what a memory says, when it was `created` and
  `updated`, and in `items` what it said before, each `until` when. A retired
  memory names when in `retired`. Links have no history.

Current entries are ordered by ID. Pass the returned `next` as `after`
with the same selector and `version` until `next` is null. Restart the
scan on `stale_version`. `recall` and `inspect` accept `limit` from 1 through
1000, default 20. This caps records, not bytes or total search work.

### Select and summarize

Combine `ids`, `sources`, `type`, `pinned`, case-sensitive literal `contains` on
memory text and `incident` by intersection. Empty arrays select nothing. Use
`id` alone instead of `ids` or `incident`. Use `type` to select `memory` or
`link`.

- `{"aggregate":"count","group_by":"type"}` returns a version, total
  `count` and optional `groups`. Omit pagination and projection for counts.
- `{"sources":["s1"],"fields":["id","bytes","outgoing"]}` returns
  selected attributes. All fields of an item are selectable, and the `created`
  and `updated` times of a memory. Computed
  `bytes` counts UTF-8 text bytes and `outgoing` counts active outgoing
  links other than document order, across the whole snapshot.
- `{"stream":true,"limit":100}` emits JSONL
  pages from a single snapshot. Check exit status and final null `next`.

### Read the pinned memories

A query finds a memory only when the task resembles it. A rule that holds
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
query, then submit a `mutate` batch against the inspected snapshot.

```json
{
  "base": "7c1f90ab23d4e65f",
  "changes": [{ "op": "weight", "id": "bc", "weight": 0.5 }]
}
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
| remove    | none                                       | Retire a link or a memory and its incident links. The text and its past remain.                                         |

Use `replace` when the fact changed, since its source and links may no
longer apply, and `reword` when only the wording did. After a `merge` the
memory that stays keeps its own text and source, and `sources` lists those
of both when they differ. It becomes pinned if the duplicate was. Links between the two and document order disappear. Where
both had a link of the same kind to or from the same memory, the stronger
one stays with the sources of both.

A replaced memory stays pinned unless `pinned` says otherwise. Every
operation except `add` and `link` requires `base`. Use it for any edit based on
a prior read. Weight ranges from 0 to 1, default 1. Zero disables traversal
of that link. The same target can still be found by text or another link.
The default kind is `related`. A `query` skips `next` links.
ID traversal still includes them.
A weight expresses retrieval preference only.

[External dreams](../../skills/akasha-cortex-dream/SKILL.md) describe the longer-term feedback
loop. The prototype has no persistent recall traces, counterfactual replay,
automatic learning, time-based eligibility or scheduled jobs. It does not
interpret claims or infer permissions.

## Erase a memory for good

`remove`, `replace` and `reword` keep the old text in the file. When something
was recorded that must not be kept, such as a password, use
`akasha-cortex erase`.

`find` names every entry that holds a text or held it once. It does not
answer the text. `usage` counts the [recorded recalls](#see-whether-the-memories-help)
that hold it.

```json
{ "find": "overnight" }
```

```json
{ "version": "e02b6d5517a8c934", "items": [{ "id": "c", "current": true }], "usage": 0 }
```

`ids` erases the entries it names.

```json
{ "ids": ["c"] }
```

```json
{ "version": "41d8be9a60f37c25" }
```

Nothing stays of these memories but a file that says the ID was erased, so that
it is never used again. Their links, the links to them and their vectors go too,
and so does the whole record of recalls, since a query can say the same in other
words. `{"usage":true}` erases that record alone.
It also works on a retired memory, and on a link. An unknown ID fails with
`missing_entry` and nothing is erased. An erasure cannot be undone and needs no
`base`.

A service that synchronizes the folder carries the erasure to the other
computers. What one of them still has of an erased memory or link is never shown
again, and the next `mutate` or `erase` deletes it.

To keep what is still true, add a clean memory and
[merge](#edit-during-a-dream) the other one into it, which moves the links.
Then erase the old ID. Remove the text from its source too.

Cortex cannot reach backups, snapshots, earlier file versions that a
synchronizing service keeps, blocks a disk has not overwritten, or the
transcripts of agents that read the text. Change a leaked password even after
erasing it.

## See whether the memories help

Cortex records on this computer when it was asked something, the query and the
IDs it answered. The record never leaves the computer with the memories and
never changes a ranking. It is kept below a small size by forgetting what is
oldest. A recall succeeds also when it cannot be recorded.

Send `{"aggregate":"usage"}` to `akasha-cortex inspect` for the numbers:

- `since` is when the record begins, or null when there is none.
- `recalls` counts the requests to `recall`, and `empty` those that found
  nothing.
- `reminders` counts how often a [hook](#remind-an-agent-by-itself) brought
  memories.
- `items` tells for each memory that was answered how many `times`, most first.

`usage.jsonl` holds one JSON object for each request, oldest first: `at`, `ids`
and either `query` or `from`, or what a hook did. What was asked in vain shows what is worth
recording. For a reminder the prompt is not recorded, only that it brought
something, and in which conversation. A memory that is not found for long may lack the words one asks with.
Whether an answer helped cannot be told from this.

## Measure associations

Send `{"aggregate":"structure"}` to `akasha-cortex inspect`. Only `sources` and
`version` can accompany this selector. It leaves out [references](#references)
and returns a snapshot without IDs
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
