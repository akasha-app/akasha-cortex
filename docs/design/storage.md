# Storage and control of retained memory

## Start from the workload

A short-lived process needs a fast cold open, indexed point reads by ID,
time and scope, top lexical hits and a few bounded adjacency lists. Writes
append small observations and feedback, occasionally invalidating a large
dependency closure. A batch scans time ranges and stages replacement
indexes while several callers read. Erasure needs a reverse route from an
origin to every derivative. These needs put throughput on only one side
of the decision.

| Candidate                          | Access pattern it favors                                                             | Cost or reason to reconsider                                                                                                                             |
| ---------------------------------- | ------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Files and an in-memory scan        | Tiny stores, portable inspection, cheap first experiment                             | Cold parsing grows with history. Atomic changes across provenance, indexes and erasures need a protocol. Keep as the correctness oracle.                 |
| Embedded SQLite with optional FTS5 | Transactional revision and edge tables, range scans, indexed joins, lexical top hits | One writer in WAL mode. Measure lock waits, checkpoint stalls, tokenization and high-degree expansion. First prototype candidate.                        |
| Server relational database         | Concurrent writers, centralized policy, large shared joins                           | Operations, credentials and connectivity conflict with standalone use. Revisit only if independent writers must coordinate online.                       |
| Native graph database              | Deep variable-length traversal and path queries                                      | Compare an embedded variant if adjacency dominates. Measure text integration, temporal filtering, deletion and startup before paying for another engine. |
| Ordered embedded KV store          | Prefix scans for adjacency and sequential event ingestion                            | Requires explicit reverse and secondary indexes, consistency checks and search integration. Try if relational overhead dominates bounded walks.          |

Compare using the [same traces](evaluation.md). For vectors start with exact
local search on permitted slices. Try an approximate index only after
measuring recall loss, memory, update and removal latency. Version the
encoder and rebuild on changes. Never mix incompatible embedding spaces.
For [Japanese text](recall.md#one-japanese-analysis-path), compare
pretokenized word and bigram postings. Include cold dictionary loading
and index migration in the operating cost.
See [SQLite constraints](../references/prior-work.md#storage-evidence).

## Candidate local layout

Use the [shared root contract](../spec/memory.md#one-local-store). Resolve
home through the host, including on Windows. Use native path joins, private
creation permissions and checks against symlink or reparse-point escape.
A data root is a location, never a synchronization mechanism. Require a
supported local filesystem for WAL. Do not copy an open database as a unit
of interchange.

Within each isolation boundary, retain admitted observations or minimal
evidence handles, revisions, justifications, policy labels, feedback,
corrections and withdrawal markers as required by current claims and policy.
Source documents remain outside. A dream needs no recovery image of the
previous graph. Rebuild lexical postings, vector indexes, adjacency caches
and score projections from retained inputs and pinned algorithm versions. If evidence expires, downgrade claims
that can no longer be justified and disclose lost replay fidelity.

Index both directions of support, edges by source and type, revisions by
subject and effective time, feedback by round and target, and pending
conditions by trigger and due time. Commit a mutation, its idempotency key
and invalidation fence together. If a large closure cannot be invalidated
in time, withhold the affected partition until rebuilt. Never read a stale
projection past the fence. Use short writer transactions, bounded retries
and generation checks on publication. Pin a read snapshot but honor later
revocations before release. Test crash recovery at each publication boundary.

## Disclosure follows provenance

A single-user process with unrestricted filesystem access can read its own
store. CLI flags cannot confine that process. For mutually distrustful
callers use OS-enforced isolation and separate stores or keys under a trusted
launcher. If the caller can bypass that launcher, restrict use to the same
trust domain. This remains an integration requirement.

Reject excluded inputs, credentials and unknown authority before logging
or indexing. Pattern checks are only a backstop. For each justification
intersect audiences and purposes across its jointly required inputs,
including feedback and edge endpoints. Inherit their earliest retention
limit. For established claims keep the narrowest supported applicability.
Only a [labeled hypothesis](learning.md#generalization-without-wider-disclosure)
may propose broader applicability. Quarantine an empty permission intersection.
If several justifications independently suffice, reconstruct the answer
from the visible ones only. Hidden support must not change even the
confidence, wording or ordering of an independently visible claim.
A summary, learned alias, vector, trace or aggregate can disclose its sources.
Never train a shared ranking signal across those boundaries.

Search eligible partitions first. Hidden items must not affect document
frequencies, graph degrees, cache keys, counts, explanations or the ordering
seen by a less privileged caller. Prefer separate indexes for fixed audiences.
For ad hoc intersections use an authorized scan or abstain. Test by changing
only hidden data. Timing leakage and the cost of many partitions remain open.
Prevent raw input, model prompts and result bodies from entering ordinary logs.

## Four different requests

| Request                       | Effect                                                                       | Recovery                                                        |
| ----------------------------- | ---------------------------------------------------------------------------- | --------------------------------------------------------------- |
| Forget through disuse         | Reduce ordinary recall or move to a cold tier                                | An authorized targeted query can recover it.                    |
| Expire or supersede           | Remove from current answers for the affected interval                        | Historical inspection remains possible with current permission. |
| Reconsider a poor association | Revise current memory using available evidence                               | No prior arrangement is guaranteed to survive.                  |
| Erase                         | Fence reads and re-imports, then purge the selected origin and its influence | No undo of erased data.                                         |

For erasure, enumerate revisions, derivative fragments, edges, learned
weights, replay samples, traces, exports, replicas, backups, temporary files,
journals and search indexes. Recompute mixed derivatives from surviving
evidence or discard them. Rebuild into a clean store where necessary.
A row deletion or SQLite secure deletion alone cannot certify removal.
Consider per-partition encryption and key destruction only if all key copies
and plaintext spill locations are controlled. Shared keys complicate selective
purge. Physical media and unmanaged copies may remain unverifiable.

Keep only the minimum permitted non-content revocation state outside
restorable snapshots. Reject stale snapshots before opening them for reads.
A disconnected replica cannot learn about deletion instantly. Require fresh
clearance before reuse or explicitly exclude it from a completion claim.
Report pending, verified within a named boundary, or unverifiable. If even a
stable revocation handle must disappear, retire the whole import epoch and
require a clean bootstrap. A source that later supplies the same information
under a new identity remains an open problem.

## Portability before replication

First test a versioned, encrypted single-writer transfer with a consistent
snapshot, integrity manifest, schema and algorithm versions, source IDs and
erasure epoch. Restore into staging, check current authority and revocations,
rebuild projections and compare authorized queries before switching. Reject
unknown versions and divergent destinations. Test round trips across OSes
without embedding machine paths. An offline backup without a trusted current
revocation record cannot safely restore itself.

Only if concurrent devices are needed, compare this with exchanging
authenticated, deduplicated operations with causal parents. Merge independent
observations, preserve concurrent corrections as conflicts and let erasure
dominate stale updates. Recompute derived weights locally. Avoid wall-clock
last-writer wins and never union live databases. Key recovery, replica
retirement, revocation freshness and the acceptable offline window need a
decision before enabling replication.
