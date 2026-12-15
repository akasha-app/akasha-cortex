# Short, repeated dreams

**Design proposal.** A dream is one local pass over current memory by an
external agent. Give the agent a starting point. Show enough context to
recognize a useful connection. Let it change the graph and stop. The next
pass sees the result immediately, even if it has no idea how the graph
got there.

Optimize elapsed time from one opportunity to learn to the next. The
practical test is how much better later decisions get in the same amount
of time. There is no requirement to finish a collection, prove a gain,
explain a previous edit or preserve a way back.

## Three things a dream can change

| Question                                       | Edit                                                                                                  | Studio example                                                                         |
| ---------------------------------------------- | ----------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| Which fragments belong together?               | Discover, add, combine, redirect or drop links. Evaluate each direction separately.                   | Connect a pickup request to the coating check instead of linking every job to a delay. |
| How strongly should one bring another to mind? | Adjust the weight of an existing route, including setting it to zero.                                 | Give a batch-specific reminder more weight than a generic studio rule.                 |
| What should be a fragment?                     | Combine duplicates, split independent ideas, abstract a pattern or retire an obsolete interpretation. | Split a note about drying and invoicing so each can change independently.              |

These are alternative edits, not three mandatory stages. A pass can use
any combination or none. After a split or merge, keep only the links
that still apply to the resulting fragments. Preserve independent origins
and exceptions. Import supplies starting links. Evaluation observes the
result separately. Neither is a fourth duty of a dream.

## Start with a changing neighborhood

[Initial associations](initialization.md) let a dream adjust a guess as
soon as a memory arrives. Reimporting the same evidence preserves the
current arrangement. An optional random neighbor gives the agent a chance
to see beyond the lexical and semantic candidates even for a fixed seed.
The agent can keep, weaken or ignore a suggested link without proving why
it was initialized. No initialization or import runs on the dream path.

## The shortest useful loop

1. **Look nearby.** Start from a recent observation, correction, missed
   consequence or any interesting memory. If the caller has no lead,
   sample a memory within the permitted set. A disconnected fragment
   should get a turn too.
2. **Make sense of it.** The external agent reads a small neighborhood.
   It can connect related experiences, distinguish exceptions, split a
   compound thought, combine duplicates, form a tentative generalization
   or let an unhelpful association weaken. Change as much as follows
   naturally from this context. An unchanged pass is fine.
3. **Write and stop.** Send the edits together to `mutate` against the
   version just read. On success the current graph is the handoff. If
   there is nothing worth changing, skip the write. On a stale version,
   drop the stale proposal and let a fresh pass reconsider the situation.

A caller with more time can repeat in the same agent session. Reuse the
loaded skill and start each pass with fresh graph data. The caller owns
the time budget and can stop between passes. No new session, scheduler,
background service, whole-store sweep or checkpoint is required per pass.
When the caller already has sufficient context, it can go straight to
the write. If it needs more evidence, it can inspect further or move on.

## How new experience changes the graph

A fictional studio's job note names Frost. A separate note says coated
proofs must dry overnight. An agent notices both and connects the job to
the drying note. It does not know how often that reminder will help.

Later an uncoated sample is held unnecessarily. Another dream sees the
delay and today's notes. It associates the reminder with coated batches
and weakens the broad connection. It need not know which dream created
the link or reconstruct yesterday's graph. Some useful cues may be lost.

A later pickup request omits the batch type. A third dream might connect
pickup to a question about coating. If the studio changes its drying
time, the question can remain useful. The current instruction supplies
the duration. No earlier arrangement has to be recoverable.

There is no guarantee of convergence. Repeated passes over static notes
can discover structure or amplify an error. A new arrangement is not
independent evidence for its own claims. Keep observations distinct from
inferences. A useful lesson about a failure can itself become a memory
when it will help later decisions. Most edits need no written account.

## One read, one optional write

