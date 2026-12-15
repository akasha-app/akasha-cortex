# Import again, connect once, keep learning

An agent can feed the same documents to Cortex
whenever it wants. Reuse what the store already knows. Give new memories
a few editable routes into the graph. Let a short [dream](dreams.md)
try different routes without having to rebuild the starting arrangement.

The [CLI contract](../spec/memory.md#fragment-markdown) covers the
implemented subset. The prototype matches exact heading-qualified text
within one trust domain. It records current occurrences, keeps document
order as source-tagged links between memories and uses the graph version
for guarded edits. It does not infer independent evidence, dates, permissions
or equivalent claims. Identical wording can hide different contexts.
A shared memory can expose several documents' routes in an unrestricted
view. Existing distinct IDs from older stores remain distinct on migration.

The first implementation drains all pending work at end of input. Bounded
drains, explicit source withdrawal, occurrence-level traversal and tracking
dependencies of derived summaries remain design goals. Equal vectors share
ranking work in memory. They do not force a merge or deduplicate the
persistent encoder cache by vector value.

## What should become one?

Consider three entries in a fictional studio.

- A job sheet says “Frost proofs need overnight drying.”
- A dispatch note repeats the same instruction.
- A sample sheet says “Frost proofs need no overnight drying.”

The first two can share one reminder when their conditions agree. Keep both origins so a later change
to the job sheet affects only its contribution. A copied instruction has
one underlying origin. A second independent observation can support the
same reminder. The third entry could be an exception, a contradiction or
a correction. The graph should preserve all three occurrences even if
the encoder produces exactly the same vector for all three.

Use two identities already needed for [learning](learning.md).

- **Occurrence.** Which source revision supplied this fragment, in what
  context and when? Keep its locator, lineage and document order here.
- **Memory.** What can be retrieved and edited together? Keep an opaque
  stable ID, the qualified meaning and the links that dreams can change.

Several occurrences can point to one memory. Two separate events with
the same wording still count as two events. They can share a representation
without losing dates, frequency or the ability to correct either one.

### Coalesce at the cheapest valid level

| Match                                                                              | Automatic action                                                                                                      |
| ---------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| Same occurrence and unchanged content                                              | Reuse its binding. No new evidence, freshness, votes or edges.                                                        |
| Same complete text and equivalent known context, or the same fully specified claim | Reuse the memory and attach a distinct occurrence if needed.                                                          |
| Identical vector under the same encoder and preprocessing                          | Store and score the vector once within its disclosure partition. Keep the eligible members behind it.                 |
| Similar wording or nearby vectors                                                  | Offer a connection. A dream can combine equivalent memories or create a shared cue while keeping exceptions distinct. |

For exact text reuse, compare the full contextual block, including heading,
subject, scope, validity and disclosure boundary. Verify equality after
a hash match. When context is missing, reuse the bytes and search features
but keep distinct occurrences separately addressable. Never let a hash,
floating-point vector or document position serve as a permanent memory ID.

An equal vector is sufficient to consolidate **search work**. It cannot
tell which source, date or exception applies. Expand tied members before
the final cutoff, collapse by memory ID and preserve conflicting alternatives.
If the budget hides alternatives, indicate incompleteness. An encoder
upgrade can regroup vectors without merging or splitting the graph.
No vector is required for repeat import.

## One path through ingestion

Keep the existing `fragment | mutate` pipeline. The caller need not check
whether a file is new. The following changes belong behind that interface.

1. **Read a complete source.** Keep the source key separate from the
   content digest. Compare with its current accepted document, including
   the fragmenter version. An exact retry can return immediately. Exclude
   derived links and dream edits from the document digest.
2. **Reconcile the occurrences.** Match unchanged contextual blocks even
   when a paragraph was inserted above them. Match repeated equal blocks
   one to one. Preserve multiplicity. If matching is ambiguous, detach
   unmatched occurrences and attach the new ones without transferring
   unrelated edits by position. Recompute `next` on occurrences. A shared
   memory does not join the reading order of two documents.
3. **Update support.** An edited document replaces only its own bindings.
   Unchanged memories keep their IDs and weights. Changed meaning can
   bind to another existing memory or create a new one. When the last
   eligible support disappears, stop serving dependent claims and routes.
   Keep unrelated support. A dream's summary is not independent support
   for the evidence that produced it.
4. **Commit one document atomically.** Include the current digest and
   bindings in that commit. A failed read, partial selection or omitted
   file is never evidence that a document was deleted. An explicit source
   withdrawal is a separate operation. The unchanged retry must also
   respect prior erasure and retirement.

File inputs already have a stable key under a stable path. A rename may
add another occurrence, but need not duplicate the memory. Anonymous stdin
has no stable identity across edits. Treat changed bytes as another source
unless a caller supplies a stable source key. A stale retry of an older
snapshot and an intentional return to its contents look identical without
ordering information. Require the expected current source revision for
ambiguous replacements. Do not infer event time from ingestion order.

Example: ingest blocks A and B, adjust B's link during a dream, then
ingest X, A and B. Only X needs a starting neighborhood. If a second
document still supports B when the first changes B to C, B survives
alongside C. Repeating either current document adds no work to the graph.

## Give a new memory somewhere to start

Use the same candidate providers as [local search](local-search.md).
Generate candidates from content alone, before following existing links.
Rank lexical matches with BM25 and, when configured, retrieve semantic
neighbors from a local encoder. Use the existing rank fusion for two
lists, once per distinct target. A single hit in both channels produces
one association. Without model resources use lexical search alone.

For the first experiment take the best two distinct eligible neighbors
and initialize weight to `1 / (1 + rank)` with one-based rank. This gives
0.5 and about 0.33. These values express a starting preference in the
current ranker. They are not calibrated relevance or truth probabilities.
Rank avoids comparing raw cosine and BM25 scores. It also assigns the
same top weight to a poor match and an excellent one. Compare that cost
with equal weights and score-based initialization. The fan-out and weights
are experiment settings, not requirements for a valid memory.

Use one ordinary directed link per proposed pair, marked as a suggested
association with its initial method and endpoint revisions. New memory
points to existing neighbor. A pre-existing route for that pair, including
one deliberately set to zero, takes precedence. Document order is separate.
No self-links or duplicate votes. Do not infer the reverse meaning.
A dream can see incoming edges in `explore` and add a useful reverse
route. Compare symmetric initialization separately: an old project cue
can otherwise miss a new exception. A first memory with no candidate
stays searchable without inventing a link.

### Run the expensive part once

Commit the observation first. Keep a pending initialization marker for
each genuinely new memory revision in the same transaction. A short-lived
writer can process pending work once after its input stream ends. Build
or reuse one index for the batch. Include peers from that batch so early
documents can find later ones. Do not reload the graph or start an encoder
per block. Ordinary recall and dreams need not wait for completion.

Compute outside the writer transaction. Before committing, check current
endpoint revisions, eligibility and pending status. Commit generated edges
and clear the marker together, even for an empty result. A crash leaves
unfinished work for a later writer. A dream touching a pending origin
takes precedence and closes its initialization. A competing update must
not resurrect a rejected route. This is a per-revision work flag, not a
permanent record of every pair ever considered.

A repeat import can drain unfinished work. A different document can
supply another occurrence without reopening a completed initialization. It never reinitializes an
already processed memory because its weight fell, a link disappeared or
the model changed. If initial processing was lexical only, a later dream
can explore semantic candidates. Index rebuilding cannot overwrite learned
weights. Consider a bounded drain if end-of-input latency becomes a problem.
Measure the cost of exact vector comparisons on large imports before
choosing an approximate index. The number of retained links is linear
for fixed fan-out, but exhaustive candidate scoring can still be quadratic.

## Keep discovery open

`explore` already samples a seed or accepts `--from`. It can also sample
an unlinked eligible memory **inside** the response when room permits.
Replace the last suggested neighbor, never the seed. Avoid duplicates and
self-pairs. Show why the item appeared. Sampling is ephemeral. It never
changes ordinary recall, stored weights or evidence. If every eligible
neighbor is already present, return the ordinary view.

In this design a fragment is the addressable unit of memory. Its source
occurrences remain distinguishable when [a dream changes fragments,
links or weights](dreams.md#three-things-a-dream-can-change).

The usual dream still needs one read and at most one write. It can use
`weight` or `remove` on a suggestion, create a reverse link, add a new
association or restructure memory. Repeated retrieval never strengthens
a route on its own. A link is a reason to look. It cannot authorize an
action, settle a contradiction or expand the audience of either endpoint.

Try these links in the graph profiles first. Preserve the default
retrieval control by excluding machine suggestions from classic traversal
until explicitly enabled. Today classic traversal follows all positive
links, so adding a new kind alone would change that control. A profile
must be able to ignore suggestions for comparison. Keep direct lookup
available even when a bad route consumes the rest of the result budget.

## Implementation order

1. Reconcile repeated and edited documents without changing recall policy.
   Test retries, moves within a document, copied evidence, contradictory
   clauses, withdrawal and a lost receipt after a dream edit.
2. Seed lexical links once. Test empty stores, bulk peers, interrupted
   initialization and competing edits. Add optional local vector reuse
   and semantic candidates behind the same interface.
3. Add ephemeral exploration. Run the [initialization comparison](evaluation.md#separate-initialization-from-learning)
   before choosing defaults. Keep random persistent links as a control.
