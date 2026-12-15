# Learning from days when Cortex was silent

A **dream** is an external agent's asynchronous review of permitted evidence.
The agent requests inspection, replay and validated updates from Cortex.
Cortex runs deterministic maintenance even if no agent ever conducts a dream.
It can start from an observed task even when Cortex has no recall trace.
No agent needs to grade every answer. The design separates three questions.

1. Did the agent seek memory when it would have helped?
2. When asked, did Cortex return the right evidence in time?
3. What happened after that evidence became available?

The first question changes how an agent invokes Cortex. The second changes
retrieval. The third helps assess both. Combining them into one reward
would teach the graph to compensate for calls that never happened.

## Observe independently of recall

Senses observes permitted work independently of the Cortex executable.
It normalizes selected events from session logs or supported integration
events. Cortex records its own bounded trace when it serves a request.
The dream joins these inputs locally. No shared service is needed.

| Input | Minimum useful information |
| --- | --- |
| Activity | Opaque task and session IDs, turn or branch, event order, time, task class, permitted structured cues and agent integration version |
| Coverage | Source, included interval, observed start and end, gaps, supported event kinds, invocation channels covered and processing watermark |
| Invocation | Attempt, tool-call ID when available, operation, success or failure, returned trace handle and delivery evidence if available |
| Recall trace | Round, cutoff time, query features, applicable policy, generation, returned revisions, paths and budget cutoff |
| Later observation | Observable proposal, action, outcome, correction or clarification, its origin, target and effective time |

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

| Evidence | Classification | First response |
| --- | --- | --- |
| Coverage incomplete or task association uncertain | Unknown | Repair observation or leave open |
| No relevant decision | No call expected | Count unnecessary calls separately |
| Valid evidence already in context | Reuse possible | Avoid a redundant lookup |
| All supported channels covered, no attempt before the choice | No timely attempt within coverage | Review the trigger or agent guidance |
| Attempt failed, was denied or never delivered | Invocation or delivery problem | Diagnose availability, preserve access restrictions |
| Successful call returned no useful evidence | Coverage or retrieval problem | Reconstruct the eligible set at that time |
| Evidence delivered but choice conflicts with it | Possible interpretation problem | Inspect conditions, conflicting inputs and presentation |
| Choice agrees with a returned item | Consistent outcome | No automatic credit for influence |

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

| History | What the dream may change |
| --- | --- |
| A covered agent chose blue without a lookup. A valid exception already existed. | Replay the structured query as of the choice. If it would have returned white, propose an earlier lookup. Do not change edge weights. |
| The caller supplied the stock key and show but omitted copy type. | Return conditional alternatives and name the missing field. Do not infer that “gallery” means exhibition. |
| All conditions were supplied but a direct lookup omitted the registered exception. | Flag a correctness defect. A weighted route must never be needed to enforce a known exception. |
| The exception arrived only after the choice, backdated to last week. | Revise current knowledge. The original agent could not have retrieved it then. |
| A lookup returned white, then a draft switched from blue to white. | Record a matching revision of the draft. Another simultaneous instruction could explain the switch. |
| A later review identifies a missing drying note that was eligible but never seeded. | Stage a scoped association from the observed cue to the note. Recheck on different jobs before promotion. |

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

## Close the loop across dreams

| When | Owner | Evidence passed forward |
| --- | --- | --- |
| Before a change | Senses | Covered opportunities, outcomes and active integration version |
| Dream N | Reviewing agent | Proposal ID, target and baseline version, affected task class, predicted improvement, evaluation criteria and stop conditions |
| Review and rollout | Authorized person or existing agent | Decision, proposal ID, actual change version, effective time, affected population and previous version |
| Subsequent use | Senses | Fresh observations with coverage and the version actually active for each task |
| Dream N+1 or later | Reviewing agent | Comparison with the frozen baseline, uncertainty, decision and reason to keep, revise or withdraw |
| If withdrawal is needed | Authorized actor | Actual rollback version and effective time, checked again in later dreams |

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
