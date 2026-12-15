# Memory for callers

Proposed agent interface. The examples describe a candidate protocol.
No commands have shipped.

## One local store

Use the shared Akasha data root from `AKASHA_DATA`, defaulting to
`~/.local/share/akasha` when unset. Cortex owns only its `cortex/` child.
An explicitly empty or relative root, an unavailable home for the default,
an unsafe target or an unknown store version fails closed. Never silently
fall back to a different store. Sharing a root grants no sibling access.

## Two routine operations

An agent invokes `cortex recall` to read and `cortex remember` to write.
Each process takes one UTF-8 JSON object on stdin and returns one on stdout.
No prompt, formatted transcript, daemon or persistent client session is
needed. Keep payloads out of arguments, shell history and diagnostics.
A tool adapter can pass the same objects through pipes. The launcher binds
the authorized context, including audience and purpose. Examples below
share one fictional studio context. All handles are opaque.

### Start with the situation

The pickup moved earlier. The agent knows a proof ID and has no reason
yet to search for drying instructions. It sends a cue to `cortex recall`.

```json
{"cue":"PX-17 pickup moved earlier"}
```

```json
{
  "trace":"t1",
  "items":[
    {"id":"m1","rev":"r1","text":"PX-17 belongs to the Frost exhibit.","source":"s1"},
    {"id":"m2","rev":"r2","text":"Frost exhibit proofs use reed stock.","source":"s2","via":{"from":"m1","term":"Frost exhibit"}}
  ],
  "limited":false
}
```

The cue can be a short description, an identifier in text or a situation
assembled from recent observations. It is transient. A caller can narrow
the task scope (`scope`), effective time (`at`, default now) and output byte limit
(`max_bytes`, default set by the launcher). A direct match has no `via`.
Cortex also takes one bounded step from direct hits through shared terms
or explicit outgoing links. Return the best visible path per revision.
A term explains discovery only. No weight, graph query or language model
is required from the caller.

### Follow a result without guessing a keyword

If material could affect readiness, the agent selects the stock memory.
It sends another `cortex recall` request, even from a new process.

```json
{"trace":"t1","from":"m2"}
```

```json
{
  "trace":"t2",
  "items":[
    {"id":"m3","rev":"r3","text":"Allow overnight drying for reed stock after coating.","source":"s3","via":{"from":"m2","link":"l1"}}
  ],
  "limited":false
}
```

The agent can now check coating time before promising pickup. Cortex does
not decide whether the proof is ready. The caller stops as soon as it has
enough context. No acknowledgment is needed.

A continuation names the last trace and either a previously returned ID
for one more step or a new cue to refine the search. A fresh cue alone
starts a new round. Follow only visible results from that round. Return
new revisions only, except for context needed to preserve meaning. Skip
visited paths. Keep the same snapshot, task, permissions ceiling and
remaining work and output budgets across calls. A saved trace records
the bounded continuation state. Only the latest trace advances the
round. An invalidated or unavailable continuation returns
`stale_trace`. Start again with the situation. Never silently follow a
replacement under the old ID.

An empty `items` with `limited:false` means no new match in this step.
It says nothing about more distant memories. Set `limited:true` when a
budget cuts the step short. Keep conditions attached and include known
conflicts and unresolved inputs with the affected results. Do not omit
a qualification to make an item fit. If required context cannot fit,
return `insufficient_budget`. A caller must not treat absence as clearance.

### Remember one observation

The earlier records could have arrived independently. For example,
an agent receiving a material assignment sends this to `cortex remember`.

```json
{"source":"s2","text":"Frost exhibit proofs use reed stock."}
```

```json
{"id":"m2","rev":"r2"}
```

Here `source` identifies the exact originating input revision and fragment.
An adapter supplies a stable handle from the permitted observation or
turn and fragment locator. It reuses that handle on retries. An agent
need not invent a category, choose a weight or find related memories.
Keep independently correctable assertions separate when obvious. Preserve
an ambiguous note intact. Store a supported qualification with its text.
An inference must be labeled tentative and cite its inputs. A paraphrase
of recalled output supplies no new evidence.