The [explore command](../spec/memory.md#discover-a-neighborhood-with-cortex-explore) returns
connected memories and plausible unconnected neighbors in one snapshot.
For a [joint review](../spec/memory.md#joint-exploration), use
`cortex explore --batch --dense` with a local encoder or omit `--dense`
for lexical matches. Review up to ten neighborhoods together. A fact
near one start may change a decision near another. Read each visible
memory once and consider all visible pairs in either direction. One
batch shares one snapshot, one search index and one optional write.
The [bilingual experiment](../../evaluation/bilingual/README.md#independent-batch-review)
measures retrieval on a small fictional corpus. Larger views increase
reading cost and can introduce distractions.

For a known starting point the agent can send this request.

```sh
cortex explore --from job --limit 4
```

A fictional store could return this neighborhood.

```json
{
  "version": 8,
  "items": [
    {
      "id": "job",
      "type": "memory",
      "rev": 3,
      "text": "Frost uses coated proofs."
    },
    {
      "id": "dry",
      "type": "memory",
      "rev": 7,
      "text": "Coated proofs dry overnight."
    }
  ],
  "links": [],
  "limited": false
}
```

The agent can use the existing write contract directly.

```json
{
  "base": 8,
  "changes": [{ "op": "link", "id": "job-dry", "from": "job", "to": "dry" }]
}
```

- Run `cortex explore` to let Cortex choose a starting memory.
  Return the seed first. An empty selection returns no items. A missing
  explicit seed fails. Use the same snapshot for the entire response.
- Return nearby memories with their incident edges to the seed, including
  direction, ID, kind and weight. Also search with the seed text for
  neighbors outside those edges. Deduplicate memories. Start with local
  lexical ranking and interleave the two lists while both have results.
  Preserve the distinction between a stored edge and a search hit.
  Exploration itself never writes an edge. Initialization writes suggestions after ingestion.
- Apply any source restriction to the seed and candidate memories before
  ranking. Only include permitted edges between returned endpoints. Count
  the seed in the item limit. Bound total response bytes including edges.
  Mark omissions with `limited`. An incomplete neighborhood cannot establish
  that nothing else depends on a memory. Read full conditions when needed.
  The prototype still assumes one trusted store. Filters cannot enforce
  isolation between callers sharing that store.
- Do not use a partial view to infer that a replacement is harmless.
  Current `replace` and `remove` retire incident links. Inspect dependencies
  when the intended edit needs them. Scope, authoritative corrections and
  deletion requests remain binding even when a hypothesis is wrong.

The [dream skill](../../skills/cortex-dream/SKILL.md) uses this short loop.
The caller needs no intermediate JSON transformation, saved cue file or
per-edit report.

## What to optimize first

Measure the agent's reading and reasoning time as well as process startup,
database access, retrieval and commit. First remove unnecessary turns and
text. Try the compact read with the existing storage implementation.
A short response can still hide expensive work. Today exploration, cue search and ordinary
mutation load the current graph. If that dominates, index incident edges
and lexical candidates, then validate the touched records and dependencies
against the same generation. Compare with full validation for correctness.

Keep embedding generation out of the critical path. Test an existing
local index only when lexical candidates miss useful connections. Do not
make a short pass wait for a cold corpus rebuild. If starting the agent
dominates, compare multiple passes per invocation with separate invocations
before building more storage machinery.

## What belongs outside the loop

The [study of repeated dreams](evaluation.md#evaluate-a-sequence-of-dreams)
occasionally measures whether repeated work helps. Saving cases, joining
baselines and comparing ranking policies belong to that study. History
can help explain an outcome when available. Neither the study nor access
to history is an input requirement for the next dream.

The following sections describe an optional investigation of agent use.
They apply when the question is why memory went unused or whether a change
to the calling agent helped. They add no steps to a routine graph edit.

## When Cortex was silent

The rest of this document covers an optional source of feedback. No
agent needs to grade every answer. Separate three questions.

1. Did the agent seek memory when it would have helped?
2. When asked, did Cortex return the right evidence in time?
3. What happened after that evidence became available?

The first question changes how an agent invokes Cortex. The second changes
retrieval. The third helps assess both. Combining them into one reward
would teach the graph to compensate for calls that never happened.

## Observe independently of recall

Senses observes permitted work independently of the Cortex executable.
It normalizes selected events from session logs or supported integration
events. A future caller may retain a bounded receipt for a lookup when permitted.
The dream joins these inputs locally. No shared service is needed.

| Input             | Minimum useful information                                                                                                           |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Activity          | Opaque task and session IDs, turn or branch, event order, time, task class, permitted structured cues and agent integration version  |
| Coverage          | Source, included interval, observed start and end, gaps, supported event kinds, invocation channels covered and processing watermark |
| Invocation        | Attempt, tool-call ID when available, operation, success or failure, returned trace handle and delivery evidence if available        |
| Recall trace      | Round, cutoff time, query features, applicable policy, generation, returned revisions, paths and budget cutoff                       |
| Later observation | Observable proposal, action, outcome, correction or clarification, its origin, target and effective time                             |

Use a random, non-authorizing trace handle in the result to join a captured
tool result to the exact revision set. A launcher can also pass an opaque
task ID. These identifiers must never grant read access. Deduplicate retries,
forked prefixes and copied logs by origin. Keep independent branches separate.
A temporal match alone remains ambiguous, especially across concurrent tasks.
No join means no per-decision attribution.

Build coverage independently of finding a call. A collector that emits only
Cortex events cannot detect silent sessions. In particular, a completed
transcript does not establish coverage of shell wrappers or external clients.
Wait for source watermarks, reopen findings on late events and retract
dependent proposals when evidence disappears. Excluded work contributes
neither events nor counts. Never retain raw sessions just to improve joins.
A missing adapter or an empty feed is a coverage issue.

## Decide what counts as a missed opportunity

Define opportunities before inspecting recall or outcomes. A typed task
such as selecting stock for a known show is in scope if an approved rule
maps the task to a decision key. Pure formatting is a negative control.
For unstructured work, retain an unclassified bucket. Do not infer that
every conversation needs memory. An independent review can later identify
a missed class, which must be tested on fresh work.

For a covered task, check the period before the first consequential choice.
Include session priming and earlier still-valid results available in that
branch. Check freshness, task scope and corrections before crediting reuse.

| Evidence                                                     | Classification                    | First response                                          |
| ------------------------------------------------------------ | --------------------------------- | ------------------------------------------------------- |
| Coverage incomplete or task association uncertain            | Unknown                           | Repair observation or leave open                        |
| No relevant decision                                         | No call expected                  | Count unnecessary calls separately                      |
| Valid evidence already in context                            | Reuse possible                    | Avoid a redundant lookup                                |
| All supported channels covered, no attempt before the choice | No timely attempt within coverage | Review the trigger or agent guidance                    |
| Attempt failed, was denied or never delivered                | Invocation or delivery problem    | Diagnose availability, preserve access restrictions     |
| Successful call returned no useful evidence                  | Coverage or retrieval problem     | Reconstruct the eligible set at that time               |
| Evidence delivered but choice conflicts with it              | Possible interpretation problem   | Inspect conditions, conflicting inputs and presentation |
| Choice agrees with a returned item                           | Consistent outcome                | No automatic credit for influence                       |

“Never invoked” is stronger than “no timely attempt.” Check the entire
covered interval for the former. Report a late attempt separately.
Neither observation proves that the agent lacked the information elsewhere.
If only successful traces are available, report “no trace observed” and do
not infer an absent attempt. At installation level, zero observed sessions
is different from zero calls across covered sessions.

## Replay one fictional decision

A studio has a blue default and a white exhibition exception. Each can
change independently. Store two fragments. The exception carries the show,
copy type and effective interval as conditions. A separate note about drying
time is optional supporting context. The following are alternative histories
for the same task, not independent evidence.

| History                                                                             | What the dream may change                                                                                                             |
| ----------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| A covered agent chose blue without a lookup. A valid exception already existed.     | Replay the structured query as of the choice. If it would have returned white, propose an earlier lookup. Do not change edge weights. |
| The caller supplied the stock key and show but omitted copy type.                   | Return conditional alternatives and name the missing field. Do not infer that “gallery” means exhibition.                             |
| All conditions were supplied but a direct lookup omitted the registered exception.  | Flag a correctness defect. A weighted route must never be needed to enforce a known exception.                                        |
| The exception arrived only after the choice, backdated to last week.                | Revise current knowledge. The original agent could not have retrieved it then.                                                        |
| A lookup returned white, then a draft switched from blue to white.                  | Record a matching revision of the draft. Another simultaneous instruction could explain the switch.                                   |
| A later review identifies a missing drying note that was eligible but never seeded. | Propose a scoped link to the note. Check its effect on later jobs in replay.                                                          |

Counterfactual replay freezes the evidence, policy, budget and query features
available at the decision. A replay built from later clues is exploratory.
Reproducing a possible answer establishes availability only. It cannot
establish what the agent would have chosen.

## Improve the agent integration

Group repeated, independently observed omissions by task class, agent and
integration version within one disclosure boundary. Compare the installed
guidance and supported event coverage before recommending a change. A
missing call alone cannot distinguish an unread instruction from a disabled
hook or a missing executable.

- If the trigger is ambiguous, propose a narrow instruction in the relevant
  agent guide, such as `AGENTS.md` where supported. For the studio, look up
  stock before choosing paper for a show when current guidance is absent.
- If a well-defined trigger is often skipped, compare a supported pre-action
  hook or a launcher reminder with the instruction alone. A hook that fires
  after printing is useful for observation only. Do not assume every
  conversational choice has a pre-action event.
- If calls fail, fix the integration first. If prior context is sufficient,
  improve reuse. Never bypass a denial, widen collection or inject private
  memory into a broader context to raise usage.

The reviewing agent produces a private finding with scope, coverage, aggregate counts,
uncertainty, a proposed intervention, expected benefit and withdrawal rule.
A separately authorized maintainer or agent reviews it, applies one versioned
change and retains its predecessor. Cortex cannot edit instructions, install
hooks, authorize itself or change the evaluator. Only generic, reviewed
guidance may enter a shared repository. Never copy traces or private cues.
Exclude maintenance itself from observations to prevent recursive calls.

## Follow an integration change across dreams

| When                    | Owner                               | Evidence passed forward                                                                                                       |
| ----------------------- | ----------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| Before a change         | Senses                              | Covered opportunities, outcomes and active integration version                                                                |
| Dream N                 | Reviewing agent                     | Proposal ID, target and baseline version, affected task class, predicted improvement, evaluation criteria and stop conditions |
| Review and rollout      | Authorized person or existing agent | Decision, proposal ID, actual change version, effective time, affected population and previous version                        |
| Subsequent use          | Senses                              | Fresh observations with coverage and the version actually active for each task                                                |
| Dream N+1 or later      | Reviewing agent                     | Comparison with the frozen baseline, uncertainty, decision and reason to keep, revise or withdraw                             |
| If withdrawal is needed | Authorized actor                    | Actual rollback version and effective time, checked again in later dreams                                                     |

An application receipt can arrive as a permitted observation through Senses
or directly from the actor. Approval, editing a file and activating a change
are distinct. A session may still be using instructions loaded before the
edit. Count only work with verified exposure. When the receipt and observed
version disagree, pause attribution and report the discrepancy. A modified
proposal starts a separate comparison. Declined proposals stay closed
unless new evidence changes the case. Never infer acceptance from silence.

For example, a dream proposes a stock lookup before printing. An operator
edits the guide on Monday. An existing session keeps the previous guide on
Tuesday. Only fresh sessions observed with the new guide enter the changed
cohort. If the next dream has seen just one such job, it can report that
the change is active while withholding a verdict on effectiveness.

### Evaluation and withdrawal

Compare guidance alone, a hook alone and the unchanged integration on
matched tasks. Track timely attempts per covered opportunity needing fresh
memory, avoidable wrong choices per opportunity, unnecessary calls per
negative control, repeated calls, latency and tokens. Report unknown and
unclassified counts alongside denominators. Reject apparent gains caused by
lost coverage. A higher call rate alone fails. Recommend withdrawal on a disclosure,
hook recursion, blocking an unrelated task or worsening decision cost.
If outcomes or independent tasks are too sparse, keep the finding pending.
Feed the intervention version and subsequent observations into the next
dream. The same evidence cannot both motivate and validate a change.

## What works without a model

Exact event joins, interval checks, typed comparisons, coverage accounting,
replay and scoped counts are deterministic. A machine-readable correction
can invalidate a revision immediately. Free prose may suggest a correction,
but recognizing sarcasm, intent or silent reliance is not reliable from
event order. Keep unresolved examples separate. Only if these gaps justify
the cost, test a small offline model for proposing labels on permitted
excerpts. Model output cannot certify coverage, causation or authority.