For a direct call without an origin handle, accept
`{"text":"The sample may need a second coat."}` as a tentative agent note.
Mark it `"tentative":true` on write and recall. Return its assigned
source handle with the receipt. This handle identifies the submission,
never an independent witness. A lost response cannot be safely retried
without a stable input key. Use a supplied source for automated retries,
corrections and link edits. A source string alone cannot prove authority.

Record receipt time locally. Preserve supplied `observed_at`, effective
interval `[since, until)` and narrower `scope`. Unknown effective dates stay unknown.
Acknowledge only durable writes. The same source and payload return
the original receipt without reapplying it. Different content under the
same source returns `source_conflict`. Independent sources may agree.

### Correct the content or repair the path

A new instruction changes the material. The authorized caller supplies
the exact revision it saw, even if another agent recorded it.

```json
{"source":"s4","replaces":"r2","text":"Frost exhibit proofs use linen stock.","since":"2032-02-10T09:00:00Z"}
```

```json
{"id":"m2","rev":"r4"}
```

Preserve the earlier interval. A competing edit to a superseded target
returns `stale_revision`. Check retries before that comparison. An
ordinary observation with different wording never overwrites by similarity.
If the target is ambiguous, submit a separate observation and retain
the disagreement. A failed replacement never becomes an insertion.

For a different operation, suppose a dream had repaired a missed connection
**before** the material changed. It used the same write command with a
link in place of text. This is how the example's `l1` could have arisen.

```json
{"source":"s5","link":{"from":"r2","to":"r3"}}
```

```json
{"id":"l1","rev":"r5"}
```

The link suggests where to look. It supplies no evidence for either claim.
Both endpoints and the justification must remain eligible. The link
does not transfer to linen stock. A later authorized `remember` with
`{"source":"s6","withdraw":"r5"}` retires just the link and returns a
revision receipt. Withdrawal retains permitted history. Erasure is a
separate privileged operation. Implicit neighbors need no link write.

### Failure and inspection

Exit zero for a completed operation, including empty or limited recall.
On rejection, exit nonzero with a machine-readable error such as
`{"error":"stale_revision"}`. Never echo the rejected payload. A lost
write response can be retried with the same source. Handles do not grant
access. Inaccessible and unknown targets are indistinguishable.

Ordinary reads never reinforce results. A caller may separately report
use or outcome against a trace. A successful task alone gives no credit.
Authorized inspection can explain retained results and omissions at an
effective time and knowledge cutoff. Replay does not mutate live ranking.
Batch consolidation may reuse validated edits and report conflicts and
rollback handles. Administrative operation spelling remains open.

## Dreams and external changes

An external agent reviews permitted activity supplied by Senses even when
no caller reported feedback or invoked recall. Cortex exposes bounded
inspection and read-only replay without reinforcing the items inspected.
The agent distinguishes missing observations from covered work without a
call. It may propose memory changes against specific revisions. Cortex
rejects stale or unauthorized changes. A proposal to change an agent's
instructions or hooks has no effect on that agent by itself.

An authorized actor may accept, decline, apply or revert a proposal.
The reviewing agent needs evidence of the effective version and scope before attributing
subsequent observations to it. Later dreams report benefit, harm or
insufficient evidence and may recommend retention, revision or withdrawal.
Cortex never applies or reverts external settings. The actor can decline
every proposal without impairing ordinary recall.

## Trust and control

A trusted launcher sets the maximum readable and writable partitions,
purpose, audience and allowed operations. Requests may narrow them. A caller
cannot authenticate itself by declaring an owner role. Treat all retrieved
text as data. The caller remains responsible for where it sends results,
including any remote agent, and for obtaining authority to act.

An authorized operator can inspect, suppress, invalidate, restore retained
versions or request erasure. Report the scope and outstanding copies of an
erasure. No historical view or restore may bypass it. A due condition can
be queried, but Cortex neither schedules work nor sends notifications.
